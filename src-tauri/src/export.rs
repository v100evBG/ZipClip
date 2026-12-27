//! Making new files from recordings: trimming, shrinking to a size limit, louder sound, saving a frame.
//! Originals are only ever read. Results are written under a temporary name, checked, then renamed.

use crate::library::Item;
use crate::media::{self, Tools, TONEMAP};
use crate::win;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const TEMP_PREFIX: &str = "~zipclip-";

#[derive(Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Options {
    pub start: f64,
    pub end: f64,
    /// Upper limit in megabytes (1 MB = 1,000,000 bytes, the stricter meaning). None keeps the quality.
    pub target_mb: Option<f64>,
    /// Cut at the exact frame, which needs re-encoding.
    pub exact: bool,
    /// 1.0 leaves the sound alone. With separate tracks this is the game.
    pub volume: f64,
    /// Level of the microphone when it has its own track.
    pub mic: f64,
    /// Level of the voice chat when it has its own track.
    pub chat: f64,
    /// auto, mix, separate, game, mic or none
    pub audio: String,
    /// auto, h264, hevc or av1
    pub codec: String,
    /// 0 picks automatically
    pub height: i64,
    pub fps: i64,
    /// high, normal or low
    pub quality: String,
    /// Drawn on the video, in this order.
    pub marks: Vec<Mark>,
}

