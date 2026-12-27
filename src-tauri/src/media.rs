//! Everything that talks to FFmpeg: reading file details, thumbnails and preview conversion.

use serde_json::Value;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};

const NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL: u32 = 0x0000_4000;

/// Converts HDR video to normal colours. Everything up to normal white stays as it was on screen and only highlights
/// are squeezed. The fixed peak matters: without it every frame is measured anew and the brightness jumps. Scale first: tone mapping 4K frames on the CPU is slow.
pub const TONEMAP: &str = "zscale=t=linear:npl=203,format=gbrpf32le,zscale=p=bt709,tonemap=mobius:param=0.8:desat=0:peak=5,zscale=t=bt709:m=bt709:r=tv,format=yuv420p";

#[derive(Clone)]
pub struct Tools {
    dir: PathBuf,
}

impl Tools {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn ffmpeg(&self) -> Command {
        let mut c = Command::new(self.dir.join("ffmpeg.exe"));
        c.creation_flags(NO_WINDOW)
            .stdin(Stdio::null())
            .args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
        c
    }

    /// For library scanning: stays out of the way of games and the UI.
    fn ffmpeg_background(&self) -> Command {
        let mut c = self.ffmpeg();
        c.creation_flags(NO_WINDOW | BELOW_NORMAL).args(["-threads", "2"]);
        c
    }

    /// True when the NVIDIA encoder works on this PC. Checked once by encoding a tiny clip.
    pub fn has_nvenc(&self) -> bool {
        static NVENC: OnceLock<bool> = OnceLock::new();
        *NVENC.get_or_init(|| {
            self.ffmpeg()
                .args(["-f", "lavfi", "-i", "color=black:s=320x240:d=0.1", "-c:v", "h264_nvenc", "-f", "null", "-"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        })
    }
}

#[derive(Default, Debug)]
pub struct Info {
    pub duration: f64,
    pub width: i64,
    pub height: i64,
    pub fps: f64,
    pub codec: String,
    pub hdr: bool,
    pub audio_tracks: i64,
    /// What each sound track is, where the file says so: "game,chat,mic".
    pub tracks: String,
    pub moments: Option<crate::moments::Details>,
}

fn ratio(v: &Value) -> f64 {
    let Some((a, b)) = v.as_str().and_then(|s| s.split_once('/')) else { return 0.0 };
    let (a, b): (f64, f64) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(0.0));
    if b > 0.0 { a / b } else { 0.0 }
}

/// Empty unless every track has a name we know, because a guess could label someone's voice as the game.
fn track_kinds<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let known = |name: &str| Some(match name.trim().to_lowercase().as_str() { "game" => "game", "chat" => "chat", "mic" | "microphone" => "mic", _ => return None });
    names.map(known).collect::<Option<Vec<_>>>().unwrap_or_default().join(",")
}

pub fn probe(tools: &Tools, path: &Path) -> Result<Info, String> {
    let out = Command::new(tools.dir.join("ffprobe.exe"))
        .creation_flags(NO_WINDOW | BELOW_NORMAL)
        .stdin(Stdio::null())
        .args(["-v", "error", "-of", "json", "-show_entries"])
        .arg("format=duration:format_tags:stream_tags=handler_name:stream=codec_type,codec_name,width,height,avg_frame_rate,color_transfer:stream_disposition=attached_pic")
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    let json: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let streams = json["streams"].as_array().cloned().unwrap_or_default();
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1)
        .ok_or_else(|| String::from_utf8_lossy(&out.stderr).trim().to_string())?;
    let audio: Vec<&Value> = streams.iter().filter(|s| s["codec_type"] == "audio").collect();
    let transfer = video["color_transfer"].as_str().unwrap_or("");
    Ok(Info {
        duration: json["format"]["duration"].as_str().and_then(|d| d.parse().ok()).unwrap_or(0.0),
        width: video["width"].as_i64().unwrap_or(0),
        height: video["height"].as_i64().unwrap_or(0),
        fps: ratio(&video["avg_frame_rate"]),
        codec: video["codec_name"].as_str().unwrap_or("").to_string(),
        hdr: transfer == "smpte2084" || transfer == "arib-std-b67",
        audio_tracks: audio.len() as i64,
        tracks: track_kinds(audio.iter().map(|s| s["tags"]["handler_name"].as_str().unwrap_or(""))),
        moments: json["format"]["tags"].as_object().and_then(crate::moments::details),
    })
}

