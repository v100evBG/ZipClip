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

/// Puts deleted files back where they were. Returns how many came back.
/// Each file in the bin ($R...) has a note beside it ($I...) with its old path and when it was deleted.
pub fn restore(paths: &[PathBuf]) -> usize {
    paths.iter().filter(|p| restore_one(p).is_some()).count()
}

fn restore_one(original: &Path) -> Option<()> {
    let drive = original.components().next()?.as_os_str().to_string_lossy().to_string();
    let wanted = original.to_string_lossy().to_lowercase();
    let mut newest: Option<(u64, PathBuf)> = None;
    // Other people's bins on the same drive can't be opened and are skipped.
    for bin in std::fs::read_dir(format!("{drive}\\$Recycle.Bin")).ok()?.flatten() {
        for note in std::fs::read_dir(bin.path()).into_iter().flatten().flatten() {
            if !note.file_name().to_string_lossy().starts_with("$I") {
                continue;
            }
            let Some((path, when)) = std::fs::read(note.path()).ok().and_then(|b| read_bin_note(&b)) else { continue };
            if path.to_lowercase() == wanted && newest.as_ref().is_none_or(|(w, _)| when > *w) {
                newest = Some((when, note.path()));
            }
        }
    }
    let note = newest?.1;
    let file = note.with_file_name(note.file_name()?.to_string_lossy().replacen("$I", "$R", 1));
    let _ = std::fs::create_dir_all(original.parent()?);
    rename_no_replace(&file, original).ok()?;
    let _ = std::fs::remove_file(note);
    Some(())
}

/// The old path and deletion time from a Recycle Bin note, in the format used since Windows 10.
fn read_bin_note(b: &[u8]) -> Option<(String, u64)> {
    let number = |at: usize| Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?));
    if number(0)? != 2 {
        return None;
    }
    let text: Vec<u16> = b.get(28..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    Some((String::from_utf16_lossy(&text), number(16)?))
}

/// Free and total bytes on the drive that holds `folder`.
pub fn disk_space(folder: &Path) -> Option<(u64, u64)> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let (mut free, mut total) = (0, 0);
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder.as_os_str()), Some(&mut free), Some(&mut total), None) }.ok()?;
    Some((free, total))
}

/// Keeps the update key in Windows Credential Manager, never in a file. Empty removes it.
pub fn set_secret(value: &str) -> Result<(), String> {
    use windows::core::PWSTR;
    use windows::Win32::Security::Credentials::*;
    let mut name: Vec<u16> = crate::updates::SECRET.encode_utf16().chain([0]).collect();
    unsafe {
        if value.is_empty() {
            let _ = CredDeleteW(PCWSTR(name.as_ptr()), CRED_TYPE_GENERIC, None);
            return Ok(());
        }
        let mut blob = value.as_bytes().to_vec();
        let cred = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            CredentialBlobSize: blob.len() as u32,
            CredentialBlob: blob.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        CredWriteW(&cred, 0).map_err(|e| e.message())
    }
}

/// Windows' build number, such as 26200 for Windows 11 25H2.
pub fn build() -> u32 {
    let key = RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", KEY_READ);
    key.and_then(|k| k.get_value::<String, _>("CurrentBuildNumber")).ok().and_then(|b| b.parse().ok()).unwrap_or(0)
}

/// Opens an address such as a Store page. Handing it to explorer.exe fails when it contains "=".
pub fn open(address: &str) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let done = unsafe { ShellExecuteW(None, windows::core::w!("open"), &HSTRING::from(address), None, None, SW_SHOWNORMAL) };
    if done.0 as isize > 32 { Ok(()) } else { Err(windows::core::Error::from_win32().message()) }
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
    const CF_UNICODETEXT: u32 = 13;
    copy(CF_UNICODETEXT, &text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>())
}

/// Copies the file itself, like Ctrl+C in Explorer, so it can be pasted into a chat.
pub fn copy_file(path: &Path) -> Result<(), String> {
    const CF_HDROP: u32 = 15;
    // A DROPFILES header (where the list starts, a point, a flag, "wide characters"), then the paths, then an empty one.
    let mut data: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
    data.extend(path.to_string_lossy().encode_utf16().chain([0, 0]).flat_map(u16::to_le_bytes));
    copy(CF_HDROP, &data)
}

fn copy(format: u32, data: &[u8]) -> Result<(), String> {
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::*;
    use windows::Win32::System::Memory::*;
    // Safety: the block is sized for `data`, and Windows owns it once SetClipboardData succeeds.
    unsafe {
        // Another program may hold the clipboard for a moment.
        let open = (0..10).any(|_| OpenClipboard(None).is_ok() || { std::thread::sleep(std::time::Duration::from_millis(30)); false });
        if !open {
            return Err("clipboard busy".into());
        }
        let result = (|| {
            EmptyClipboard()?;
            let block = GlobalAlloc(GMEM_MOVEABLE, data.len())?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), GlobalLock(block) as *mut u8, data.len());
            let _ = GlobalUnlock(block);
            SetClipboardData(format, Some(HANDLE(block.0))).inspect_err(|_| {
                let _ = GlobalFree(Some(block));
            })
        })();
        let _ = CloseClipboard();
        result.map(|_| ()).map_err(|e| e.message())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deleted_file_can_be_put_back() {
        let file = std::env::temp_dir().join("zipclip undo тест.txt");
        std::fs::write(&file, "first").unwrap();
        recycle(0, vec![file.clone()]).unwrap();
        std::fs::write(&file, "second").unwrap();
        recycle(0, vec![file.clone()]).unwrap();
        assert!(!file.exists());
        assert_eq!(restore(&[file.clone()]), 1);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "second", "the latest one comes back");
        std::fs::remove_file(&file).unwrap();
        // Leave the bin as it was.
        assert_eq!(restore(&[file.clone()]), 1);
        std::fs::remove_file(&file).unwrap();
    }
}
