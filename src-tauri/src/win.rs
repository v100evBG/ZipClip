//! Small Windows helpers: ShadowPlay folder, accent colour, date formats, Recycle Bin, safe rename.

use std::path::{Path, PathBuf};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, SYSTEMTIME};
use windows::Win32::Globalization::*;
use windows::Win32::Storage::FileSystem::MoveFileW;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ};
use winreg::RegKey;

fn user_key(path: &str) -> Option<RegKey> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(path, KEY_READ).ok()
}

/// The folder ShadowPlay is set to use, or Videos\NVIDIA when it can't be read.
pub fn shadowplay_folder(videos: Option<PathBuf>) -> Option<PathBuf> {
    let from_nvidia = user_key(r"Software\NVIDIA Corporation\Global\ShadowPlay\NVSPCAPS")
        .and_then(|k| k.get_raw_value("DefaultPathW").ok())
        .map(|v| {
            let wide: Vec<u16> = v.bytes.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
            PathBuf::from(String::from_utf16_lossy(&wide).trim_end_matches('\0'))
        })
        .filter(|p| p.is_dir());
    from_nvidia
        .or_else(|| videos.as_ref().map(|v| v.join("NVIDIA")).filter(|p| p.is_dir()))
        .or(videos)
}

/// Windows accent colour as #rrggbb.
pub fn accent() -> Option<String> {
    let abgr: u32 = user_key(r"Software\Microsoft\Windows\DWM")?.get_value("AccentColor").ok()?;
    let [r, g, b, _] = abgr.to_le_bytes();
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

/// Region name such as "bg-BG", used for decimal separators.
pub fn region() -> String {
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(&mut buf) };
    String::from_utf16_lossy(&buf[..(n.max(1) - 1) as usize])
}

/// Date and time written the way this PC's Windows settings say.
pub fn date_time_labels(unix: i64) -> (String, String) {
    use chrono::{Datelike, Local, TimeZone, Timelike};
    let Some(t) = Local.timestamp_opt(unix, 0).single() else { return Default::default() };
    let st = SYSTEMTIME {
        wYear: t.year() as u16,
        wMonth: t.month() as u16,
        wDayOfWeek: t.weekday().num_days_from_sunday() as u16,
        wDay: t.day() as u16,
        wHour: t.hour() as u16,
        wMinute: t.minute() as u16,
        wSecond: t.second() as u16,
        wMilliseconds: 0,
    };
    let (mut d, mut h) = ([0u16; 80], [0u16; 80]);
    let text = |b: &[u16], n: i32| String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]);
    unsafe {
        let dn = GetDateFormatEx(PCWSTR::null(), DATE_SHORTDATE, Some(&st), PCWSTR::null(), Some(&mut d), PCWSTR::null());
        let hn = GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(&st), PCWSTR::null(), Some(&mut h));
        (text(&d, dn), text(&h, hn))
    }
}

/// Moves files to the Recycle Bin. Windows itself asks first if a file is too big for the bin.
pub fn recycle(owner: isize, paths: Vec<PathBuf>) -> Result<(), String> {
    // The shell needs its own single-threaded COM apartment.
    std::thread::spawn(move || unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
        let result = (|| {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            op.SetOwnerWindow(HWND(owner as _))?;
            op.SetOperationFlags(
                FILEOPERATION_FLAGS(FOFX_ADDUNDORECORD.0 | FOFX_RECYCLEONDELETE.0)
                    | FOF_ALLOWUNDO
                    | FOF_NOCONFIRMATION
                    | FOF_WANTNUKEWARNING
                    | FOF_NOERRORUI,
            )?;
            for p in &paths {
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p.as_os_str()), None)?;
                op.DeleteItem(&item, None)?;
            }
            op.PerformOperations()
        })();
        CoUninitialize();
        result
    })
    .join()
    .map_err(|_| "recycle failed".to_string())?
    .map_err(|e: windows::core::Error| e.message())
}

/// Renames without ever replacing another file (unlike std::fs::rename).
pub fn rename_no_replace(from: &Path, to: &Path) -> Result<(), String> {
    unsafe { MoveFileW(&HSTRING::from(from.as_os_str()), &HSTRING::from(to.as_os_str())) }.map_err(|e| e.message())
}

pub fn show_in_folder(path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn copy_text(text: &str) -> Result<(), String> {
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // Safety: the block is sized for `wide`, and Windows owns it once SetClipboardData succeeds.
    unsafe {
        // Another program may hold the clipboard for a moment.
        let open = (0..10).any(|_| OpenClipboard(None).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(30)); false });
        if !open {
            return Err("clipboard busy".into());
        }
        let result = (|| {
            EmptyClipboard()?;
            let block = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
            std::ptr::copy_nonoverlapping(wide.as_ptr(), GlobalLock(block) as *mut u16, wide.len());
            let _ = GlobalUnlock(block);
            SetClipboardData(CF_UNICODETEXT, Some(HANDLE(block.0))).inspect_err(|_| {
                let _ = GlobalFree(Some(block));
            })
        })();
        let _ = CloseClipboard();
        result.map(|_| ()).map_err(|e| e.message())
    }
}
