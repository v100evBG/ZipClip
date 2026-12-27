//! The local index of recordings: finding files, remembering favourites, reading details in the background.

use crate::media::{self, Tools};
use crate::win;
use chrono::{Local, NaiveDateTime, TimeZone};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Emitter};
use walkdir::WalkDir;

const VIDEO: &[&str] = &["mp4", "mkv", "mov"];
const IMAGE: &[&str] = &["png", "jpg", "jpeg", "jxr", "wdp", "exr", "gif"];
const WORKERS: usize = 3;

#[derive(Serialize, Clone)]
#[cfg_attr(test, derive(serde::Deserialize))]
pub struct Item {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub ext: String,
    pub game: String,
    pub kind: String,
    pub size: i64,
    pub taken: i64,
    pub date_label: String,
    pub time_label: String,
    pub duration: f64,
    pub width: i64,
    pub height: i64,
    pub fps: f64,
    pub codec: String,
    pub hdr: bool,
    pub audio_tracks: i64,
    pub favorite: bool,
    /// 0 not reviewed, 1 keep, 2 delete
    pub review: i64,
    /// 0 waiting, 1 ready, 2 unreadable, 3 being read
    pub status: i64,
    pub thumb: Option<String>,
    /// Where the trim handles were left. Both 0 when the video was never trimmed.
    #[cfg_attr(test, serde(default))]
    pub trim_start: f64,
    #[cfg_attr(test, serde(default))]
    pub trim_end: f64,
}

/// Something that was shared, now or earlier.
#[derive(Serialize, Clone)]
pub struct Link {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub size: i64,
    pub expires: i64,
    pub date_label: String,
    /// When it was shared. Unknown for links made before 0.3.2.
    pub shared_label: Option<String>,
    /// active, expired or deleted
    pub state: &'static str,
}

struct Inner {
    db: Connection,
    workers: usize,
}

#[derive(Clone)]
pub struct Library {
    inner: Arc<Mutex<Inner>>,
    pub tools: Tools,
    pub cache: PathBuf,
}

/// ShadowPlay names files "Game 2026.12.26 - 17.19.22.01.mp4", and Instant Replay adds ".DVR".
fn date_from_name(stem: &str) -> Option<i64> {
    let stem = stem.strip_suffix(".DVR").unwrap_or(stem);
    let at = stem.len().checked_sub(24)?;
    let stamp = stem.get(at..at + 21)?;
    let t = NaiveDateTime::parse_from_str(stamp, "%Y.%m.%d - %H.%M.%S").ok()?;
    Local.from_local_datetime(&t).earliest().map(|t| t.timestamp())
}

fn lower_ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn to_item(r: &Row) -> rusqlite::Result<Item> {
    let path: String = r.get("path")?;
    let p = Path::new(&path);
    let taken = r.get("taken")?;
    let (date_label, time_label) = win::date_time_labels(taken);
    Ok(Item {
        id: r.get("id")?,
        name: p.file_stem().unwrap_or_default().to_string_lossy().into(),
        ext: lower_ext(p),
        game: r.get("game")?,
        kind: r.get("kind")?,
        size: r.get("size")?,
        taken,
        date_label,
        time_label,
        duration: r.get("duration")?,
        width: r.get("width")?,
        height: r.get("height")?,
        fps: r.get("fps")?,
        codec: r.get("codec")?,
        hdr: r.get("hdr")?,
        audio_tracks: r.get("audio_tracks")?,
        favorite: r.get("favorite")?,
        review: r.get("review")?,
        status: r.get("status")?,
        thumb: r.get("thumb")?,
        trim_start: r.get("trim_start")?,
        trim_end: r.get("trim_end")?,
        path,
    })
}

struct Found {
    path: String,
    game: String,
    kind: &'static str,
    size: i64,
    mtime: i64,
    taken: i64,
}

