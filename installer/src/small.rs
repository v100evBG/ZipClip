//! Small updates: every release has a signed list of the app's files, and only the ones that changed are downloaded.
//! Whenever anything doesn't fit, the full package is used instead.

use crate::release::Release;
use crate::{fetch, get, Progress, Step};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::ProcessStatus::K32EnumProcesses;
use windows::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};

const APP: &str = "zipclip.exe";

/// Another uninstall entry for test builds, so that they never touch an installed ZipClip.
pub fn test_entry() -> Option<String> {
    #[cfg(debug_assertions)]
    return std::env::var("ZIPCLIP_ENTRY").ok();
    #[cfg(not(debug_assertions))]
    None
}

/// ZipClip's entry in the Windows list of installed apps.
fn entry() -> HSTRING {
    let name = test_entry().unwrap_or_else(|| "ZipClip".into());
    HSTRING::from(format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{name}"))
}

fn noted(name: PCWSTR) -> Option<String> {
    let mut text = [0u16; 1024];
    let mut bytes = size_of_val(&text) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &entry(), name, RRF_RT_REG_SZ, None, Some(text.as_mut_ptr() as _), Some(&mut bytes)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&text[..(bytes as usize / 2).saturating_sub(1)]))
}

/// The folder ZipClip is installed in, and the installed version.
pub fn installed() -> Option<(PathBuf, String)> {
    let folder = PathBuf::from(noted(w!("InstallLocation"))?.trim_matches('"'));
    let whole = folder.join(APP).is_file() && folder.join("uninstall.exe").is_file();
    whole.then(|| (folder, noted(w!("DisplayVersion")).unwrap_or_default()))
}

