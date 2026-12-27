mod codecs;
mod export;
mod jxr;
mod library;
mod media;
mod moments;
mod share;
#[path = "../../installer/src/release.rs"]
mod updates;
mod win;

use export::{Job, Options, Summary};
use export::Mark;
use library::{Flag, Item, Library, Link, Tag};
use media::{Highlight, Preview, Tools};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::{Arc, Mutex};
use tauri::ipc::Response;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow};

type Res<T> = Result<T, String>;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Settings {
    /// Empty until the first-run screen is finished.
    folder: Option<String>,
    /// Other folders with recordings, such as the one of SteelSeries Moments.
    more_folders: Vec<String>,
    lang: String,
    theme: String,
    /// None follows Windows.
    accent: Option<String>,
    /// Where new clips go. None is Videos\\ZipClip.
    clips_folder: Option<String>,
    /// Size limit of the person's Discord account: free, basic or nitro.
    discord: String,
    autoplay: bool,
    /// What "Surprise me" picks from: all, favorites or clips.
    surprise: String,
    check_updates: bool,
    /// Another GitHub repository to get updates from. Empty uses the official one.
    update_repo: String,
    /// The question about missing video formats was already shown.
    codecs_checked: bool,
    /// A filebin server to use instead of filebin.net. Empty uses filebin.net.
    filebin_url: String,
    /// The version that ran last, to show what is new after an update.
    last_version: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: None,
            more_folders: Vec::new(),
            lang: "en".into(),
            theme: "system".into(),
            accent: None,
            clips_folder: None,
            discord: "free".into(),
            autoplay: true,
            surprise: "all".into(),
            check_updates: true,
            update_repo: String::new(),
            codecs_checked: false,
            filebin_url: String::new(),
            last_version: String::new(),
        }
    }
}

struct App {
    settings_path: PathBuf,
    settings: Mutex<Settings>,
    library: Library,
    preview: Mutex<Option<(u32, Arc<Preview>)>>,
    /// Where new clips are saved unless another folder is chosen: Videos\\ZipClip.
    default_made: PathBuf,
    /// Short-lived files, emptied at every start.
    work: PathBuf,
    /// The voice track being copied out for the preview.
    mic: Mutex<Option<Child>>,
    /// The sound being measured for the graph.
    listening: Mutex<Option<Child>>,
    /// Finished graphs by file and size.
    graphs: Mutex<HashMap<(i64, i64), Sound>>,
    /// Files of the last deletion, for Undo.
    deleted: Mutex<Vec<PathBuf>>,
    job: Mutex<Option<Arc<Job>>>,
    /// The last file made, so sharing right after saving doesn't convert twice.
    last_made: Mutex<Option<(i64, String, PathBuf)>>,
    /// Shared files downloaded since the start, which may be shown in their folder.
    downloaded: Mutex<Vec<PathBuf>>,
}

impl App {
    fn folder(&self) -> Res<String> {
        self.settings.lock().unwrap().folder.clone().ok_or_else(|| "no-folder".into())
    }

    /// Every folder with recordings, then the one for new clips.
    fn roots(&self) -> Res<Vec<String>> {
        let mut roots = vec![self.folder()?];
        roots.extend(self.settings.lock().unwrap().more_folders.iter().cloned());
        roots.push(self.made().to_string_lossy().into());
        Ok(roots)
    }

    /// The folder for new clips, with one folder per game inside.
    fn made(&self) -> PathBuf {
        self.settings.lock().unwrap().clips_folder.as_ref().map(PathBuf::from).unwrap_or_else(|| self.default_made.clone())
    }

    /// Only files in the library's folders may be shown, copied or dragged.
    fn known(&self, path: &Path) -> bool {
        self.roots().is_ok_and(|r| r.iter().any(|f| path.starts_with(f))) || path.starts_with(self.passing()) || self.downloaded.lock().unwrap().iter().any(|d| d == path)
    }

    /// Files made only to be pasted somewhere. Emptied at every start together with the rest of `work`.
    fn passing(&self) -> PathBuf {
        self.work.join("clipboard")
    }

