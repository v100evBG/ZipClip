//! Clips from SteelSeries Moments: how it names files, where it keeps them and what it writes inside them.
//! ZipClip only ever reads these. Nothing of Moments' own is changed.

use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

/// Moments keeps every clip in one folder, so these never name a game.
const FOLDERS: &[&str] = &["steelseries moments", "exported clips", "shared clips"];

pub fn is_own_folder(name: &str) -> bool {
    FOLDERS.contains(&name.to_lowercase().as_str())
}

/// The preview pictures Moments makes for itself, "thumbs\...-thumb.jpg".
pub fn is_preview(path: &Path) -> bool {
    let parent = path.parent().and_then(|p| p.file_name()).unwrap_or_default();
    parent.eq_ignore_ascii_case("thumbs") && path.file_stem().is_some_and(|s| s.to_string_lossy().ends_with("-thumb"))
}

/// Splits "Among-Us__2025-09-18__22-22-01_trim" into the game and "2025-09-18 22-22-01".
pub fn read_name(stem: &str) -> Option<(String, String)> {
    let (head, tail) = stem.rsplit_once("__")?;
    let (game, date) = head.rsplit_once("__")?;
    let (time, rest) = (tail.get(..8)?, tail.get(8..)?);
    let shaped = |text: &str, like: &str| text.len() == like.len() && text.bytes().zip(like.bytes()).all(|(a, b)| if b == b'0' { a.is_ascii_digit() } else { a == b });
    let plain = shaped(date, "0000-00-00") && shaped(time, "00-00-00") && !rest.starts_with(|c: char| c.is_ascii_digit());
    (plain && !game.is_empty()).then(|| (game_name(game), format!("{date} {time}")))
}

/// Recordings of the whole screen go under the name ShadowPlay uses for them.
fn game_name(raw: &str) -> String {
    if raw.eq_ignore_ascii_case("DESKTOPCAPTURE") { "Desktop".into() } else { raw.replace('-', " ").trim().into() }
}

/// What Moments knows about a clip.
#[derive(Default, Debug, PartialEq)]
pub struct Details {
    /// Only a name the person typed. Moments' automatic ones say nothing new.
    pub title: String,
    /// Why it was recorded, such as "Headshot kill".
    pub event: String,
    /// When something happened, in seconds from the start.
    pub times: Vec<f64>,
    pub trim: Option<(f64, f64)>,
    pub game: String,
    /// The local date and time as Moments wrote it, with its time zone.
    pub taken: Option<i64>,
}

/// Leaves out what a file name can't have, because titles become names of new clips.
fn clean(text: &str) -> String {
    text.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c) && *c != '\u{fffd}').take(120).collect::<String>().trim().trim_end_matches('.').into()
}

/// The details are one JSON text cut into pieces, and FFmpeg can leave a line break at the end of a piece.
pub fn details(tags: &Map<String, Value>) -> Option<Details> {
    let mut parts: Vec<_> = tags.iter().filter(|(k, _)| k.to_uppercase().starts_with("STEELSERIES_META")).collect();
    parts.sort_by_key(|(k, _)| k.to_uppercase());
    let text: String = parts.iter().filter_map(|(_, v)| v.as_str()).flat_map(str::chars).filter(|c| *c != '\r' && *c != '\n').collect();
    let json: Value = serde_json::from_str(&text).ok()?;
    let text = |name: &str| json[name].as_str().unwrap_or("");
    let number = |name: &str| json[name].as_f64().unwrap_or(0.0);

    let name = text("name");
    let event = name.strip_prefix("Auto-clip:").map(clean).unwrap_or_default();
    let automatic = !event.is_empty() || name.starts_with("Moments clip from ") || name.starts_with("Trimmed clip from ");
    let mut times: Vec<f64> = json["gamesense_events"].as_array().into_iter().flatten().filter_map(|e| e["clip_timestamp"].as_f64()).filter(|t| *t >= 0.0).collect();
    times.sort_by(f64::total_cmp);
    let (from, to) = (number("clip_start_point"), number("clip_end_point"));
    let game = text("last_game_name");
    Some(Details {
        title: if automatic { String::new() } else { clean(name) },
        event,
        times,
        trim: (json["is_manually_trimmed"] == true && to > from).then_some((from, to)),
        game: if game == "moments.desktopModeGameName" { "Desktop".into() } else { clean(game) },
        taken: chrono::DateTime::parse_from_rfc3339(text("recording_timestamp")).ok().map(|t| t.timestamp()),
    })
}

