mod jxr;
mod library;
mod media;
mod win;

use library::{Flag, Item, Library};
use media::{Preview, Tools};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, RunEvent, State, WebviewWindow};

type Res<T> = Result<T, String>;

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Settings {
    /// Empty until the first-run screen is finished.
    folder: Option<String>,
    lang: String,
    theme: String,
    /// None follows Windows.
    accent: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { folder: None, lang: "en".into(), theme: "system".into(), accent: None }
    }
}

struct App {
    settings_path: PathBuf,
    settings: Mutex<Settings>,
    library: Library,
    preview: Mutex<Option<(u32, Arc<Preview>)>>,
}

impl App {
    fn folder(&self) -> Res<String> {
        self.settings.lock().unwrap().folder.clone().ok_or_else(|| "no-folder".into())
    }

    fn stop_preview(&self) {
        if let Some((_, p)) = self.preview.lock().unwrap().take() {
            p.stop();
        }
    }
}

#[derive(Serialize)]
struct Startup {
    settings: Settings,
    suggested_folder: Option<String>,
    accent: Option<String>,
    region: String,
}

#[tauri::command(async)]
fn startup(app: AppHandle, state: State<App>) -> Startup {
    Startup {
        settings: state.settings.lock().unwrap().clone(),
        suggested_folder: win::shadowplay_folder(app.path().video_dir().ok()).map(|p| p.to_string_lossy().into()),
        accent: win::accent(),
        region: win::region(),
    }
}

#[tauri::command]
fn windows_accent() -> Option<String> {
    win::accent()
}

#[tauri::command(async)]
fn save_settings(app: AppHandle, state: State<App>, settings: Settings) -> Res<()> {
    if let Some(f) = &settings.folder {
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
    state.library.list(&state.folder()?)
}

#[tauri::command(async)]
fn rescan(app: AppHandle, state: State<App>) -> Res<bool> {
    state.library.rescan(&app, &state.folder()?)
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
    state.stop_preview();
    state.library.rename(id, &name)
}

#[tauri::command(async)]
fn recycle_items(window: WebviewWindow, state: State<App>, ids: Vec<i64>) -> Res<Vec<i64>> {
    state.stop_preview();
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    state.library.recycle(owner, &ids)
}

#[tauri::command(async)]
fn show_in_folder(state: State<App>, id: i64) -> Res<()> {
    win::show_in_folder(Path::new(&state.library.get(id)?.path))
}

#[tauri::command(async)]
fn open_recycle_bin() -> Res<()> {
    std::process::Command::new("explorer.exe").arg("shell:RecycleBinFolder").spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Path of a picture the page can show. HDR formats are converted once and cached.
#[tauri::command(async)]
fn viewable_image(state: State<App>, id: i64) -> Res<String> {
    let item = state.library.get(id)?;
    if !matches!(item.ext.as_str(), "jxr" | "wdp" | "exr") {
        return Ok(item.path);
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
    let p = Preview::start(&state.library.tools, Path::new(&item.path), at.max(0.0), item.hdr, item.audio_tracks)?;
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

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let mut data = app.path().app_local_data_dir()?;
            // Test builds can use a throwaway profile, so they never touch the real library.
            if cfg!(debug_assertions) {
                data = std::env::var_os("ZIPCLIP_DATA").map(PathBuf::from).unwrap_or(data);
            }
            let cache = data.join("thumbs");
            std::fs::create_dir_all(&cache)?;
            let settings_path = data.join("settings.json");
            let settings: Settings =
                std::fs::read(&settings_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            app.asset_protocol_scope().allow_directory(&cache, false)?;
            if let Some(f) = &settings.folder {
                allow_folder(app.handle(), f)?;
            }
            let tools = Tools::new(app.path().resource_dir()?.join("ffmpeg"));
            let library = Library::open(&data.join("library.db"), cache, tools)?;
            app.manage(App { settings_path, settings: Mutex::new(settings), library, preview: Mutex::new(None) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            startup, windows_accent, save_settings, list_items, rescan, set_favorite, set_review, rename_item,
            recycle_items, show_in_folder, open_recycle_bin, viewable_image, preview_start, preview_read, preview_stop
        ])
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<App>().stop_preview();
            }
        });
}