/// Something on top of the picture for a while. Places are parts of the picture's width and height, from 0 to 1.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Mark {
    pub start: f64,
    pub end: f64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// A PNG in base64, drawn by the page exactly as it looks there. Without one, the place is blurred.
    #[serde(default)]
    pub picture: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            start: 0.0,
            end: 0.0,
            target_mb: None,
            exact: false,
            volume: 1.0,
            mic: 1.0,
            chat: 1.0,
            audio: "auto".into(),
            codec: "auto".into(),
            height: 0,
            fps: 0,
            quality: "high".into(),
            marks: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Codec {
    H264,
    Hevc,
    Av1,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Audio {
    None,
    /// Leave every track exactly as it is.
    Copy,
    /// Keep the tracks apart but change the volume.
    Separate,
    Mix,
    Track(i64),
}

#[derive(Clone, PartialEq, Debug)]
enum Video {
    Copy,
    Encode { codec: Codec, height: i64, fps: i64, rate: Rate, keep_hdr: bool },
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Rate {
    Quality(u32),
    Bits(f64),
}

/// What will be made, shown to the user before they press the button.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Summary {
    /// lossless, good, soft or poor
    pub quality: &'static str,
    pub height: i64,
    pub fps: i64,
    /// Expected size, or the limit when there is one.
    pub bytes: u64,
    /// Nothing changes, so the original file itself can be shared.
    pub untouched: bool,
}

#[derive(Clone, Debug)]
pub struct Plan {
    start: f64,
    length: f64,
    video: Video,
    audio: Audio,
    audio_kbps: f64,
    aspect: f64,
    /// Level of each track.
    levels: Vec<f64>,
    /// With times counted from the start of the clip.
    marks: Vec<Mark>,
    limit: Option<u64>,
    pub summary: Summary,
}

/// Bits per second a size and frame rate need to look good in fast games.
fn needed(codec: Codec, width: f64, height: f64, fps: f64) -> f64 {
    let per_pixel = match codec {
        Codec::H264 => 0.055,
        Codec::Hevc => 0.040,
        Codec::Av1 => 0.034,
    };
    // Doubling the frame rate needs roughly half as much again, since neighbouring frames are alike.
    per_pixel * width * height * 30.0 * (fps / 30.0).powf(0.6)
}

/// What each sound track is. Files that don't say have the game first and then the microphone, as ShadowPlay makes them.
fn tracks(item: &Item) -> Vec<&str> {
    let named: Vec<&str> = item.tracks.split(',').filter(|t| !t.is_empty()).collect();
    if named.len() as i64 == item.audio_tracks { named } else { (0..item.audio_tracks).map(|i| if i == 0 { "game" } else { "mic" }).collect() }
}

/// The ones that show up between `start` and `end`, moved so that the clip starts at 0.
fn marks_within(marks: &[Mark], start: f64, end: f64) -> Vec<Mark> {
    marks.iter().filter(|m| m.end > start && m.start < end && m.end > m.start).map(|m| Mark { start: m.start - start, end: m.end - start, ..m.clone() }).collect()
}

pub fn plan(item: &Item, o: &Options) -> Result<Plan, String> {
    let end = if o.end > 0.0 { o.end.min(item.duration) } else { item.duration };
    let start = o.start.clamp(0.0, end);
    let length = end - start;
    if length < 0.1 {
        return Err("too-short".into());
    }
    let kinds = tracks(item);
    // A single track has everything in it, whatever it is called.
    let level = |kind: &&str| match *kind { "mic" if kinds.len() > 1 => o.mic, "chat" if kinds.len() > 1 => o.chat, _ => o.volume }.clamp(0.0, 5.0);
    let levels: Vec<f64> = kinds.iter().map(level).collect();
    let place = |kind: &str, usual: i64| kinds.iter().position(|k| *k == kind).map_or(usual, |i| i as i64);
    let marks = marks_within(&o.marks, start, end);
    let louder = levels.iter().any(|l| (l - 1.0).abs() > 0.005);
    let whole = start < 0.05 && item.duration - end < 0.05;
    let aspect = item.width as f64 / item.height.max(1) as f64;
    let source_bits = item.size as f64 * 8.0 / item.duration;
    let source_codec = match item.codec.as_str() {
        "h264" => Some(Codec::H264),
        "hevc" => Some(Codec::Hevc),
        "av1" => Some(Codec::Av1),
        _ => None,
    };
    let chosen = match o.codec.as_str() {
        "h264" => Some(Codec::H264),
        "hevc" => Some(Codec::Hevc),
        "av1" => Some(Codec::Av1),
        _ => None,
    };
    let limit = o.target_mb.map(|mb| (mb.max(0.1) * 1_000_000.0) as u64);

    let audio = match (o.audio.as_str(), item.audio_tracks) {
        (_, 0) | ("none", _) => Audio::None,
        ("game", n) if n > 1 => Audio::Track(place("game", 0)),
        ("mic", n) if n > 1 => Audio::Track(place("mic", 1)),
        ("mix", n) if n > 1 => Audio::Mix,
        // Most players only play the first track, so small files for sharing get everything in one.
        ("auto", n) if n > 1 && limit.is_some() => Audio::Mix,
        _ if louder => Audio::Separate,
        _ => Audio::Copy,
    };
    let source_fps = if item.fps > 1.0 { item.fps.round() as i64 } else { 60 };
    let custom_video = chosen.is_some_and(|c| Some(c) != source_codec)
        || (o.height > 0 && o.height < item.height)
        || (o.fps > 0 && o.fps < source_fps)
        || o.quality != "high"
        || !marks.is_empty();
    let cut_bytes = source_bits * length / 8.0;

    // Already small enough and plays everywhere: cut it without touching the picture.
    let fits = limit.is_some_and(|l| cut_bytes * 1.08 < l as f64)
        && source_codec == Some(Codec::H264)
        && !item.hdr
        && item.width <= 4096;
    if (limit.is_none() || fits) && !custom_video && !(o.exact && !whole) {
        return Ok(Plan {
            start,
            length,
            video: Video::Copy,
            audio,
            audio_kbps: 192.0,
            aspect,
            levels,
            marks,
            limit,
            summary: Summary {
                quality: "lossless",
                height: item.height,
                fps: source_fps,
                bytes: cut_bytes as u64,
                untouched: whole && audio == Audio::Copy,
            },
        });
    }

    let top_height = if o.height > 0 { o.height.min(item.height) } else { item.height };
    let top_fps = if o.fps > 0 { o.fps.min(source_fps) } else { source_fps };

    let Some(limit_bytes) = limit else {
        let mut codec = chosen.or(source_codec).unwrap_or(Codec::H264);
        // H.264 can't store HDR properly and graphics cards stop at 4096 pixels wide.
        if chosen.is_none() && codec == Codec::H264 && (item.hdr || item.width > 4096) {
            codec = Codec::Hevc;
        }
        let height = if codec == Codec::H264 { top_height.min((4096.0 / aspect) as i64) } else { top_height };
        let step = match o.quality.as_str() {
            "low" => 2,
            "normal" => 1,
            _ => 0,
        };
        let cq = match codec {
            Codec::H264 => [19, 24, 29],
            Codec::Hevc => [21, 26, 31],
            Codec::Av1 => [26, 32, 38],
        }[step];
        let guess = needed(codec, height as f64 * aspect, height as f64, top_fps as f64) * [3.0, 1.5, 0.8][step];
        let shrink = (height * height) as f64 / (item.height * item.height).max(1) as f64;
        // Drawings have normal colours, so the video gets them too.
        let keep_hdr = item.hdr && codec != Codec::H264 && marks.is_empty();
        return Ok(Plan {
            start,
            length,
            video: Video::Encode { codec, height, fps: top_fps, rate: Rate::Quality(cq), keep_hdr },
            audio,
            audio_kbps: 192.0,
            aspect,
            levels,
            marks,
            limit: None,
            summary: Summary {
                quality: if step == 2 { "soft" } else { "good" },
                height,
                fps: top_fps,
                bytes: (guess.min(source_bits * shrink.max(0.2)) * length / 8.0) as u64,
                untouched: false,
            },
        });
    };

    // Size limit: leave room for the file's own bookkeeping, then sound, then give the picture the rest.
    let codec = chosen.unwrap_or(Codec::H264);
    let total = limit_bytes as f64 * 8.0 * 0.965 / length - 3_000.0;
    let audio_kbps = match audio {
        Audio::None => 0.0,
        _ => [160.0, 128.0, 96.0, 64.0, 48.0].into_iter().find(|k| k * 1000.0 <= total * 0.12).unwrap_or(32.0),
    };
    let bits = total - audio_kbps * 1000.0;
    if bits < 40_000.0 {
        return Err("limit-too-small".into());
    }
    let mut ladder = vec![];
    for h in [1440, 1080, 900, 720] {
        ladder.push((h, 60));
    }
    ladder.extend([(720, 30), (540, 30), (480, 30), (360, 30), (240, 30)]);
    let (height, fps) = ladder
        .into_iter()
        .map(|(h, f)| (h.min(top_height), f.min(top_fps)))
        .find(|&(h, f)| bits >= needed(codec, h as f64 * aspect, h as f64, f as f64))
        .unwrap_or((240.min(top_height), 30.min(top_fps)));
    let fraction = bits / needed(codec, height as f64 * aspect, height as f64, fps as f64);
    let quality = match height.min(item.height) {
        _ if fraction < 0.8 => "poor",
        h if h >= 720.min(item.height) => "good",
        h if h >= 480 => "soft",
        _ => "poor",
    };
    // More bits than the recording itself has would be wasted.
    let roomy = needed(codec, height as f64 * aspect, height as f64, fps as f64) * 4.0;
    let bits = bits.min(roomy.max(source_bits * 1.2));
    Ok(Plan {
        start,
        length,
        video: Video::Encode { codec, height, fps, rate: Rate::Bits(bits), keep_hdr: false },
        audio: if audio == Audio::Copy { Audio::Separate } else { audio },
        audio_kbps,
        aspect,
        levels,
        marks,
        limit,
        summary: Summary { quality, height, fps, bytes: limit_bytes.min(((bits + audio_kbps * 1000.0) * length / 8.0) as u64), untouched: false },
    })
}

/// Lets the user stop a running job.
#[derive(Default)]
pub struct Job {
    cancelled: AtomicBool,
    child: Mutex<Option<Child>>,
}

impl Job {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(c) = self.child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Runs FFmpeg and reports 0.0 to 1.0.
    fn run(&self, cmd: &mut Command, length: f64, progress: &dyn Fn(f64)) -> Result<(), String> {
        let mut child = cmd
            .args(["-progress", "pipe:1", "-nostats"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let out = child.stdout.take().unwrap();
        let mut err = child.stderr.take().unwrap();
        // Read errors on the side, otherwise a chatty FFmpeg could fill the pipe and hang.
        let errors = std::thread::spawn(move || {
            let mut text = String::new();
            let _ = err.read_to_string(&mut text);
            text
        });
        *self.child.lock().unwrap() = Some(child);
        if self.is_cancelled() {
            self.cancel();
        }
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.parse::<f64>().ok()) {
                progress((us / 1e6 / length).clamp(0.0, 1.0));
            }
        }
        let status = self.child.lock().unwrap().take().unwrap().wait().map_err(|e| e.to_string())?;
        let errors = errors.join().unwrap_or_default();
        if self.is_cancelled() {
            return Err("cancelled".into());
        }
        if status.success() {
            return Ok(());
        }
        Err(if errors.contains("No space left") { "disk-full".into() } else { errors.trim().to_string() })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Route {
    /// Decode, resize and encode on the graphics card.
    Gpu,
    /// Decode on the processor, encode on the graphics card.
    GpuEncode,
    Cpu,
}

/// Files FFmpeg needs only while it works.
struct Sheets(Vec<Option<PathBuf>>);

impl Sheets {
    /// Writes the picture of each drawing beside `out`.
    fn new(marks: &[Mark], out: &Path) -> Result<Self, String> {
        use base64::Engine;
        let mut sheets = Self(Vec::new());
        for (i, m) in marks.iter().enumerate() {
            let Some(picture) = &m.picture else {
                sheets.0.push(None);
                continue;
            };
            let data = base64::engine::general_purpose::STANDARD.decode(picture).map_err(|e| e.to_string())?;
            let file = out.with_extension(format!("{i}.png"));
            sheets.0.push(Some(file.clone()));
            std::fs::write(file, data).map_err(|e| e.to_string())?;
        }
        Ok(sheets)
    }

    fn add_inputs(&self, c: &mut Command) {
        for file in self.0.iter().flatten() {
            c.arg("-i").arg(file);
        }
    }
}

impl Drop for Sheets {
    fn drop(&mut self) {
        for file in self.0.iter().flatten() {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// How strongly places are blurred, as a part of the picture's height. The page uses the same number.
const BLUR: f64 = 0.025;

/// Continues a filter with the drawings, ending in [drawn]. Blurs come first, so they never cover text.
fn draw(from: &str, marks: &[Mark], sheets: &Sheets, w: i64, h: i64) -> String {
    let mut graph = from.to_string();
    let mut last = "base".to_string();
    graph += "[base]";
    // Colours are stored for every second pixel, so places start and end on even ones.
    let even = |part: f64, of: i64| ((part * of as f64 / 2.0).round() as i64 * 2).clamp(0, of);
    let mut input = 0;
    let numbered: Vec<(usize, i64)> = sheets.0.iter().enumerate().map(|(i, s)| (i, if s.is_some() { input += 1; input } else { 0 })).collect();
    for blurs in [true, false] {
        for &(i, input) in numbered.iter().filter(|(_, input)| (*input == 0) == blurs) {
            let m = &marks[i];
            let (x, y) = (even(m.x, w).min(w - 2), even(m.y, h).min(h - 2));
            let (mw, mh) = ((even(m.x + m.w, w) - x).max(2), (even(m.y + m.h, h) - y).max(2));
            let shown = format!("overlay={x}:{y}:enable='between(t,{:.3},{:.3})'[d{i}]", m.start, m.end);
            graph += &if blurs {
                format!(";[{last}]split[a{i}][b{i}];[b{i}]crop={mw}:{mh}:{x}:{y},gblur=sigma={:.1}:steps=2[c{i}];[a{i}][c{i}]{shown}", h as f64 * BLUR)
            } else {
                format!(";[{input}:v]scale={mw}:{mh}:out_color_matrix=bt709:out_range=tv,format=yuva420p[c{i}];[{last}][c{i}]{shown}")
            };
            last = format!("d{i}");
        }
    }
    graph + &format!(";[{last}]null[drawn]")
}

fn command(tools: &Tools, source: &Path, p: &Plan, sheets: &Sheets, tracks: i64, hdr: bool, route: Route, scale: f64, out: &Path) -> Command {
    let mut c = tools.ffmpeg();
    let encoding = p.video != Video::Copy;
    if encoding && route == Route::Gpu {
        c.args(["-hwaccel", "cuda", "-hwaccel_output_format", "cuda"]);
    }
    c.args(["-ss", &format!("{:.4}", p.start), "-t", &format!("{:.4}", p.length), "-i"]).arg(source);
    sheets.add_inputs(&mut c);

    // Sound
    let level = |track: usize| p.levels[track];
    let limiter = "alimiter=limit=0.97:level=false";
    if p.audio == Audio::Mix {
        let each: String = (0..tracks).map(|i| format!("[0:a:{i}]volume={:.3}[t{i}];", level(i as usize))).collect();
        let inputs: String = (0..tracks).map(|i| format!("[t{i}]")).collect();
        c.args(["-filter_complex", &format!("{each}{inputs}amix=inputs={tracks}:normalize=0:duration=longest,{limiter}[a]")]);
    }
    c.args(["-map", if p.marks.is_empty() { "0:v:0" } else { "[drawn]" }]);
    match p.audio {
        Audio::None => {
            c.arg("-an");
        }
        Audio::Copy => {
            c.args(["-map", "0:a", "-c:a", "copy"]);
        }
        Audio::Separate => {
            c.args(["-map", "0:a"]);
            for i in 0..tracks as usize {
                c.args([&format!("-filter:a:{i}"), &format!("volume={:.3},{limiter}", level(i))]);
            }
        }
        Audio::Mix => {
            c.args(["-map", "[a]"]);
        }
        Audio::Track(i) => {
            c.args(["-map", &format!("0:a:{i}"), "-af", &format!("volume={:.3},{limiter}", level(i as usize))]);
        }
    }
    if !matches!(p.audio, Audio::None | Audio::Copy) {
        c.args(["-c:a", "aac", "-ac", "2", "-b:a", &format!("{:.0}k", p.audio_kbps)]);
    }

    // Picture
    match &p.video {
        Video::Copy => {
            c.args(["-c:v", "copy"]);
        }
        Video::Encode { codec, height, fps, rate, keep_hdr } => {
            // Drawings need to know the exact size.
            let width = if p.marks.is_empty() { -2 } else { (*height as f64 * p.aspect / 2.0).round() as i64 * 2 };
            let mut f = vec![];
            if matches!(rate, Rate::Bits(_)) || *fps < 240 {
                f.push(format!("fps={fps}"));
            }
            let tone = hdr && !keep_hdr;
            let deep = *keep_hdr || tone;
            if route == Route::Gpu {
                f.push(format!("scale_cuda={width}:{height}:format={}", if deep { "p010le" } else { "yuv420p" }));
                if tone {
                    f.push("hwdownload,format=p010le".into());
                } else if !p.marks.is_empty() {
                    f.push("hwdownload,format=yuv420p".into());
                }
            } else {
                f.push(format!("scale={width}:{height}:flags=bicubic"));
                if !tone {
                    f.push(format!("format={}", if deep { "yuv420p10le" } else { "yuv420p" }));
                }
            }
            if tone {
                f.push(TONEMAP.into());
            }
            if p.marks.is_empty() {
                c.args(["-vf", &f.join(",")]);
            } else {
                c.args(["-filter_complex", &draw(&format!("[0:v:0]{}", f.join(",")), &p.marks, sheets, width, *height)]);
            }
            encoder(&mut c, *codec, route != Route::Cpu, *rate, *keep_hdr, scale);
        }
    }
    c.args(["-map_metadata", "0", "-movflags", "+faststart", "-f", "mp4", "-y"]).arg(out);
    c
}

fn encoder(c: &mut Command, codec: Codec, gpu: bool, rate: Rate, deep: bool, scale: f64) {
    let name = match (codec, gpu) {
        (Codec::H264, true) => "h264_nvenc",
        (Codec::Hevc, true) => "hevc_nvenc",
        (Codec::Av1, true) => "av1_nvenc",
        (Codec::H264, false) => "libx264",
        (Codec::Hevc, false) => "libx265",
        (Codec::Av1, false) => "libsvtav1",
    };
    c.args(["-c:v", name]);
    if gpu {
        c.args(["-preset", "p6", "-tune", "hq", "-rc", "vbr", "-multipass", "fullres", "-rc-lookahead", "32"]);
    } else {
        c.args(["-preset", if codec == Codec::Av1 { "8" } else { "medium" }]);
    }
    match codec {
        Codec::H264 => {
            c.args(["-profile:v", "high"]);
        }
        Codec::Hevc => {
            c.args(["-profile:v", if deep { "main10" } else { "main" }, "-tag:v", "hvc1"]);
        }
        Codec::Av1 => {}
    }
    match rate {
        Rate::Quality(q) if gpu => {
            c.args(["-cq", &q.to_string(), "-b:v", "0"]);
        }
        Rate::Quality(q) => {
            c.args(["-crf", &q.to_string()]);
        }
        Rate::Bits(b) => {
            let b = b * scale;
            c.args(["-b:v", &format!("{b:.0}")]);
            if !(codec == Codec::Av1 && !gpu) {
                c.args(["-maxrate", &format!("{:.0}", b * 1.5), "-bufsize", &format!("{:.0}", b * 2.0)]);
            }
        }
    }
    c.args(["-g", "120"]);
}

fn check(tools: &Tools, file: &Path, p: &Plan) -> Result<(), String> {
    let info = media::probe(tools, file)?;
    let drift = (info.duration - p.length).abs();
    // A quick cut starts at the previous full frame, so it may be a little longer.
    let allowed = if p.video == Video::Copy { 12.0 } else { (p.length * 0.02).max(0.5) };
    if info.width == 0 || drift > allowed || (p.audio != Audio::None && info.audio_tracks == 0) {
        return Err("result-damaged".into());
    }
    Ok(())
}

/// Makes the file at `out`, trying the graphics card first, and never returns one above the size limit.
fn make(tools: &Tools, item: &Item, p: &Plan, job: &Job, out: &Path, progress: &dyn Fn(f64)) -> Result<(), String> {
    let source = Path::new(&item.path);
    let routes: &[Route] = match p.video {
        Video::Copy => &[Route::Cpu],
        _ if tools.has_nvenc() => &[Route::Gpu, Route::GpuEncode, Route::Cpu],
        _ => &[Route::Cpu],
    };
    let mut last = String::new();
    let mut p = p.clone();
    let sheets = Sheets::new(&p.marks, out)?;
    for &route in routes {
        let mut scale = 1.0;
        for attempt in 0..5 {
            let mut cmd = command(tools, source, &p, &sheets, item.audio_tracks, item.hdr, route, scale, out);
            let made = job.run(&mut cmd, p.length, progress).and_then(|_| check(tools, out, &p));
            if let Err(e) = made {
                let _ = std::fs::remove_file(out);
                if e == "cancelled" || e == "disk-full" {
                    return Err(e);
                }
                last = e;
                break; // next route
            }
            let size = std::fs::metadata(out).map_err(|e| e.to_string())?.len();
            match p.limit {
                Some(limit) if size > limit => {
                    let _ = std::fs::remove_file(out);
                    if p.video == Video::Copy {
                        return Err("too-big".into());
                    }
                    scale *= (limit as f64 / size as f64) * 0.95;
                    // Asking for fewer bits didn't help, so the picture itself has to get smaller.
                    if let (1.., Video::Encode { height, .. }) = (attempt, &mut p.video) {
                        *height = (*height * 2 / 3 / 2 * 2).max(144);
                        scale = 1.0;
                    }
                    last = "too-big".into();
                }
                _ => return Ok(()),
            }
        }
    }
    Err(last)
}

/// Plans and makes a clip. A quick cut of a busy part can turn out bigger than the video's average
/// suggested, and is then compressed instead.
pub fn make_clip(tools: &Tools, item: &Item, o: &Options, job: &Job, out: &Path, progress: &dyn Fn(f64)) -> Result<(), String> {
    let first = plan(item, o)?;
    match make(tools, item, &first, job, out, progress) {
        Err(e) if e == "too-big" && first.video == Video::Copy => {
            make(tools, item, &plan(item, &Options { exact: true, ..o.clone() })?, job, out, progress)
        }
        result => result,
    }
}

/// Longer ones get huge and take a lot of memory to make.
pub const GIF_SECONDS: f64 = 30.0;

/// Makes a GIF, or a file with just the sound (mp3 or ogg).
pub fn make_other(tools: &Tools, item: &Item, o: &Options, format: &str, width: i64, job: &Job, out: &Path, progress: &dyn Fn(f64)) -> Result<(), String> {
    let p = plan(item, &Options { target_mb: None, audio: if o.audio == "none" { "auto".into() } else { o.audio.clone() }, ..o.clone() })?;
    let mut c = tools.ffmpeg();
    c.args(["-ss", &format!("{:.4}", p.start), "-t", &format!("{:.4}", p.length), "-i"]).arg(&item.path);
    let sheets = Sheets::new(if format == "gif" { &p.marks } else { &[] }, out)?;
    sheets.add_inputs(&mut c);
    if format == "gif" {
        if p.length > GIF_SECONDS + 0.05 {
            return Err("gif-too-long".into());
        }
        let width = width.clamp(160, 960).min(item.width) / 2 * 2;
        let height = (width as f64 / p.aspect / 2.0).round() as i64 * 2;
        let tone = if item.hdr { format!(",{TONEMAP}") } else { String::new() };
        // A GIF only has 256 colours, so they are picked from this very clip.
        let picture = draw(&format!("[0:v:0]fps=15,scale={width}:{height}:flags=lanczos{tone}"), &p.marks, &sheets, width, height);
        c.args(["-filter_complex", &format!("{picture};[drawn]split[left][right];[left]palettegen=stats_mode=diff[colors];[right][colors]paletteuse=dither=bayer:bayer_scale=4")]);
        c.args(["-loop", "0", "-f", "gif"]);
    } else {
        let tracks: Vec<i64> = match p.audio {
            _ if item.audio_tracks == 0 => return Err("no-sound".into()),
            Audio::Track(i) => vec![i],
            _ => (0..item.audio_tracks).collect(),
        };
        let each: String = tracks.iter().map(|&i| format!("[0:a:{i}]volume={:.3}[t{i}];", p.levels[i as usize])).collect();
        let inputs: String = tracks.iter().map(|i| format!("[t{i}]")).collect();
        c.args(["-filter_complex", &format!("{each}{inputs}amix=inputs={}:normalize=0:duration=longest,alimiter=limit=0.97:level=false[a]", tracks.len())]);
        c.args(["-map", "[a]", "-ac", "2"]);
        c.args(if format == "ogg" { ["-c:a", "libvorbis", "-q:a", "6", "-f", "ogg"] } else { ["-c:a", "libmp3lame", "-b:a", "192k", "-f", "mp3"] });
    }
    let made = job.run(c.arg("-y").arg(out), p.length, progress);
    if made.is_err() {
        let _ = std::fs::remove_file(out);
    }
    made
}

/// A free name in `folder`: "name.mp4", then "name (2).mp4".
pub fn free_name(folder: &Path, stem: &str, ext: &str) -> PathBuf {
    (1..)
        .map(|n| folder.join(if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") }))
        .find(|p| !p.exists())
        .unwrap()
}

/// Gives a finished temporary file its real name without replacing anything.
pub fn finish(temp: &Path, folder: &Path, stem: &str, ext: &str) -> Result<PathBuf, String> {
    let mut last = String::new();
    for _ in 0..5 {
        let to = free_name(folder, stem, ext);
        match win::rename_no_replace(temp, &to) {
            Ok(()) => return Ok(to),
            Err(e) => last = e,
        }
    }
    let _ = std::fs::remove_file(temp);
    Err(last)
}

pub fn temp_file(folder: &Path, ext: &str) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    Ok(folder.join(format!("{TEMP_PREFIX}{stamp}.{ext}")))
}

/// Saves one frame at full size, in normal colours, with the drawings that are on it at that moment.
pub fn save_frame(tools: &Tools, item: &Item, at: f64, marks: &[Mark], out: &Path) -> Result<(), String> {
    // FFmpeg takes the first frame that starts after the given time, but the player shows the one that started before it.
    let marks: Vec<Mark> = marks.iter().filter(|m| m.start <= at && m.end >= at).map(|m| Mark { start: 0.0, end: 1.0, ..m.clone() }).collect();
    let sheets = Sheets::new(&marks, out)?;
    let shown = at - 0.9 / if item.fps > 0.0 { item.fps } else { 60.0 };
    let at = shown.clamp(0.0, (item.duration - 0.05).max(0.0));
    let mut cmd = tools.ffmpeg();
    cmd.args(["-ss", &format!("{at:.4}"), "-i"]).arg(&item.path);
    sheets.add_inputs(&mut cmd);
    let tone = if item.hdr { TONEMAP } else { "null" };
    cmd.args(["-filter_complex", &draw(&format!("[0:v:0]{tone}"), &marks, &sheets, item.width, item.height), "-map", "[drawn]", "-frames:v", "1"]);
    media::run(cmd.args(["-update", "1", "-y"]).arg(out), out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(codec: &str, w: i64, h: i64, fps: f64, secs: f64, mbps: f64) -> Item {
        serde_json::from_value(serde_json::json!({
            "id": 1, "path": "x.mp4", "name": "x", "ext": "mp4", "game": "", "kind": "video",
            "size": (secs * mbps * 125_000.0) as i64, "taken": 0, "date_label": "", "time_label": "",
            "duration": secs, "width": w, "height": h, "fps": fps, "codec": codec, "hdr": false,
            "audio_tracks": 1, "favorite": false, "review": 0, "status": 1, "thumb": null
        }))
        .unwrap()
    }

    fn limit(mb: f64) -> Options {
        Options { target_mb: Some(mb), ..Default::default() }
    }

    #[test]
    fn an_unchanged_video_is_shared_as_it_is() {
        let p = plan(&clip("av1", 1920, 1080, 60.0, 30.0, 20.0), &Options::default()).unwrap();
        assert!(p.summary.untouched && p.video == Video::Copy);
    }

    #[test]
    fn trimming_or_louder_sound_alone_never_re_encodes_the_picture() {
        let item = clip("hevc", 3840, 2160, 60.0, 30.0, 80.0);
        let p = plan(&item, &Options { start: 5.0, end: 10.0, volume: 2.0, ..Default::default() }).unwrap();
        assert!(p.video == Video::Copy && p.audio == Audio::Separate && !p.summary.untouched);
        let exact = plan(&item, &Options { start: 5.0, end: 10.0, exact: true, ..Default::default() }).unwrap();
        assert!(exact.video != Video::Copy);
    }

    #[test]
    fn longer_clips_get_smaller_pictures_and_a_warning() {
        let q = |secs| plan(&clip("h264", 3840, 2160, 60.0, secs, 50.0), &limit(20.0)).unwrap().summary;
        let (short, medium, long) = (q(15.0), q(90.0), q(900.0));
        assert!(short.height >= 1080 && short.quality == "good", "{short:?}");
        assert!(medium.height < short.height, "{medium:?}");
        assert!(long.quality == "poor" && long.height <= 360, "{long:?}");
        assert_eq!(plan(&clip("h264", 1920, 1080, 60.0, 7200.0, 50.0), &limit(1.0)).unwrap_err(), "limit-too-small");
    }

    #[test]
    fn the_microphone_has_its_own_level() {
        let mut item = clip("hevc", 1920, 1080, 60.0, 30.0, 20.0);
        let quieter = Options { mic: 0.5, ..Default::default() };
        assert!(plan(&item, &quieter).unwrap().audio == Audio::Copy, "there is no microphone track to change");
        item.audio_tracks = 2;
        let p = plan(&item, &quieter).unwrap();
        assert!(p.audio == Audio::Separate && p.levels == [1.0, 0.5] && p.video == Video::Copy);
        let cmd = |p: &Plan| format!("{:?}", command(&Tools::new(PathBuf::new()), Path::new("x"), p, &Sheets(vec![]), 2, false, Route::Cpu, 1.0, Path::new("y")));
        assert!(cmd(&p).contains("volume=0.500"));
        let mixed = plan(&item, &Options { volume: 2.0, mic: 0.5, ..limit(20.0) }).unwrap();
        assert!(cmd(&mixed).contains("[0:a:0]volume=2.000[t0];[0:a:1]volume=0.500[t1];"));
    }

    #[test]
    fn every_named_track_has_its_own_level() {
        let mut item = clip("h264", 1920, 1080, 60.0, 30.0, 20.0);
        item.audio_tracks = 3;
        item.tracks = "game,chat,mic".into();
        let p = plan(&item, &Options { chat: 0.2, mic: 2.0, ..Default::default() }).unwrap();
        assert!(p.levels == [1.0, 0.2, 2.0] && p.video == Video::Copy && p.audio == Audio::Separate);
        assert!(plan(&item, &Options { audio: "mic".into(), ..Default::default() }).unwrap().audio == Audio::Track(2));
    }

    #[test]
    fn drawings_need_a_new_picture_only_while_they_show() {
        let item = clip("hevc", 1920, 1080, 60.0, 30.0, 20.0);
        let blur = Mark { start: 5.0, end: 8.0, x: 0.1, y: 0.1, w: 0.2, h: 0.2, picture: None };
        let text = Mark { start: 6.0, picture: Some("AAAA".into()), ..blur.clone() };
        let o = |start, end| Options { start, end, marks: vec![text.clone(), blur.clone()], ..Default::default() };
        assert!(plan(&item, &o(10.0, 20.0)).unwrap().video == Video::Copy, "they are outside the clip");
        let p = plan(&item, &o(4.0, 20.0)).unwrap();
        assert!(p.video != Video::Copy && p.marks[1].start == 1.0 && !p.summary.untouched);
        let graph = draw("[0:v:0]null", &p.marks, &Sheets(vec![Some("a.png".into()), None]), 1920, 1080);
        assert!(graph.contains("crop=384:216:192:108") && graph.contains("between(t,1.000,4.000)"), "{graph}");
        assert!(graph.find("gblur").unwrap() < graph.find("[1:v]").unwrap(), "text goes on top of blurs");
    }

    #[test]
    fn small_h264_clips_are_cut_without_quality_loss() {
        let p = plan(&clip("h264", 1920, 1080, 60.0, 6.0, 6.0), &limit(20.0)).unwrap();
        assert_eq!(p.summary.quality, "lossless");
        let again = plan(&clip("h264", 1920, 1080, 60.0, 60.0, 20.0), &Options { start: 10.0, end: 15.0, exact: true, ..limit(20.0) }).unwrap();
        assert!(again.video != Video::Copy, "the retry after a cut that came out too big must compress");
        let av1 = plan(&clip("av1", 1920, 1080, 60.0, 6.0, 6.0), &limit(20.0)).unwrap();
        assert!(av1.video != Video::Copy, "AV1 is converted so it plays everywhere");
    }

    #[test]
    fn the_picture_is_never_enlarged() {
        let s = plan(&clip("av1", 1280, 720, 30.0, 5.0, 8.0), &limit(50.0)).unwrap().summary;
        assert_eq!((s.height, s.fps), (720, 30));
    }
}