/// Where Moments saves its clips, from its own settings or the usual place.
pub fn folder(videos: Option<PathBuf>) -> Option<PathBuf> {
    let db = PathBuf::from(std::env::var_os("ProgramData")?).join(r"SteelSeries\GG\apps\moments\db\database.db");
    let read = || -> rusqlite::Result<String> {
        Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)?.query_row("SELECT value FROM moments_settings WHERE key='captureDir'", [], |r| r.get(0))
    };
    let chosen = db.is_file().then(|| read().ok()).flatten().map(PathBuf::from);
    [chosen, videos.map(|v| v.join("SteelSeries Moments"))].into_iter().flatten().find(|p| p.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tell_the_game_and_the_time() {
        let read = |s: &str| read_name(s).map(|(g, t)| format!("{g}|{t}"));
        assert_eq!(read("Among-Us__2025-09-18__22-22-01").unwrap(), "Among Us|2025-09-18 22-22-01");
        assert_eq!(read("DESKTOPCAPTURE__2026-01-28__17-38-28_trim").unwrap(), "Desktop|2026-01-28 17-38-28");
        assert_eq!(read("HELLDIVERS™-2__2026-02-01__10-00-00 trimmed").unwrap(), "HELLDIVERS™ 2|2026-02-01 10-00-00");
        for other in ["my best win", "a__b__c", "x__2026-01-28__17-38-289", "Desktop 2026.12.26 - 17.19.22.01", "__2026-01-28__17-38-28"] {
            assert_eq!(read(other), None, "{other}");
        }
    }

    #[test]
    fn preview_pictures_are_not_recordings() {
        assert!(is_preview(Path::new(r"E:\M\thumbs\Among-Us__2025-09-18__22-22-01-1758223321-thumb.jpg")));
        assert!(!is_preview(Path::new(r"E:\M\Among-Us__2025-09-18__22-22-01.jpg")));
    }

    #[test]
    fn details_come_in_pieces() {
        let text = r#"{"name":"Auto-clip: 3+ kill round","clip_start_point":2.5,"clip_end_point":9,"is_manually_trimmed":true,"recording_timestamp":"2026-04-17T21:18:10+03:00","last_game_name":"VALORANT","path":"E:\\Videos","gamesense_events":[{"clip_timestamp":19.9},{"clip_timestamp":6.5}]}"#;
        // Cut in the middle of the escaped backslash, with the line break FFmpeg adds.
        let (a, b) = text.split_at(text.find(r"\\V").unwrap() + 1);
        let tags = serde_json::json!({ "encoder": "x", "STEELSERIES_META0001": b, "STEELSERIES_META0000": format!("{a}\r") });
        let d = details(tags.as_object().unwrap()).unwrap();
        assert_eq!((d.title.as_str(), d.event.as_str(), d.game.as_str()), ("", "3+ kill round", "VALORANT"));
        assert_eq!((d.times, d.trim, d.taken), (vec![6.5, 19.9], Some((2.5, 9.0)), Some(1776449890)));
        let own = details(serde_json::json!({ "STEELSERIES_META0000": r#"{"name":"Epic save: brim ult?","gamesense_events":null}"# }).as_object().unwrap()).unwrap();
        assert_eq!(own.title, "Epic save brim ult");
        assert!(details(serde_json::json!({ "encoder": "Lavf" }).as_object().unwrap()).is_none());
    }
}