    /// A new folder in there, so the file can have its proper name. Files that were pasted long ago are removed.
    fn passing_folder(&self) -> Res<PathBuf> {
        for old in std::fs::read_dir(self.passing()).into_iter().flatten().flatten() {
            let age = old.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
            if age.is_some_and(|a| a.as_secs() > 3600) {
                let _ = std::fs::remove_dir_all(old.path());
            }
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let folder = self.passing().join(stamp.to_string());
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        Ok(folder)
    }

    /// Lets go of the file on screen, because Windows can't rename or move an open one.
    fn release_files(&self) {
        if let Some(mut c) = self.listening.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        self.stop_preview();
    }

    fn stop_preview(&self) {
        if let Some(mut c) = self.mic.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        if let Some((_, p)) = self.preview.lock().unwrap().take() {
            p.stop();
        }
    }
}

#[derive(Serialize)]
struct Startup {
    settings: Settings,
    suggested_folder: Option<String>,
    /// Where SteelSeries Moments keeps its clips, if it is on this PC.
    moments_folder: Option<String>,
    accent: Option<String>,
    region: String,
    default_clips: String,
    version: &'static str,
    update_key: bool,
}

#[tauri::command(async)]
fn startup(app: AppHandle, state: State<App>) -> Startup {
    Startup {
        settings: state.settings.lock().unwrap().clone(),
        suggested_folder: win::shadowplay_folder(app.path().video_dir().ok()).map(|p| p.to_string_lossy().into()),
        moments_folder: moments::folder(app.path().video_dir().ok()).map(|p| p.to_string_lossy().into()),
        accent: win::accent(),
        region: win::region(),
        default_clips: state.default_made.to_string_lossy().into(),
        version: env!("CARGO_PKG_VERSION"),
        update_key: updates::secret().is_some(),
    }
}

#[tauri::command]
fn windows_accent() -> Option<String> {
    win::accent()
}

#[tauri::command(async)]
fn save_settings(app: AppHandle, state: State<App>, settings: Settings) -> Res<()> {
    // Only what was just typed is checked, so an old mistake can't stop other settings from being saved.
    {
        let old = state.settings.lock().unwrap();
        if settings.filebin_url != old.filebin_url {
            share::filebin_host(&settings.filebin_url)?;
        }
        if settings.update_repo != old.update_repo && !settings.update_repo.trim().is_empty() {
            updates::repo(&settings.update_repo).ok_or("bad-repo")?;
        }
    }
    for f in [&settings.folder, &settings.clips_folder].into_iter().flatten().chain(&settings.more_folders) {
        allow_folder(&app, f)?;
    }
    let json = serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?;
    // Write beside and swap, so a crash can't leave half a settings file.
    let tmp = state.settings_path.with_extension("tmp");
    std::fs::write(&tmp, json).and_then(|_| std::fs::rename(&tmp, &state.settings_path)).map_err(|e| e.to_string())?;
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

fn allow_folder(app: &AppHandle, folder: &str) -> Res<()> {
    app.asset_protocol_scope().allow_directory(folder, true).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn list_items(state: State<App>) -> Res<Vec<Item>> {
    let roots = state.roots()?;
    state.library.list(&roots.iter().map(String::as_str).collect::<Vec<_>>())
}

#[tauri::command(async)]
fn rescan(app: AppHandle, state: State<App>) -> Res<bool> {
    let roots = state.roots()?;
    let mut changed = false;
    for (i, root) in roots.iter().enumerate() {
        let path = Path::new(root);
        // Only the first folder has to be there. Others may be on a drive that isn't connected.
        if i == 0 && !path.is_dir() {
            return Err("folder-missing".into());
        }
        // One inside another is already covered by it. Of two that are the same, the first counts.
        let covered = roots.iter().map(Path::new).enumerate().any(|(j, r)| j != i && path.starts_with(r) && r.is_dir() && (!r.starts_with(path) || j < i));
        if !covered && path.is_dir() {
            changed |= state.library.rescan(&app, root)?;
        }
    }
    Ok(changed)
}

#[tauri::command(async)]
fn set_favorite(state: State<App>, id: i64, on: bool) -> Res<()> {
    state.library.set_flag(&[id], Flag::Favorite, on as i64)
}

#[tauri::command(async)]
fn set_review(state: State<App>, ids: Vec<i64>, value: i64) -> Res<()> {
    state.library.set_flag(&ids, Flag::Review, value.clamp(0, 2))
}

#[tauri::command(async)]
fn rename_item(state: State<App>, id: i64, name: String) -> Res<Item> {
    state.release_files();
    state.library.rename(id, &name)
}

#[tauri::command(async)]
fn recycle_items(window: WebviewWindow, state: State<App>, ids: Vec<i64>) -> Res<Vec<i64>> {
    state.release_files();
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let before: Vec<(i64, PathBuf)> = ids.iter().filter_map(|id| Some((*id, state.library.get(*id).ok()?.path.into()))).collect();
    let gone = state.library.recycle(owner, &ids)?;
    *state.deleted.lock().unwrap() = before.into_iter().filter(|(id, _)| gone.contains(id)).map(|(_, p)| p).collect();
    Ok(gone)
}

/// Takes the last deletion back. Returns how many files could not be restored.
#[tauri::command(async)]
fn undo_recycle(state: State<App>) -> usize {
    let files = std::mem::take(&mut *state.deleted.lock().unwrap());
    files.len() - win::restore(&files)
}

#[derive(Serialize)]
struct Disk {
    free: u64,
    total: u64,
    drive: String,
}

/// The drive with the recordings, then the one with the clips if that is another.
#[tauri::command(async)]
fn disk_space(state: State<App>) -> Res<Vec<Disk>> {
    let mut disks: Vec<Disk> = Vec::new();
    for folder in state.roots()?.into_iter().map(PathBuf::from) {
        let drive = folder.components().next().map(|c| c.as_os_str().to_string_lossy().to_string()).unwrap_or_default();
        // The clips folder may not exist yet, its drive does.
        let space = win::disk_space(&folder).or_else(|| win::disk_space(Path::new(&format!("{drive}\\"))));
        if let (Some((free, total)), false) = (space, disks.iter().any(|d| d.drive == drive)) {
            disks.push(Disk { free, total, drive });
        }
    }
    Ok(disks)
}

#[derive(Serialize, Clone)]
struct Sound {
    graphs: Vec<Vec<u8>>,
    highlight: Option<Highlight>,
}

/// Loudness over time for the first three sound tracks, 600 values each, and the part worth looking at.
#[tauri::command(async)]
fn loudness(state: State<App>, id: i64) -> Res<Sound> {
    let item = state.library.get(id)?;
    let key = (item.id, item.size);
    if let Some(ready) = state.graphs.lock().unwrap().get(&key) {
        return Ok(ready.clone());
    }
    let mut graphs = Vec::new();
    for track in 0..item.audio_tracks.min(3) {
        let mut child = media::sound_samples(&state.library.tools, Path::new(&item.path), track)?;
        let (out, number) = (child.stdout.take().ok_or("no output")?, child.id());
        if let Some(mut old) = state.listening.lock().unwrap().replace(child) {
            let _ = old.kill();
            let _ = old.wait();
        }
        graphs.push(media::loudness(out, item.duration, 600));
        // Another file took over, or this one had to be let go.
        let mine = state.listening.lock().unwrap().take_if(|c| c.id() == number);
        if !mine.ok_or("stopped")?.wait().is_ok_and(|s| s.success()) {
            return Err("unreadable".into());
        }
    }
    let highlight = media::known_highlight(&state.library.times(id), item.duration).or_else(|| media::loud_highlight(graphs.first()?, item.duration));
    let sound = Sound { graphs, highlight };
    state.graphs.lock().unwrap().insert(key, sound.clone());
    Ok(sound)
}

#[tauri::command(async)]
fn set_trim(state: State<App>, id: i64, start: f64, end: f64) -> Res<()> {
    state.library.set_trim(id, start.max(0.0), end.max(0.0))
}

#[tauri::command(async)]
fn set_marks(state: State<App>, id: i64, marks: String) -> Res<()> {
    state.library.set_marks(id, &marks)
}

#[tauri::command(async)]
fn list_tags(state: State<App>) -> Res<Vec<Tag>> {
    state.library.tags()
}

#[tauri::command(async)]
fn save_tag(state: State<App>, id: Option<i64>, name: String, color: String) -> Res<i64> {
    state.library.save_tag(id, &name, &color)
}

#[tauri::command(async)]
fn delete_tag(state: State<App>, id: i64) -> Res<()> {
    state.library.delete_tag(id)
}

#[tauri::command(async)]
fn set_tag(state: State<App>, ids: Vec<i64>, tag: i64, on: bool) -> Res<()> {
    state.library.set_tag(&ids, tag, on)
}

/// A sound track as its own file, so it can be heard and changed apart from the game.
#[tauri::command(async)]
fn voice(state: State<App>, id: i64, track: i64) -> Res<String> {
    let item = state.library.get(id)?;
    let out = state.work.join(format!("voice-{}-{}-{track}.m4a", item.id, item.size));
    if !out.exists() {
        let temp = export::temp_file(&state.work, "m4a")?;
        let child = media::voice(&state.library.tools, Path::new(&item.path), track, &temp)?;
        let number = child.id();
        if let Some(mut old) = state.mic.lock().unwrap().replace(child) {
            let _ = old.kill();
            let _ = old.wait();
        }
        // Looks in now and then instead of waiting, so another file can take over or stop it.
        let worked = loop {
            {
                let mut current = state.mic.lock().unwrap();
                let Some(c) = current.as_mut().filter(|c| c.id() == number) else { break false };
                if let Some(status) = c.try_wait().map_err(|e| e.to_string())? {
                    *current = None;
                    break status.success();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        };
        if !worked || std::fs::rename(&temp, &out).is_err() {
            let _ = std::fs::remove_file(&temp);
            return Err("stopped".into());
        }
    }
    Ok(out.to_string_lossy().into())
}

#[tauri::command(async)]
fn show_in_folder(state: State<App>, id: i64) -> Res<()> {
    win::show_in_folder(Path::new(&state.library.get(id)?.path))
}

#[tauri::command(async)]
fn open_recycle_bin() -> Res<()> {
    std::process::Command::new("explorer.exe").arg("shell:RecycleBinFolder").spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn installed_codecs() -> codecs::Codecs {
    codecs::installed()
}

#[tauri::command(async)]
fn open_codec_page(name: String) -> Res<()> {
    win::open(codecs::page(&name).ok_or("unknown format")?)
}

/// Path of a picture the page can show. HDR formats are converted once and cached.
#[tauri::command(async)]
fn viewable_image(state: State<App>, id: i64) -> Res<String> {
    viewable(&state, &state.library.get(id)?)
}

fn viewable(state: &App, item: &Item) -> Res<String> {
    if !matches!(item.ext.as_str(), "jxr" | "wdp" | "exr") {
        return Ok(item.path.clone());
    }
    let out = state.library.cache.join(format!("{}-{}-full.jpg", item.id, item.size));
    if !out.exists() {
        media::image_to_jpeg(&state.library.tools, Path::new(&item.path), 3840, &out)?;
    }
    Ok(out.to_string_lossy().into())
}

#[derive(Serialize)]
struct PreviewStarted {
    session: u32,
    has_audio: bool,
}

#[tauri::command(async)]
fn preview_start(state: State<App>, id: i64, at: f64) -> Res<PreviewStarted> {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(1);
    state.stop_preview();
    let item = state.library.get(id)?;
    let p = Preview::start(&state.library.tools, Path::new(&item.path), at.max(0.0), item.hdr)?;
    let session = NEXT.fetch_add(1, Ordering::Relaxed);
    if let Some((_, old)) = state.preview.lock().unwrap().replace((session, p)) {
        old.stop();
    }
    Ok(PreviewStarted { session, has_audio: item.audio_tracks > 0 })
}

#[tauri::command(async)]
fn preview_read(state: State<App>, session: u32) -> Response {
    let current = state.preview.lock().unwrap().as_ref().filter(|(s, _)| *s == session).map(|(_, p)| p.clone());
    Response::new(current.map(|p| p.read()).unwrap_or_default())
}

#[tauri::command(async)]
fn preview_stop(state: State<App>, session: u32) {
    let mut current = state.preview.lock().unwrap();
    if current.as_ref().is_some_and(|(s, _)| *s == session) {
        if let Some((_, p)) = current.take() {
            p.stop();
        }
    }
}

/// One small picture for the trim timeline.
#[tauri::command(async)]
fn strip_frame(state: State<App>, id: i64, at: f64) -> Res<Response> {
    let item = state.library.get(id)?;
    media::strip_frame(&state.library.tools, Path::new(&item.path), at, item.hdr).map(Response::new)
}

/// What the current choices will produce.
#[tauri::command(async)]
fn plan_export(state: State<App>, id: i64, options: Options) -> Res<Summary> {
    export::plan(&state.library.get(id)?, &options).map(|p| p.summary)
}

#[derive(Serialize, Clone)]
struct Progress {
    phase: &'static str,
    done: f64,
}

#[derive(Serialize)]
struct Done {
    name: String,
    path: Option<String>,
    size: u64,
    url: Option<String>,
    /// Set when the original could not be moved to the Recycle Bin, so both files exist.
    original_kept: bool,
}

fn reporter(app: &AppHandle, phase: &'static str) -> impl Fn(f64) + Sync {
    let (app, last) = (app.clone(), Mutex::new(-1.0));
    move |done: f64| {
        let mut last = last.lock().unwrap();
        if (done - *last).abs() >= 0.005 {
            *last = done;
            let _ = app.emit("job", Progress { phase, done });
        }
    }
}

/// Runs one job at a time and lets `cancel_job` stop it.
fn with_job<T>(state: &App, work: impl FnOnce(&Job) -> Res<T>) -> Res<T> {
    let job = Arc::new(Job::default());
    {
        let mut current = state.job.lock().unwrap();
        if current.is_some() {
            return Err("busy".into());
        }
        *current = Some(job.clone());
    }
    let result = work(&job);
    *state.job.lock().unwrap() = None;
    result
}

fn game_folder(state: &App, item: &Item) -> PathBuf {
    if item.game.is_empty() { state.made() } else { state.made().join(&item.game) }
}

/// Puts a clip on the clipboard for pasting into a chat, without saving it among the clips.
#[tauri::command(async)]
fn clip_to_clipboard(app: AppHandle, state: State<App>, id: i64, options: Options, name: String) -> Res<Done> {
    let item = state.library.get(id)?;
    let name = name.trim().trim_end_matches('.');
    if !library::valid_name(name) {
        return Err("bad-name".into());
    }
    let path = if export::plan(&item, &options)?.summary.untouched {
        PathBuf::from(&item.path)
    } else {
        let folder = state.passing_folder()?;
        let temp = export::temp_file(&folder, "mp4")?;
        with_job(&state, |job| export::make_clip(&state.library.tools, &item, &options, job, &temp, &reporter(&app, "convert")))?;
        let path = export::finish(&temp, &folder, name, "mp4")?;
        *state.last_made.lock().unwrap() = Some((id, format!("{options:?}"), path.clone()));
        path
    };
    win::copy_file(&path)?;
    done(path, None, false)
}

/// Saves a new clip. With `replace`, the original goes to the Recycle Bin once the new file is checked.
#[tauri::command(async)]
fn export_clip(app: AppHandle, window: WebviewWindow, state: State<App>, id: i64, options: Options, name: String, replace: bool) -> Res<Done> {
    let item = state.library.get(id)?;
    if replace && item.favorite {
        return Err("favorite".into());
    }
    export::plan(&item, &options)?;
    // A replacement gets a passing name first, and the original's once that is free.
    let name = if replace { format!("{} (new)", item.name) } else { name.trim().trim_end_matches('.').to_string() };
    if !library::valid_name(&name) {
        return Err("bad-name".into());
    }
    let source = Path::new(&item.path);
    let folder = if replace { source.parent().unwrap_or(source).to_path_buf() } else { game_folder(&state, &item) };
    let temp = export::temp_file(&folder, "mp4")?;
    with_job(&state, |job| export::make_clip(&state.library.tools, &item, &options, job, &temp, &reporter(&app, "convert")))?;
    if replace {
        // Keep the original's date so the new clip stays in the same place in the library.
        if let Ok(t) = std::fs::metadata(source).and_then(|m| m.modified()) {
            let _ = std::fs::File::options().write(true).open(&temp).and_then(|f| f.set_modified(t));
        }
    }
    // The new clip is safely in place before the original goes anywhere.
    let mut path = export::finish(&temp, &folder, &name, "mp4")?;
    let mut original_kept = false;
    if replace {
        state.release_files();
        let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
        original_kept = !state.library.recycle(owner, &[id]).is_ok_and(|gone| gone.contains(&id));
        let original_name = folder.join(format!("{}.mp4", item.name));
        if !original_kept && win::rename_no_replace(&path, &original_name).is_ok() {
            path = original_name;
        }
        if !original_kept {
            let _ = state.library.inherit(id, &path);
        }
    }
    if !replace {
        *state.last_made.lock().unwrap() = Some((id, format!("{options:?}"), path.clone()));
    }
    done(path, None, original_kept)
}

/// Saves a GIF or just the sound of the chosen part.
#[tauri::command(async)]
fn export_other(app: AppHandle, state: State<App>, id: i64, options: Options, format: String, width: i64, name: String, clipboard: bool) -> Res<Done> {
    let ext = ["gif", "mp3", "ogg"].into_iter().find(|f| *f == format).ok_or("unknown format")?;
    let item = state.library.get(id)?;
    let name = name.trim().trim_end_matches('.');
    if !library::valid_name(name) {
        return Err("bad-name".into());
    }
    let folder = if clipboard { state.passing_folder()? } else { game_folder(&state, &item) };
    let temp = export::temp_file(&folder, ext)?;
    with_job(&state, |job| export::make_other(&state.library.tools, &item, &options, ext, width, job, &temp, &reporter(&app, "convert")))?;
    let path = export::finish(&temp, &folder, name, ext)?;
    if clipboard {
        win::copy_file(&path)?;
    }
    done(path, None, false)
}

fn shrink_options(codec: String, quality: String, height: i64) -> Options {
    // Never "high": that can leave the picture as it is and save nothing.
    // The sound tracks stay apart, because this replaces the recording itself.
    Options { codec, height, audio: "separate".into(), quality: if quality == "low" { quality } else { "normal".into() }, ..Options::default() }
}

/// Expected size of each video after shrinking.
#[tauri::command(async)]
fn plan_shrink(state: State<App>, ids: Vec<i64>, codec: String, quality: String, height: i64) -> Vec<(i64, u64)> {
    let options = shrink_options(codec, quality, height);
    ids.into_iter().filter_map(|id| Some((id, export::plan(&state.library.get(id).ok()?, &options).ok()?.summary.bytes))).collect()
}

/// Converts one video to a smaller format in place. Returns the new size, or None when it wouldn't get
/// at least a tenth smaller and was left alone.
#[tauri::command(async)]
fn shrink_item(app: AppHandle, window: WebviewWindow, state: State<App>, id: i64, codec: String, quality: String, height: i64) -> Res<Option<u64>> {
    let item = state.library.get(id)?;
    if item.favorite {
        return Err("favorite".into());
    }
    let source = Path::new(&item.path);
    let temp = export::temp_file(source.parent().unwrap_or(source), "mp4")?;
    let options = shrink_options(codec, quality, height);
    with_job(&state, |job| export::make_clip(&state.library.tools, &item, &options, job, &temp, &reporter(&app, "convert")))?;
    let size = std::fs::metadata(&temp).map_err(|e| e.to_string())?.len();
    if size as f64 > item.size as f64 * 0.9 {
        let _ = std::fs::remove_file(&temp);
        return Ok(None);
    }
    state.release_files();
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let replaced = state.library.replace_file(owner, id, &temp);
    let _ = std::fs::remove_file(&temp); // Only still there when it didn't work.
    replaced.map(|_| Some(size))
}

fn done(path: PathBuf, url: Option<String>, original_kept: bool) -> Res<Done> {
    Ok(Done {
        name: path.file_name().unwrap_or_default().to_string_lossy().into(),
        size: std::fs::metadata(&path).map_err(|e| e.to_string())?.len(),
        path: Some(path.to_string_lossy().into()),
        url,
        original_kept,
    })
}

/// Uploads a clip or picture and returns the link. `seconds` is how long tmpfiles keeps it.
#[tauri::command(async)]
fn share_item(app: AppHandle, state: State<App>, id: i64, options: Options, service: String, seconds: u32) -> Res<Done> {
    let service = share::Service::parse(&service).ok_or("upload-failed")?;
    let host = share::filebin_host(&state.settings.lock().unwrap().filebin_url)?;
    let item = state.library.get(id)?;
    let source = PathBuf::from(&item.path);
    let mut temp = None;
    let (file, ext) = if item.kind == "image" {
        // Few programs open HDR screenshots, so people get a normal picture.
        if matches!(item.ext.as_str(), "jxr" | "wdp" | "exr") { (PathBuf::from(viewable(&state, &item)?), "jpg".to_string()) } else { (source, item.ext.clone()) }
    } else {
        let plan = export::plan(&item, &options)?;
        let key = format!("{options:?}");
        let ready = state.last_made.lock().unwrap().as_ref().filter(|(i, k, p)| *i == id && *k == key && p.exists()).map(|m| m.2.clone());
        if plan.summary.untouched {
            (source, item.ext.clone())
        } else if let Some(p) = ready {
            (p, "mp4".into())
        } else {
            let out = export::temp_file(&state.work, "mp4")?;
            with_job(&state, |job| export::make_clip(&state.library.tools, &item, &options, job, &out, &reporter(&app, "convert")))?;
            // Kept until it is uploaded, so trying another place doesn't convert it again.
            *state.last_made.lock().unwrap() = Some((id, key, out.clone()));
            temp = Some(out.clone());
            (out, "mp4".into())
        }
    };
    let name = format!("{}.{ext}", item.name);
    let size = std::fs::metadata(&file).map_err(|e| e.to_string())?.len();
    let sent = with_job(&state, |job| share::upload(service, &host, seconds, &file, &name, job, &reporter(&app, "upload")))?;
    // One left from an earlier try is in the work folder too.
    if temp.is_some() || file.starts_with(&state.work) {
        let _ = std::fs::remove_file(&file);
    }
    state.library.add_link(&sent, &name, size as i64)?;
    Ok(Done { name, path: None, size, url: Some(sent.url), original_kept: false })
}

#[tauri::command]
fn cancel_job(state: State<App>) {
    if let Some(job) = state.job.lock().unwrap().as_ref() {
        job.cancel();
    }
}

/// Saves the frame at `at` as a PNG, or an HDR screenshot as a normal JPEG.
#[tauri::command(async)]
fn save_picture(state: State<App>, id: i64, at: f64, name: String, clipboard: bool, marks: Vec<Mark>) -> Res<Done> {
    let item = state.library.get(id)?;
    let name = name.trim().trim_end_matches('.');
    if !library::valid_name(name) {
        return Err("bad-name".into());
    }
    let folder = if clipboard { state.passing_folder()? } else { game_folder(&state, &item) };
    let ext = if item.kind == "image" { "jpg" } else { "png" };
    let temp = export::temp_file(&folder, ext)?;
    if item.kind == "image" {
        media::image_to_jpeg(&state.library.tools, Path::new(&item.path), 16_384, &temp)?;
    } else {
        export::save_frame(&state.library.tools, &item, at, &marks, &temp)?;
    }
    let path = export::finish(&temp, &folder, name, ext)?;
    if clipboard {
        win::copy_file(&path)?;
    }
    done(path, None, false)
}

#[tauri::command(async)]
fn copy_text(text: String) -> Res<()> {
    win::copy_text(&text)
}

#[tauri::command(async)]
fn copy_file(state: State<App>, path: PathBuf) -> Res<()> {
    if state.known(&path) { win::copy_file(&path) } else { Err("unknown file".into()) }
}

impl App {
    /// Where updates come from, and whether that is the official place.
    fn update_source(&self) -> Res<(String, bool)> {
        let chosen = self.settings.lock().unwrap().update_repo.clone();
        let repo = updates::repo(if chosen.trim().is_empty() { updates::HOME } else { &chosen }).ok_or("update-source")?;
        let official = repo == updates::HOME;
        Ok((repo, official))
    }
}

/// The version number of a newer release, if there is one.
#[tauri::command(async)]
fn check_updates(state: State<App>) -> Res<Option<String>> {
    let (repo, official) = state.update_source()?;
    let key = if official { None } else { updates::secret() };
    let newest = updates::newest(&repo, key.as_deref())?;
    Ok(newest.is_newer().then_some(newest.version))
}

/// Hands over to ZipClip Setup, which downloads and installs the new version, and closes the app.
#[tauri::command(async)]
fn install_update(app: AppHandle, state: State<App>) -> Res<()> {
    if state.job.lock().unwrap().is_some() {
        return Err("update-busy".into());
    }
    let (repo, _) = state.update_source()?;
    let bundled = app.path().resource_dir().map_err(|e| e.to_string())?.join("setup").join("ZipClip-Setup.exe");
    // It runs from a copy, because the installed one is about to be replaced.
    let folder = std::env::temp_dir().join("zipclip-update");
    let setup = folder.join("ZipClip-Setup.exe");
    std::fs::create_dir_all(&folder).and_then(|_| std::fs::copy(bundled, &setup)).map_err(|_| "update-start")?;
    let me = std::env::current_exe().map_err(|_| "update-start")?;
    let lang = state.settings.lock().unwrap().lang.clone();
    std::process::Command::new(setup)
        .arg("--update")
        .args(["--lang", &lang, "--repo", &repo])
        .arg("--app")
        .arg(me)
        .spawn()
        .map_err(|_| "update-start")?;
    app.exit(0);
    Ok(())
}

#[tauri::command(async)]
fn set_update_key(key: String) -> Res<()> {
    win::set_secret(key.trim())
}

#[tauri::command(async)]
fn list_links(state: State<App>) -> Res<Vec<Link>> {
    state.library.links()
}

#[tauri::command(async)]
fn delete_link(state: State<App>, id: i64) -> Res<()> {
    state.library.delete_link(id)
}

/// Opens a shared link in the person's browser.
#[tauri::command(async)]
fn open_link(state: State<App>, id: i64) -> Res<()> {
    let url = state.library.link(id)?.2;
    // The address came from a server, so only ever hand a web page to Windows.
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("download-gone".into());
    }
    win::open(&url)
}

/// Saves a shared file to the Downloads folder.
#[tauri::command(async)]
fn download_link(app: AppHandle, state: State<App>, id: i64) -> Res<String> {
    let (service, name, url) = state.library.link(id)?;
    let service = share::Service::parse(&service).ok_or("download-failed")?;
    // The name was a file's name, but make sure it can't point anywhere else.
    let name = Path::new(&name).file_name().ok_or("download-failed")?.to_string_lossy().to_string();
    let mut folder = app.path().download_dir().map_err(|e| e.to_string())?;
    if cfg!(debug_assertions) && std::env::var_os("ZIPCLIP_DATA").is_some() {
        folder = state.work.join("downloads");
    }
    let path = share::download(service, &url, &name, &folder)?;
    state.downloaded.lock().unwrap().push(path.clone());
    Ok(path.to_string_lossy().into())
}

/// Opens Explorer with a file ZipClip made selected.
#[tauri::command(async)]
fn show_made(state: State<App>, path: PathBuf) -> Res<()> {
    if state.known(&path) { win::show_in_folder(&path) } else { Err("unknown file".into()) }
}

pub fn run() {
    let mut builder = tauri::Builder::default();
    // A test copy with its own profile may run next to the real app.
    if !(cfg!(debug_assertions) && std::env::var_os("ZIPCLIP_DATA").is_some()) {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_drag::init())
        .setup(|app| {
            let mut data = app.path().app_local_data_dir()?;
            // Test builds can use a throwaway profile, so they never touch the real library.
            if cfg!(debug_assertions) {
                data = std::env::var_os("ZIPCLIP_DATA").map(PathBuf::from).unwrap_or(data);
            }
            let cache = data.join("thumbs");
            std::fs::create_dir_all(&cache)?;
            // Left over if the app was closed in the middle of an upload.
            let work = data.join("work");
            let _ = std::fs::remove_dir_all(&work);
            std::fs::create_dir_all(&work)?;
            app.asset_protocol_scope().allow_directory(&work, false)?;
            let mut made = app.path().video_dir().unwrap_or_else(|_| data.clone()).join("ZipClip");
            if cfg!(debug_assertions) && std::env::var_os("ZIPCLIP_DATA").is_some() {
                made = data.join("made");
            }
            app.asset_protocol_scope().allow_directory(&made, true)?;
            let settings_path = data.join("settings.json");
            let settings: Settings =
                match std::fs::read(&settings_path) {
                    // Kept aside, so a damaged file doesn't get lost with the next save.
                    Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
                        let _ = std::fs::copy(&settings_path, settings_path.with_extension("damaged.json"));
                        Settings::default()
                    }),
                    Err(_) => Settings::default(),
                };
            app.asset_protocol_scope().allow_directory(&cache, false)?;
            for f in [&settings.folder, &settings.clips_folder].into_iter().flatten().chain(&settings.more_folders) {
                allow_folder(app.handle(), f)?;
            }
            let tools = Tools::new(app.path().resource_dir()?.join("ffmpeg"));
            let library = Library::open(&data.join("library.db"), cache, tools)?;
            app.manage(App {
                settings_path,
                settings: Mutex::new(settings),
                library,
                preview: Mutex::new(None),
                default_made: made,
                work,
                mic: Mutex::new(None),
                listening: Mutex::new(None),
                graphs: Mutex::default(),
                deleted: Mutex::new(Vec::new()),
                job: Mutex::new(None),
                last_made: Mutex::new(None),
                downloaded: Mutex::new(Vec::new()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            startup, windows_accent, save_settings, list_items, rescan, set_favorite, set_review, rename_item,
            recycle_items, show_in_folder, open_recycle_bin, viewable_image, preview_start, preview_read, preview_stop,
            strip_frame, plan_export, export_clip, clip_to_clipboard, share_item, cancel_job, save_picture, list_links, delete_link, open_link, download_link, show_made, copy_text, copy_file, undo_recycle,
            disk_space, loudness, set_trim, export_other, plan_shrink, shrink_item, voice, set_marks, list_tags, save_tag, delete_tag, set_tag, check_updates, set_update_key, install_update, installed_codecs, open_codec_page
        ])
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                let state = app.state::<App>();
                state.release_files();
                let job = state.job.lock().unwrap().clone();
                if let Some(job) = job {
                    job.cancel();
                }
            }
        });
}