/// Waits a little for this copy of ZipClip to close by itself, then closes it.
fn close(app: &Path) {
    for wait in (0..25).rev() {
        let open = running(app);
        if open.is_empty() {
            return;
        }
        if wait == 0 {
            for id in open {
                unsafe {
                    if let Ok(process) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, id) {
                        let _ = TerminateProcess(process, 0);
                        WaitForSingleObject(process, 5000);
                        let _ = CloseHandle(process);
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Every process started from exactly this file.
fn running(app: &Path) -> Vec<u32> {
    let mut ids = vec![0u32; 8192];
    let mut bytes = 0;
    if unsafe { K32EnumProcesses(ids.as_mut_ptr(), size_of_val(&ids[..]) as u32, &mut bytes) }.ok().is_err() {
        return Vec::new();
    }
    ids.truncate(bytes as usize / 4);
    ids.retain(|&id| {
        let mut name = [0u16; 1024];
        let mut length = name.len() as u32;
        let known = unsafe {
            let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { return false };
            let known = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut length).is_ok();
            let _ = CloseHandle(process);
            known
        };
        known && String::from_utf16_lossy(&name[..length as usize]).eq_ignore_ascii_case(&app.to_string_lossy())
    });
    ids
}

/// Shows the new version in the Windows list of installed apps.
fn note_version(version: &str) {
    let text = HSTRING::from(version);
    let bytes = (text.len() as u32 + 1) * 2;
    let _ = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &entry(), w!("DisplayVersion"), REG_SZ.0, Some(PCWSTR(text.as_ptr()).0 as _), bytes) };
}

fn hash(mut from: impl Read) -> Option<String> {
    let mut sum = Sha256::new();
    let mut part = vec![0; 1 << 20];
    loop {
        match from.read(&mut part).ok()? {
            0 => return Some(sum.finalize().iter().map(|b| format!("{b:02x}")).collect()),
            n => sum.update(&part[..n]),
        }
    }
}

struct Listed {
    path: String,
    sha256: String,
    size: u64,
    /// The compressed file in the release. Files that rarely change only come with the full package.
    asset: Option<String>,
}

fn read_list(json: &[u8]) -> Option<Vec<Listed>> {
    let json: Value = serde_json::from_slice(json).ok()?;
    let files: Option<Vec<Listed>> = json["files"]
        .as_array()?
        .iter()
        .map(|f| {
            Some(Listed {
                path: f["path"].as_str()?.into(),
                sha256: f["sha256"].as_str()?.into(),
                size: f["size"].as_u64()?,
                asset: f["asset"].as_str().map(Into::into),
            })
        })
        .collect();
    files.filter(|f| f.iter().any(|f| f.path == APP))
}

fn changed(list: Vec<Listed>, folder: &Path) -> Vec<Listed> {
    let same = |f: &Listed| {
        let Ok(file) = std::fs::File::open(folder.join(&f.path)) else { return false };
        file.metadata().is_ok_and(|m| m.len() == f.size) && hash(file).as_deref() == Some(&f.sha256)
    };
    list.into_iter().filter(|f| !same(f)).collect()
}

fn unpack(packed: &[u8], file: &Listed) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    flate2::read::GzDecoder::new(packed).take(file.size + 1).read_to_end(&mut data).ok()?;
    (hash(&data[..])? == file.sha256).then_some(data)
}

/// Puts the new files in place, the app itself last, so that a failure on the way leaves a working app.
fn put(folder: &Path, mut files: Vec<(String, Vec<u8>)>) -> std::io::Result<()> {
    files.sort_by_key(|(path, _)| path == APP);
    let waiting = |path: &str| folder.join(format!("{path}.new"));
    let run = || {
        for (path, data) in &files {
            std::fs::create_dir_all(waiting(path).parent().unwrap_or(folder))?;
            std::fs::write(waiting(path), data)?;
        }
        for (path, _) in &files {
            // A virus scanner may be looking at it.
            let mut tries = 0;
            while let Err(e) = std::fs::rename(waiting(path), folder.join(path)) {
                tries += 1;
                if tries > 50 {
                    return Err(e);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        Ok(())
    };
    let result = run();
    for (path, _) in &files {
        let _ = std::fs::remove_file(waiting(path));
    }
    result
}

/// How much room FFmpeg and ZipClip itself take once installed, in bytes, from the release's signed list.
pub fn sizes(newest: &Release, key: Option<&str>) -> Option<(u64, u64)> {
    let list = read_list(&fetch(newest, &format!("ZipClip_{}_files.json", newest.version), key, |_, _| {}).ok()?)?;
    Some(split(&list))
}

fn split(list: &[Listed]) -> (u64, u64) {
    let (ffmpeg, app): (Vec<&Listed>, Vec<&Listed>) = list.iter().partition(|f| f.path.starts_with("ffmpeg/"));
    let total = |files: Vec<&Listed>| files.iter().map(|f| f.size).sum();
    (total(ffmpeg), total(app))
}

/// None means nothing was changed that matters, and the full package has to do it.
pub fn update(newest: &Release, key: Option<&str>, progress: &Progress) -> Option<()> {
    let (folder, _) = installed()?;
    let list = read_list(&fetch(newest, &format!("ZipClip_{}_files.json", newest.version), key, |_, _| {}).ok()?)?;
    let list = changed(list, &folder);
    // Checked before downloading anything, so nothing is downloaded for nothing.
    if list.iter().any(|f| f.asset.is_none()) {
        return None;
    }
    // This program is one of the files, and usually the newest one already.
    let me = std::fs::read(std::env::current_exe().ok()?).ok()?;
    let mine = hash(&me[..])?;
    let mut files = Vec::new();
    for file in list {
        let data = if file.sha256 == mine {
            me.clone()
        } else {
            let packed = get(newest, file.asset.as_ref()?, key, |done, total| *progress.lock().unwrap() = Step::Downloading { done, total }).ok()?;
            unpack(&packed, &file)?
        };
        files.push((file.path, data));
    }
    *progress.lock().unwrap() = Step::Installing;
    close(&folder.join(APP));
    put(&folder, files).ok()?;
    note_version(&newest.version);
    if test_entry().is_none() {
        let _ = Command::new(folder.join(APP)).spawn();
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn listed(path: &str, data: &[u8]) -> Listed {
        Listed { path: path.into(), sha256: hash(data).unwrap(), size: data.len() as u64, asset: None }
    }

    #[test]
    fn only_changed_files_are_replaced() {
        let folder = std::env::temp_dir().join(format!("zipclip-small-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("ffmpeg")).unwrap();
        std::fs::write(folder.join(APP), "old").unwrap();
        std::fs::write(folder.join("ffmpeg/a.dll"), "same").unwrap();
        let list = || vec![listed(APP, b"new"), listed("ffmpeg/a.dll", b"same"), listed("setup/s.exe", b"added")];
        let names: Vec<_> = changed(list(), &folder).into_iter().map(|f| f.path).collect();
        assert_eq!(names, [APP, "setup/s.exe"]);
        put(&folder, vec![(APP.into(), b"new".to_vec()), ("setup/s.exe".into(), b"added".to_vec())]).unwrap();
        assert!(changed(list(), &folder).is_empty());
        assert!(!folder.join("zipclip.exe.new").exists());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_damaged_download_is_refused() {
        let pack = |data: &[u8]| {
            let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            gz.write_all(data).unwrap();
            gz.finish().unwrap()
        };
        let file = listed(APP, b"right");
        assert_eq!(unpack(&pack(b"right"), &file).unwrap(), b"right");
        assert!(unpack(&pack(b"wrong"), &file).is_none());
        assert!(unpack(&pack(&[0; 100_000]), &file).is_none());
        assert!(unpack(b"not packed", &file).is_none());
    }

    #[test]
    fn ffmpeg_is_counted_apart() {
        assert_eq!(split(&[listed(APP, b"12345"), listed("ffmpeg/ffmpeg.exe", b"123"), listed("setup/s.exe", b"1")]), (3, 6));
    }

    #[test]
    fn a_list_needs_the_app() {
        assert!(read_list(br#"{"files":[{"path":"zipclip.exe","sha256":"a","size":1,"asset":"x"}]}"#).is_some());
        assert!(read_list(br#"{"files":[]}"#).is_none());
        assert!(read_list(b"[]").is_none());
    }
}
