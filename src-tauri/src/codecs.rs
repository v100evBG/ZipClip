//! Which video formats Windows can play, and where to get the missing ones.

use crate::win;
use serde::Serialize;
use windows::core::{s, w, IUnknown, Interface, GUID, HRESULT};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

#[derive(Serialize)]
pub struct Codecs {
    h264: bool,
    hevc: bool,
    av1: bool,
    /// The current H.265 package needs Windows 11 25H2. Older Windows needs the last 2.4 version.
    newest_hevc: bool,
}

pub fn installed() -> Codecs {
    // Test builds can pretend that some are missing, such as "hevc,av1".
    let pretend = if cfg!(debug_assertions) { std::env::var("ZIPCLIP_MISSING").unwrap_or_default() } else { String::new() };
    let has = |name: &str, code: &[u8; 4]| !pretend.contains(name) && can_decode(code);
    Codecs { h264: has("h264", b"H264"), hevc: has("hevc", b"HEVC"), av1: has("av1", b"AV01"), newest_hevc: win::build() >= 26200 }
}

/// Where to get a format. There is no H.264 download: only Windows N lacks it, as an optional feature.
pub fn page(name: &str) -> Option<&'static str> {
    Some(match name {
        "h264" => "ms-settings:optionalfeatures",
        // Microsoft's free "from Device Manufacturer" package. The Store only gives it to some PCs.
        "hevc" => "https://www.free-codecs.com/download/hevc-video-extensions-from-device-manufacturer.htm",
        "av1" => "ms-windows-store://pdp/?ProductId=9MVZQVXJBQ9V",
        _ => return None,
    })
}

#[repr(C)]
struct Kind {
    major: GUID,
    sub: GUID,
}

type Find = unsafe extern "system" fn(GUID, u32, *const Kind, *const Kind, *mut *mut *mut core::ffi::c_void, *mut u32) -> HRESULT;

/// Asks Windows for a decoder. The library is loaded by hand because Windows N may not have it.
fn can_decode(code: &[u8; 4]) -> bool {
    const DECODERS: GUID = GUID::from_u128(0xd6c02d4b_6833_45b4_971a_05a4b04bab91);
    const EVERY_KIND: u32 = 0x3f;
    let format = |code: &[u8; 4]| GUID::from_values(u32::from_le_bytes(*code), 0, 0x10, [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
    let wanted = Kind { major: format(b"vids"), sub: format(code) };
    unsafe {
        let Ok(library) = LoadLibraryExW(w!("mfplat.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return false };
        let Some(find) = GetProcAddress(library, s!("MFTEnumEx")) else { return false };
        let find: Find = std::mem::transmute(find);
        let (mut list, mut count) = (std::ptr::null_mut(), 0);
        if find(DECODERS, EVERY_KIND, &wanted, std::ptr::null(), &mut list, &mut count).is_err() || list.is_null() {
            return false;
        }
        for i in 0..count as usize {
            drop(IUnknown::from_raw(*list.add(i)));
        }
        CoTaskMemFree(Some(list as _));
        count > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_nobody_has_is_missing() {
        assert!(!can_decode(b"ZZZZ"));
    }

    #[test]
    #[ignore = "depends on the PC"]
    fn what_this_pc_has() {
        println!("{}", serde_json::to_string(&installed()).unwrap());
    }
}