pub fn run(cmd: &mut Command, out: &Path) -> Result<(), String> {
    let r = cmd.stdout(Stdio::null()).stderr(Stdio::piped()).output().map_err(|e| e.to_string())?;
    let written = std::fs::metadata(out).map(|m| m.len() > 0).unwrap_or(false);
    if r.status.success() && written {
        Ok(())
    } else {
        let _ = std::fs::remove_file(out);
        Err(String::from_utf8_lossy(&r.stderr).trim().to_string())
    }
}

pub fn video_thumb(tools: &Tools, path: &Path, info: &Info, out: &Path) -> Result<(), String> {
    let mut filter = "scale=480:-2".to_string();
    if info.hdr {
        filter = format!("{filter},{TONEMAP}");
    }
    let grab = |at: f64| {
        run(
            tools
                .ffmpeg_background()
                // Only decode the full frame before this moment: several times faster than the exact one.
                // Passthrough keeps FFmpeg from dropping it for being slightly too early.
                .args(["-skip_frame", "nokey", "-noaccurate_seek", "-ss", &format!("{at:.2}"), "-i"])
                .arg(path)
                .args(["-map", "0:v:0", "-frames:v", "1", "-fps_mode", "passthrough", "-vf", &filter, "-q:v", "4", "-y"])
                .arg(out),
            out,
        )
    };
    // A little way in, since the first frames are often a menu or black.
    grab((info.duration * 0.2).min(20.0)).or_else(|_| grab(0.0))
}

/// Makes a normal JPEG from a picture, at most `width` wide. Handles HDR formats browsers can't show.
pub fn image_to_jpeg(tools: &Tools, path: &Path, width: u32, out: &Path) -> Result<(), String> {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "jxr" || ext == "wdp" {
        let pic = crate::jxr::decode(path, width)?;
        let mut child = tools
            .ffmpeg_background()
            .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", pic.width, pic.height), "-i", "pipe:0"])
            .args(["-frames:v", "1", "-q:v", "3", "-y"])
            .arg(out)
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(&pic.rgb).map_err(|e| e.to_string())?;
        }
        let ok = child.wait().map(|s| s.success()).unwrap_or(false);
        return if ok { Ok(()) } else { Err("picture could not be converted".into()) };
    }
    let mut cmd = tools.ffmpeg_background();
    if ext == "exr" {
        cmd.args(["-apply_trc", "iec61966_2_1"]);
    }
    run(
        cmd.arg("-i")
            .arg(path)
            .args(["-frames:v", "1", "-vf", &format!("scale='min({width},iw)':-2"), "-q:v", "3", "-y"])
            .arg(out),
        out,
    )
}

/// One small picture for the trim timeline, returned as JPEG data.
pub fn strip_frame(tools: &Tools, path: &Path, at: f64, hdr: bool) -> Result<Vec<u8>, String> {
    let filter = if hdr { format!("scale=-2:96,{TONEMAP}") } else { "scale=-2:96".into() };
    let out = tools
        .ffmpeg_background()
        .args(["-skip_frame", "nokey", "-noaccurate_seek", "-ss", &format!("{at:.2}"), "-i"])
        .arg(path)
        .args(["-map", "0:v:0", "-frames:v", "1", "-fps_mode", "passthrough", "-vf", &filter, "-q:v", "5", "-f", "mjpeg", "pipe:1"])
        .output()
        .map_err(|e| e.to_string())?;
    if out.stdout.is_empty() { Err("no picture".into()) } else { Ok(out.stdout) }
}

/// Copies one sound track into its own small file, since players only play the first track.
pub fn voice(tools: &Tools, path: &Path, track: i64, out: &Path) -> Result<Child, String> {
    tools
        .ffmpeg_background()
        .arg("-i")
        .arg(path)
        .args(["-map", &format!("0:a:{track}"), "-c", "copy", "-movflags", "+faststart", "-f", "mp4", "-y"])
        .arg(out)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())
}