fn walk(root: &Path) -> (Vec<Found>, bool) {
    let (mut found, mut complete) = (Vec::new(), true);
    for entry in WalkDir::new(root).max_depth(6) {
        let Ok(entry) = entry else {
            complete = false;
            continue;
        };
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with(crate::export::TEMP_PREFIX) {
            // Left behind when the app or PC stopped in the middle of making a clip.
            let old = entry.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok());
            if old.is_some_and(|age| age.as_secs() > 2 * 86_400) {
                let _ = std::fs::remove_file(path);
            }
            continue;
        }
        let ext = lower_ext(path);
        let kind = if VIDEO.contains(&ext.as_str()) {
            "video"
        } else if IMAGE.contains(&ext.as_str()) {
            "image"
        } else {
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            complete = false;
            continue;
        };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let rel = path.strip_prefix(root).unwrap_or(path);
        let game = if rel.components().count() > 1 {
            rel.components().next().unwrap().as_os_str().to_string_lossy().into()
        } else {
            String::new()
        };
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        found.push(Found {
            path: path.to_string_lossy().into(),
            game,
            kind,
            size: meta.len() as i64,
            mtime,
            taken: date_from_name(&stem).unwrap_or(mtime),
        });
    }
    (found, complete)
}

impl Library {
    pub fn open(db_path: &Path, cache: PathBuf, tools: Tools) -> Result<Self, String> {
        let run = || -> rusqlite::Result<Connection> {
            let db = Connection::open(db_path)?;
            db.execute_batch(
                "PRAGMA journal_mode=WAL;
                 CREATE TABLE IF NOT EXISTS items(
                    id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE COLLATE NOCASE, root TEXT NOT NULL,
                    game TEXT NOT NULL, kind TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL, taken INTEGER NOT NULL,
                    duration REAL NOT NULL DEFAULT 0, width INTEGER NOT NULL DEFAULT 0, height INTEGER NOT NULL DEFAULT 0,
                    fps REAL NOT NULL DEFAULT 0, codec TEXT NOT NULL DEFAULT '', hdr INTEGER NOT NULL DEFAULT 0,
                    audio_tracks INTEGER NOT NULL DEFAULT 0, favorite INTEGER NOT NULL DEFAULT 0,
                    review INTEGER NOT NULL DEFAULT 0, status INTEGER NOT NULL DEFAULT 0, thumb TEXT);
                 CREATE TABLE IF NOT EXISTS links(
                    id INTEGER PRIMARY KEY AUTOINCREMENT, bin TEXT NOT NULL, name TEXT NOT NULL, url TEXT NOT NULL,
                    size INTEGER NOT NULL, expires INTEGER NOT NULL);
                 UPDATE items SET status=0 WHERE status=3;",
            )?;
            // Added in 0.3.0. Libraries from earlier versions keep everything they have.
            if db.query_row("SELECT count(*) FROM pragma_table_info('items') WHERE name='trim_end'", [], |r| r.get::<_, i64>(0))? == 0 {
                db.execute_batch(
                    "BEGIN;
                     ALTER TABLE items ADD COLUMN trim_start REAL NOT NULL DEFAULT 0;
                     ALTER TABLE items ADD COLUMN trim_end REAL NOT NULL DEFAULT 0;
                     COMMIT;",
                )?;
            }
            // Added in 0.3.2, when old links started to be kept.
            if db.query_row("SELECT count(*) FROM pragma_table_info('links') WHERE name='deleted'", [], |r| r.get::<_, i64>(0))? == 0 {
                db.execute_batch(
                    "BEGIN;
                     ALTER TABLE links ADD COLUMN shared INTEGER NOT NULL DEFAULT 0;
                     ALTER TABLE links ADD COLUMN deleted INTEGER NOT NULL DEFAULT 0;
                     COMMIT;",
                )?;
            }
            Ok(db)
        };
        let db = run().map_err(|e| e.to_string())?;
        Ok(Self { inner: Arc::new(Mutex::new(Inner { db, workers: 0 })), tools, cache })
    }

    /// Files under the recordings folder plus the ones ZipClip made.
    pub fn list(&self, root: &str, made: &str) -> Result<Vec<Item>, String> {
        let inner = self.inner.lock().unwrap();
        let run = || -> rusqlite::Result<Vec<Item>> {
            let mut q = inner.db.prepare_cached("SELECT * FROM items WHERE root IN (?,?) ORDER BY taken DESC, id DESC")?;
            let rows = q.query_map([root, made], to_item)?.collect();
            rows
        };
        run().map_err(|e| e.to_string())
    }

    pub fn add_link(&self, up: &crate::share::Uploaded, name: &str, size: i64) -> Result<(), String> {
        let inner = self.inner.lock().unwrap();
        inner
            .db
            .execute(
                "INSERT INTO links(bin,name,url,size,expires,shared) VALUES(?,?,?,?,?,?)",
                params![up.bin, name, up.url, size, up.expires, chrono::Utc::now().timestamp()],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn links(&self) -> Result<Vec<Link>, String> {
        let inner = self.inner.lock().unwrap();
        let run = || -> rusqlite::Result<Vec<Link>> {
            let now = chrono::Utc::now().timestamp();
            let mut q = inner.db.prepare_cached("SELECT id,name,url,size,expires,shared,deleted FROM links ORDER BY id DESC")?;
            let rows = q
                .query_map([], |r| {
                    let (expires, shared): (i64, i64) = (r.get(4)?, r.get(5)?);
                    let state = if r.get(6)? { "deleted" } else if expires < now { "expired" } else { "active" };
                    let shared_label = (shared > 0).then(|| win::date_time_labels(shared).0);
                    Ok(Link { id: r.get(0)?, name: r.get(1)?, url: r.get(2)?, size: r.get(3)?, expires, date_label: win::date_time_labels(expires).0, shared_label, state })
                })?
                .collect();
            rows
        };
        run().map_err(|e| e.to_string())
    }

    /// Deletes the upload from the service first, and marks it as gone only when that worked.
    pub fn delete_link(&self, id: i64) -> Result<(), String> {
        let bin: String = {
            let inner = self.inner.lock().unwrap();
            inner.db.query_row("SELECT bin FROM links WHERE id=?", [id], |r| r.get(0)).map_err(|e| e.to_string())?
        };
        crate::share::delete(&bin)?;
        let inner = self.inner.lock().unwrap();
        inner.db.execute("UPDATE links SET deleted=1 WHERE id=?", [id]).map(|_| ()).map_err(|e| e.to_string())
    }

    pub fn get(&self, id: i64) -> Result<Item, String> {
        let inner = self.inner.lock().unwrap();
        inner.db.query_row("SELECT * FROM items WHERE id=?", [id], to_item).map_err(|e| e.to_string())
    }

    /// Compares the folder with the index. Returns true when something changed.
    pub fn rescan(&self, app: &AppHandle, root: &str) -> Result<bool, String> {
        let root_path = Path::new(root);
        if !root_path.is_dir() {
            return Err("folder-missing".into());
        }
        let (found, complete) = walk(root_path);
        let mut inner = self.inner.lock().unwrap();
        let changed = Self::sync(&mut inner.db, root, found, complete).map_err(|e| e.to_string())?;
        for thumb in &changed.old_thumbs {
            let _ = std::fs::remove_file(thumb);
        }
        while inner.workers < WORKERS {
            inner.workers += 1;
            let (lib, app) = (self.clone(), app.clone());
            std::thread::spawn(move || lib.work(app));
        }
        Ok(changed.any)
    }

    fn sync(db: &mut Connection, root: &str, found: Vec<Found>, complete: bool) -> rusqlite::Result<Changes> {
        let mut changes = Changes::default();
        let tx = db.transaction()?;
        let mut known: HashMap<String, (i64, i64, i64, Option<String>)> = {
            let mut q = tx.prepare("SELECT path,id,size,mtime,thumb FROM items WHERE root=?")?;
            let rows = q.query_map([root], |r| {
                Ok((r.get::<_, String>(0)?.to_lowercase(), (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut new = Vec::new();
        for f in found {
            match known.remove(&f.path.to_lowercase()) {
                Some((_, size, mtime, _)) if size == f.size && mtime == f.mtime => {}
                Some((id, _, _, thumb)) => {
                    changes.any = true;
                    changes.old_thumbs.extend(thumb);
                    tx.execute(
                        "UPDATE items SET size=?, mtime=?, taken=?, status=0, thumb=NULL, trim_start=0, trim_end=0 WHERE id=?",
                        params![f.size, f.mtime, f.taken, id],
                    )?;
                }
                None => new.push(f),
            }
        }
        for f in new {
            changes.any = true;
            // Same size and time as a file that vanished: it was renamed or moved outside the app, so keep its favourite.
            let moved = known.iter().find(|(_, v)| v.1 == f.size && v.2 == f.mtime).map(|(k, v)| (k.clone(), v.0));
            if let Some((old, id)) = moved {
                known.remove(&old);
                tx.execute(
                    "UPDATE items SET path=?, game=?, kind=?, taken=? WHERE id=?",
                    params![f.path, f.game, f.kind, f.taken, id],
                )?;
                continue;
            }
            // The whole folder may have been moved and then chosen again in its new place. The old entry carries over
            // only when its own file is gone, so a copy doesn't take it away.
            let indexed: i64 = tx.query_row("SELECT count(*) FROM items WHERE path=?", [&f.path], |r| r.get(0))?;
            if indexed == 0 {
                let file_name = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_lowercase();
                let earlier: Vec<(i64, String)> = tx
                    .prepare_cached("SELECT id,path FROM items WHERE size=? AND mtime=? AND root<>?")?
                    .query_map(params![f.size, f.mtime, root], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?;
                if let Some((id, _)) = earlier.iter().find(|(_, p)| file_name(p) == file_name(&f.path) && !Path::new(p).exists()) {
                    tx.execute("UPDATE items SET path=?, root=?, game=? WHERE id=?", params![f.path, root, f.game, id])?;
                    continue;
                }
            }
            // The same file may already be indexed under a parent or child folder chosen earlier.
            tx.execute(
                "INSERT INTO items(path,root,game,kind,size,mtime,taken) VALUES(?1,?2,?3,?4,?5,?6,?7)
                 ON CONFLICT(path) DO UPDATE SET root=?2, game=?3, taken=?7, size=?5, mtime=?6,
                    status=CASE WHEN size=?5 AND mtime=?6 THEN status ELSE 0 END",
                params![f.path, root, f.game, f.kind, f.size, f.mtime, f.taken],
            )?;
        }
        if complete {
            for (id, _, _, thumb) in known.into_values() {
                changes.any = true;
                changes.old_thumbs.extend(thumb);
                tx.execute("DELETE FROM items WHERE id=?", [id])?;
            }
        }
        tx.commit()?;
        Ok(changes)
    }

    /// Takes the newest unread file. A worker that finds nothing signs off under the same lock.
    fn claim(&self) -> Option<Item> {
        let mut inner = self.inner.lock().unwrap();
        let next = inner
            .db
            .query_row("SELECT * FROM items WHERE status=0 ORDER BY taken DESC LIMIT 1", [], to_item)
            .optional()
            .ok()
            .flatten();
        match &next {
            Some(i) => {
                let _ = inner.db.execute("UPDATE items SET status=3 WHERE id=?", [i.id]);
            }
            None => inner.workers -= 1,
        }
        next
    }

    fn work(&self, app: AppHandle) {
        while let Some(item) = self.claim() {
            let path = Path::new(&item.path);
            let thumb = self.cache.join(format!("{}-{}.jpg", item.id, item.size));
            let info = media::probe(&self.tools, path);
            let made = match (&info, item.kind.as_str()) {
                (Ok(i), "video") => media::video_thumb(&self.tools, path, i, &thumb),
                (Err(e), "video") => Err(e.clone()),
                _ => media::image_to_jpeg(&self.tools, path, 480, &thumb),
            };
            let readable = if item.kind == "video" { info.is_ok() } else { made.is_ok() };
            let mut info = info.unwrap_or_default();
            if item.kind == "image" {
                info.duration = 0.0;
                info.fps = 0.0;
                info.codec = item.ext.clone();
                if let ("jxr" | "wdp", Ok((w, h, hdr))) = (item.ext.as_str(), crate::jxr::describe(path)) {
                    (info.width, info.height, info.hdr) = (w as i64, h as i64, hdr);
                }
            }
            let thumb = made.is_ok().then(|| thumb.to_string_lossy().to_string());
            {
                let inner = self.inner.lock().unwrap();
                // "status=3" skips the write if the file changed again while it was being read.
                let _ = inner.db.execute(
                    "UPDATE items SET duration=?,width=?,height=?,fps=?,codec=?,hdr=?,audio_tracks=?,status=?,thumb=? WHERE id=? AND status=3",
                    params![info.duration, info.width, info.height, info.fps, info.codec, info.hdr, info.audio_tracks,
                            if readable { 1 } else { 2 }, thumb, item.id],
                );
            }
            if let Ok(done) = self.get(item.id) {
                let _ = app.emit("item", done);
            }
        }
    }

    pub fn set_flag(&self, ids: &[i64], column: Flag, value: i64) -> Result<(), String> {
        let sql = match column {
            Flag::Favorite => "UPDATE items SET favorite=? WHERE id=?",
            Flag::Review => "UPDATE items SET review=? WHERE id=?",
        };
        let inner = self.inner.lock().unwrap();
        for id in ids {
            inner.db.execute(sql, [value, *id]).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn set_trim(&self, id: i64, start: f64, end: f64) -> Result<(), String> {
        let inner = self.inner.lock().unwrap();
        inner.db.execute("UPDATE items SET trim_start=?, trim_end=? WHERE id=?", params![start, end, id]).map(|_| ()).map_err(|e| e.to_string())
    }

    /// Puts a smaller version in the place of a video. The original goes to the Recycle Bin, and the
    /// video keeps its name, date and everything remembered about it.
    pub fn replace_file(&self, owner: isize, id: i64, new: &Path) -> Result<(), String> {
        let item = self.get(id)?;
        if item.favorite {
            return Err("favorite".into());
        }
        let source = Path::new(&item.path);
        if let Ok(t) = std::fs::metadata(source).and_then(|m| m.modified()) {
            let _ = std::fs::File::options().write(true).open(new).and_then(|f| f.set_modified(t));
        }
        // Held to the end, so a scan can't see the moment without a file and forget it.
        let inner = self.inner.lock().unwrap();
        let folder = source.parent().unwrap_or(source);
        // A proper name first: whatever goes wrong from here, there is always a file that can be found.
        let mut to = crate::export::finish(new, folder, &format!("{} (new)", item.name), "mp4")?;
        let _ = win::recycle(owner, vec![source.to_path_buf()]);
        if source.exists() {
            let _ = std::fs::remove_file(&to);
            return Err("in-use".into());
        }
        let wanted = folder.join(format!("{}.mp4", item.name));
        if win::rename_no_replace(&to, &wanted).is_ok() {
            to = wanted;
        }
        let meta = std::fs::metadata(&to).map_err(|e| e.to_string())?;
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
        inner
            .db
            .execute(
                "UPDATE items SET path=?, size=?, mtime=?, status=0, thumb=NULL WHERE id=?",
                params![to.to_string_lossy(), meta.len() as i64, mtime, id],
            )
            .map_err(|e| e.to_string())?;
        if let Some(t) = &item.thumb {
            let _ = std::fs::remove_file(t);
        }
        Ok(())
    }

    pub fn rename(&self, id: i64, name: &str) -> Result<Item, String> {
        let item = self.get(id)?;
        let name = name.trim().trim_end_matches('.');
        if !valid_name(name) {
            return Err("bad-name".into());
        }
        let from = Path::new(&item.path);
        let ext = from.extension().unwrap_or_default().to_string_lossy();
        let to = from.with_file_name(format!("{name}.{ext}"));
        if to == from {
            return Ok(item);
        }
        let same_file = to.to_string_lossy().to_lowercase() == item.path.to_lowercase();
        if to.exists() && !same_file {
            return Err("name-taken".into());
        }
        let inner = self.inner.lock().unwrap();
        // The player may need a moment to let go of the file.
        let mut tries = 0;
        while let Err(e) = win::rename_no_replace(from, &to) {
            tries += 1;
            if tries > 10 {
                return Err(e);
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        inner
            .db
            .execute("UPDATE items SET path=? WHERE id=?", params![to.to_string_lossy(), id])
            .map_err(|e| e.to_string())?;
        drop(inner);
        self.get(id)
    }

    /// Moves files to the Recycle Bin and returns the ids that are really gone. Favourites are refused.
    pub fn recycle(&self, owner: isize, ids: &[i64]) -> Result<Vec<i64>, String> {
        let items: Vec<Item> = ids.iter().filter_map(|id| self.get(*id).ok()).filter(|i| !i.favorite).collect();
        if items.is_empty() {
            return Ok(Vec::new());
        }
        let result = win::recycle(owner, items.iter().map(|i| PathBuf::from(&i.path)).collect());
        let gone: Vec<&Item> = items.iter().filter(|i| !Path::new(&i.path).exists()).collect();
        if gone.is_empty() {
            result?;
        }
        let inner = self.inner.lock().unwrap();
        for i in &gone {
            let _ = inner.db.execute("DELETE FROM items WHERE id=?", [i.id]);
            if let Some(t) = &i.thumb {
                let _ = std::fs::remove_file(t);
            }
        }
        Ok(gone.iter().map(|i| i.id).collect())
    }
}

#[derive(Default)]
struct Changes {
    any: bool,
    old_thumbs: Vec<String>,
}

pub enum Flag {
    Favorite,
    Review,
}

pub fn valid_name(name: &str) -> bool {
    const RESERVED: &[&str] = &["con", "prn", "aux", "nul"];
    let base = name.split('.').next().unwrap_or("").trim().to_lowercase();
    let device = RESERVED.contains(&base.as_str())
        || (base.len() == 4 && (base.starts_with("com") || base.starts_with("lpt")) && base.ends_with(|c: char| c.is_ascii_digit()));
    !name.is_empty()
        && name.chars().count() <= 150
        && !device
        && !name.chars().any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(path: &str, size: i64) -> Found {
        Found { path: path.into(), game: "G".into(), kind: "video", size, mtime: 5, taken: 5 }
    }

    fn library() -> Library {
        Library::open(Path::new(":memory:"), PathBuf::new(), Tools::new(PathBuf::new())).unwrap()
    }

    fn sync(lib: &Library, files: Vec<Found>, complete: bool) {
        Library::sync(&mut lib.inner.lock().unwrap().db, "R", files, complete).unwrap();
    }

    #[test]
    fn reads_the_date_from_shadowplay_names() {
        let t = date_from_name("Desktop 2026.12.26 - 17.19.22.01").unwrap();
        assert_eq!(Local.timestamp_opt(t, 0).unwrap().format("%Y-%m-%d %H:%M:%S").to_string(), "2026-12-26 17:19:22");
        assert_eq!(date_from_name("Desktop 2026.12.26 - 17.19.22.01.DVR"), Some(t));
        assert_eq!(date_from_name("my favourite win"), None);
        assert_eq!(date_from_name("моят любим клип от вчера вечерта"), None);
    }

    #[test]
    fn refuses_names_windows_cannot_store() {
        for bad in ["", "a/b", "what?", "CON", "com1", "x:y"] {
            assert!(!valid_name(bad), "{bad}");
        }
        for good in ["Best win", "Моят клип", "v1.2", "console"] {
            assert!(valid_name(good), "{good}");
        }
    }

    #[test]
    fn favourite_survives_a_rename_made_outside_the_app() {
        let lib = library();
        sync(&lib, vec![found("a.mp4", 10), found("b.mp4", 20)], true);
        let id = lib.list("R", "").unwrap().iter().find(|i| i.path == "a.mp4").unwrap().id;
        lib.set_flag(&[id], Flag::Favorite, 1).unwrap();
        sync(&lib, vec![found("renamed.mp4", 10), found("b.mp4", 20)], true);
        let item = lib.get(id).unwrap();
        assert!(item.favorite && item.path == "renamed.mp4");
    }

    #[test]
    fn an_older_library_keeps_its_marks() {
        let file = std::env::temp_dir().join(format!("zipclip-old-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&file);
        // The table exactly as version 0.2.0 made it.
        let old = Connection::open(&file).unwrap();
        old.execute_batch(
            "CREATE TABLE items(
                id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE COLLATE NOCASE, root TEXT NOT NULL,
                game TEXT NOT NULL, kind TEXT NOT NULL, size INTEGER NOT NULL, mtime INTEGER NOT NULL, taken INTEGER NOT NULL,
                duration REAL NOT NULL DEFAULT 0, width INTEGER NOT NULL DEFAULT 0, height INTEGER NOT NULL DEFAULT 0,
                fps REAL NOT NULL DEFAULT 0, codec TEXT NOT NULL DEFAULT '', hdr INTEGER NOT NULL DEFAULT 0,
                audio_tracks INTEGER NOT NULL DEFAULT 0, favorite INTEGER NOT NULL DEFAULT 0,
                review INTEGER NOT NULL DEFAULT 0, status INTEGER NOT NULL DEFAULT 0, thumb TEXT);
             INSERT INTO items(path,root,game,kind,size,mtime,taken,favorite,review,status) VALUES
                ('a.mp4','R','G','video',10,5,5,1,1,1),('b.mp4','R','G','video',20,5,5,0,2,1);",
        )
        .unwrap();
        drop(old);
        // Twice, because the second start must not try to change it again.
        for _ in 0..2 {
            let lib = Library::open(&file, PathBuf::new(), Tools::new(PathBuf::new())).unwrap();
            sync(&lib, vec![found("a.mp4", 10), found("b.mp4", 20)], true);
            let items = lib.list("R", "").unwrap();
            let get = |p: &str| items.iter().find(|i| i.path == p).unwrap();
            assert!(get("a.mp4").favorite && get("a.mp4").review == 1 && get("b.mp4").review == 2);
            assert!(get("a.mp4").status == 1 && get("a.mp4").trim_end == 0.0);
        }
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", file.display()));
        }
    }

    #[test]
    fn trim_points_are_forgotten_when_the_file_changes() {
        let lib = library();
        sync(&lib, vec![found("a.mp4", 10)], true);
        let id = lib.list("R", "").unwrap()[0].id;
        lib.set_trim(id, 2.0, 4.0).unwrap();
        sync(&lib, vec![found("renamed.mp4", 10)], true);
        assert_eq!(lib.get(id).unwrap().trim_end, 4.0);
        sync(&lib, vec![found("renamed.mp4", 11)], true);
        assert_eq!(lib.get(id).unwrap().trim_end, 0.0);
    }

    #[test]
    fn marks_survive_moving_the_whole_folder() {
        let lib = library();
        let scan = |root: &str, path: &str| {
            Library::sync(&mut lib.inner.lock().unwrap().db, root, vec![found(path, 10)], true).unwrap();
        };
        scan("C:\\old", "C:\\zipclip-no-such\\old\\a.mp4");
        let id = lib.list("C:\\old", "").unwrap()[0].id;
        lib.set_flag(&[id], Flag::Favorite, 1).unwrap();
        scan("D:\\new", "D:\\zipclip-no-such\\new\\a.mp4");
        let items = lib.list("D:\\new", "").unwrap();
        assert!(items.len() == 1 && items[0].id == id && items[0].favorite);
        assert!(lib.list("C:\\old", "").unwrap().is_empty());
        // Another file that only happens to have the same size and time stays a file of its own.
        scan("D:\\third", "D:\\zipclip-no-such\\third\\b.mp4");
        assert!(!lib.list("D:\\third", "").unwrap()[0].favorite);
    }

    #[test]
    fn old_links_are_kept_as_history() {
        let lib = library();
        let up = |bin: &str, expires| crate::share::Uploaded { bin: bin.into(), url: format!("https://x/{bin}"), expires };
        let now = chrono::Utc::now().timestamp();
        lib.add_link(&up("a", now - 10), "a.mp4", 1).unwrap();
        lib.add_link(&up("b", now + 1000), "b.mp4", 1).unwrap();
        let states: Vec<_> = lib.links().unwrap().iter().map(|l| l.state).collect();
        assert_eq!(states, ["active", "expired"]);
        assert!(lib.links().unwrap()[0].shared_label.is_some());
    }

    #[test]
    fn an_incomplete_scan_does_not_forget_files() {
        let lib = library();
        sync(&lib, vec![found("a.mp4", 10)], true);
        sync(&lib, vec![], false);
        assert_eq!(lib.list("R", "").unwrap().len(), 1);
        sync(&lib, vec![], true);
        assert_eq!(lib.list("R", "").unwrap().len(), 0);
    }
}