/// Plays one sound track as plain numbers: one channel, 8000 a second, 16 bits each.
pub fn sound_samples(tools: &Tools, path: &Path, track: i64) -> Result<Child, String> {
    tools
        .ffmpeg_background()
        .arg("-i")
        .arg(path)
        .args(["-map", &format!("0:a:{track}"), "-ac", "1", "-ar", "8000", "-f", "s16le", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())
}

/// How loud each of `parts` equal pieces is, from 0 (silent, -60 dB or less) to 255.
pub fn loudness(mut samples: impl Read, length: f64, parts: usize) -> Vec<u8> {
    let total = (length * 8000.0).max(1.0);
    let mut sums = vec![(0.0f64, 0u32); parts];
    let (mut buf, mut filled, mut at) = (vec![0u8; 64 * 1024], 0, 0usize);
    loop {
        match samples.read(&mut buf[filled..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => filled += n,
        }
        for s in buf[..filled].chunks_exact(2) {
            let v = i16::from_le_bytes([s[0], s[1]]) as f64 / 32768.0;
            let part = &mut sums[((at as f64 / total * parts as f64) as usize).min(parts - 1)];
            part.0 += v * v;
            part.1 += 1;
            at += 1;
        }
        // Half a number can be left over at the end of a read.
        let rest = filled % 2;
        buf[0] = buf[filled - rest];
        filled = rest;
    }
    sums.iter()
        .map(|&(sum, n)| {
            let db = 10.0 * (sum / n.max(1) as f64).max(1e-12).log10();
            ((db + 60.0) / 60.0 * 255.0).clamp(0.0, 255.0) as u8
        })
        .collect()
}

/// The part of a video worth looking at first.
#[derive(serde::Serialize, Clone, PartialEq, Debug)]
pub struct Highlight {
    pub start: f64,
    pub end: f64,
    /// Moments wrote down when it happened, so this isn't a guess.
    pub known: bool,
}

const HIGHLIGHT: f64 = 8.0;

/// Around the moments that are known, from the busiest group of them.
pub fn known_highlight(times: &[f64], length: f64) -> Option<Highlight> {
    let groups = times.chunk_by(|a, b| b - a <= 10.0);
    // Of equally busy ones the last, since recording starts after the thing it was started for.
    let best = groups.max_by_key(|g| g.len())?;
    let (start, end) = ((best[0] - 5.0).max(0.0), (best[best.len() - 1] + 3.0).min(length));
    (length >= 12.0 && end - start > 1.0 && end - start < length * 0.8).then_some(Highlight { start, end, known: true })
}

/// The loudest part of the game's sound, or None when no part clearly stands out.
/// Checked on 226 recordings with a known moment: about 9 in 10 suggestions were right. Voices only made it worse.
pub fn loud_highlight(graph: &[u8], length: f64) -> Option<Highlight> {
    let per_second = graph.len() as f64 / length;
    if length < 15.0 || graph.iter().filter(|v| **v > 40).count() * 33 < graph.len() {
        return None;
    }
    let average = |values: &[f64], width: usize| -> Vec<f64> {
        let mut sum: f64 = values[..width].iter().sum();
        let mut out = vec![sum / width as f64];
        for i in width..values.len() {
            sum += values[i] - values[i - width];
            out.push(sum / width as f64);
        }
        out
    };
    let smooth = (per_second.round() as usize).clamp(1, graph.len());
    let level = average(&graph.iter().map(|v| *v as f64).collect::<Vec<_>>(), smooth);
    let mut sorted = level.clone();
    sorted.sort_by(f64::total_cmp);
    let usual = sorted[sorted.len() / 2];
    // How many decibels above the usual level.
    let above: Vec<f64> = level.iter().map(|v| (v - usual).max(0.0) * 60.0 / 255.0).collect();
    let width = ((HIGHLIGHT * per_second) as usize).max(1);
    if width >= above.len() {
        return None;
    }
    let windows = average(&above, width);
    let at = (0..windows.len()).max_by(|a, b| windows[*a].total_cmp(&windows[*b]))?;
    let elsewhere = windows.iter().enumerate().filter(|(i, _)| i.abs_diff(at) > width).map(|(_, v)| *v).fold(0.0, f64::max);
    if windows[at] < 5.0 || windows[at] - elsewhere < 1.0 {
        return None;
    }
    let start = (at as f64 + smooth as f64 / 2.0) / per_second;
    Some(Highlight { start, end: (start + HIGHLIGHT.max(1.0 / per_second)).min(length), known: false })
}

/// A running conversion to H.264 for videos the built-in player can't open.
/// The page pulls data when it needs more, so FFmpeg pauses by itself when the pipe is full.
pub struct Preview {
    child: Mutex<Child>,
    out: Mutex<ChildStdout>,
}

impl Preview {
    pub fn start(tools: &Tools, path: &Path, at: f64, hdr: bool) -> Result<Arc<Self>, String> {
        let mut filter = "scale=-2:'min(720,ih)'".to_string();
        filter += &if hdr { format!(",{TONEMAP}") } else { ",format=yuv420p".into() };
        let mut cmd = tools.ffmpeg();
        cmd.args(["-hwaccel", "auto", "-ss", &format!("{at:.3}"), "-i"]).arg(path);
        // A separate microphone track is played beside the video, see `voice`.
        cmd.args(["-map", "0:v:0", "-map", "0:a:0?"]);
        cmd.args(["-vf", &filter, "-fpsmax", "60", "-g", "60"]);
        if tools.has_nvenc() {
            cmd.args(["-c:v", "h264_nvenc", "-preset", "p2", "-b:v", "5M", "-bf", "0"]);
        } else {
            cmd.args(["-c:v", "libx264", "-preset", "ultrafast", "-crf", "24", "-bf", "0"]);
        }
        let mut child = cmd
            .args(["-profile:v", "high", "-c:a", "aac", "-b:a", "160k", "-ac", "2"])
            .args(["-movflags", "frag_keyframe+empty_moov+default_base_moof", "-f", "mp4", "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let out = child.stdout.take().ok_or("no output")?;
        Ok(Arc::new(Self { child: Mutex::new(child), out: Mutex::new(out) }))
    }

    /// Next piece of converted video. Empty means the end.
    pub fn read(&self) -> Vec<u8> {
        let mut buf = vec![0; 256 * 1024];
        let mut filled = 0;
        let mut out = self.out.lock().unwrap();
        while filled < buf.len() {
            match out.read(&mut buf[filled..]) {
                Ok(0) | Err(_) => break,
                Ok(n) => filled += n,
            }
        }
        buf.truncate(filled);
        buf
    }

    pub fn stop(&self) {
        let mut child = self.child.lock().unwrap();
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loud_part_is_suggested_only_when_it_stands_out() {
        // One minute, ten values a second.
        let mut graph = vec![120u8; 600];
        assert_eq!(loud_highlight(&graph, 60.0), None, "equally loud everywhere");
        graph[300..380].fill(200);
        let found = loud_highlight(&graph, 60.0).unwrap();
        assert!((found.start - 30.0).abs() < 1.5 && (found.end - 38.0).abs() < 1.5 && !found.known, "{found:?}");
        graph[100..180].fill(200);
        assert_eq!(loud_highlight(&graph, 60.0), None, "two parts are just as loud");
        assert_eq!(loud_highlight(&[0; 600], 60.0), None, "silent");
        assert_eq!(loud_highlight(&graph, 5.0), None, "too short to need it");
    }

    #[test]
    fn known_moments_win() {
        let found = known_highlight(&[5.0, 18.0, 23.0], 30.0).unwrap();
        assert_eq!((found.start, found.end, found.known), (13.0, 26.0, true));
        assert_eq!(known_highlight(&[], 30.0), None);
    }

    #[test]
    fn tracks_are_named_only_when_all_are_known() {
        assert_eq!(track_kinds(["Game", "Chat", "Mic"].into_iter()), "game,chat,mic");
        assert_eq!(track_kinds(["SoundHandler", "Mic"].into_iter()), "");
    }
}
