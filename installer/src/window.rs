//! The one small window: a standard Windows dialog with a progress bar.

use crate::{Options, Progress, Step, SIZES};
use windows::core::{HRESULT, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, S_FALSE, S_OK, WPARAM};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::{LoadIconW, SendMessageW, HICON, IDCANCEL, IDRETRY};

pub fn windows_is_bulgarian() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x02 }
}

struct Open<'a> {
    options: &'a Options,
    progress: &'a Progress,
    result: Option<Result<(), String>>,
    shown: String,
    marquee: bool,
}

fn pick(options: &Options, en: &'static str, bg: &'static str) -> &'static str {
    if options.bulgarian { bg } else { en }
}

/// A line under the progress text saying how much room the parts take.
fn room(options: &Options) -> String {
    let Some(&(ffmpeg, app)) = SIZES.get() else { return String::new() };
    let mb = |n: u64| (n as f64 / 1e6).round() as u64;
    if options.bulgarian {
        format!("\n\nМясто на компютъра:\nFFmpeg (за видеата): {} MB\nZipClip: {} MB", mb(ffmpeg), mb(app))
    } else {
        format!("\n\nSpace on your PC:\nFFmpeg (video tools): {} MB\nZipClip: {} MB", mb(ffmpeg), mb(app))
    }
}

fn icon() -> HICON {
    unsafe { GetModuleHandleW(None).ok().and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _)).ok()).unwrap_or_default() }
}

pub enum Choice {
    Update,
    Reinstall,
}

/// Asked when ZipClip is already on this PC. None means the user cancelled.
pub fn choose(options: &Options, version: &str) -> Option<Choice> {
    const UPDATE: i32 = 101;
    const REINSTALL: i32 = 102;
    let title = HSTRING::from(pick(options, "ZipClip is already installed", "ZipClip вече е инсталиран"));
    let content = HSTRING::from(if options.bulgarian {
        format!("Инсталирана е версия {version}. И двете възможности запазват настройките, любимите и видеата ти. Ако ZipClip е отворен, ще бъде затворен.")
    } else {
        format!("Version {version} is installed. Both choices keep your settings, favorites and videos. If ZipClip is open, it will be closed.")
    });
    let update = HSTRING::from(pick(options, "Update\nGets the newest version and downloads only what changed.", "Обнови\nВзима най-новата версия и изтегля само промененото."));
    let reinstall = HSTRING::from(pick(options, "Reinstall\nDownloads and installs everything again. Use it if ZipClip doesn't work properly.", "Инсталирай отново\nИзтегля и инсталира всичко отначало. Използвай го, ако ZipClip не работи както трябва."));
    let buttons = [
        TASKDIALOG_BUTTON { nButtonID: UPDATE, pszButtonText: PCWSTR(update.as_ptr()) },
        TASKDIALOG_BUTTON { nButtonID: REINSTALL, pszButtonText: PCWSTR(reinstall.as_ptr()) },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_USE_COMMAND_LINKS | TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_HICON_MAIN,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pszWindowTitle: PCWSTR(windows::core::w!("ZipClip").0),
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(content.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { hMainIcon: icon() },
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: UPDATE,
        ..Default::default()
    };
    let mut pressed = 0;
    unsafe { TaskDialogIndirect(&config, Some(&mut pressed), None, None) }.ok()?;
    match pressed {
        UPDATE => Some(Choice::Update),
        REINSTALL => Some(Choice::Reinstall),
        _ => None,
    }
}

/// None means the user cancelled.
pub fn show(options: &Options, progress: &Progress) -> Option<Result<(), String>> {
    let mut open = Open { options, progress, result: None, shown: String::new(), marquee: true };
    let title = HSTRING::from(if options.update { pick(options, "Updating ZipClip", "Обновяване на ZipClip") } else { pick(options, "Installing ZipClip", "Инсталиране на ZipClip") });
    let content = HSTRING::from(pick(options, "Looking for the newest version", "Търсим най-новата версия"));
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_SHOW_MARQUEE_PROGRESS_BAR | TDF_CALLBACK_TIMER | TDF_CAN_BE_MINIMIZED | TDF_USE_HICON_MAIN,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pszWindowTitle: PCWSTR(windows::core::w!("ZipClip").0),
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(content.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { hMainIcon: icon() },
        pfCallback: Some(on_event),
        lpCallbackData: &mut open as *mut Open as isize,
        ..Default::default()
    };
    if unsafe { TaskDialogIndirect(&config, None, None, None) }.is_err() {
        return Some(Err("install".into()));
    }
    open.result
}

unsafe extern "system" fn on_event(window: HWND, event: TASKDIALOG_NOTIFICATIONS, _: WPARAM, _: LPARAM, data: isize) -> HRESULT {
    let open = &mut *(data as *mut Open);
    let send = |message: TASKDIALOG_MESSAGES, w: usize, l: isize| SendMessageW(window, message.0 as u32, Some(WPARAM(w)), Some(LPARAM(l)));
    match event {
        // Already on its way out. Another tick must not take the result a second time, because an error would then look like success.
        TDN_TIMER if open.result.is_some() => {}
        TDN_CREATED => {
            send(TDM_SET_PROGRESS_BAR_MARQUEE, 1, 0);
        }
        TDN_TIMER => {
            let (text, share) = {
                let mut step = open.progress.lock().unwrap();
                match &mut *step {
                    Step::Looking => return S_OK,
                    Step::Downloading { done, total } => {
                        let mb = |n: u64| format!("{:.1}", n as f64 / 1e6).replace('.', if open.options.bulgarian { "," } else { "." });
                        let text = if open.options.bulgarian { format!("Изтеглени {} от {} MB", mb(*done), mb(*total)) } else { format!("Downloaded {} of {} MB", mb(*done), mb(*total)) };
                        (text + &room(open.options), Some(*done * 100 / (*total).max(1)))
                    }
                    Step::Installing => (pick(open.options, "Almost done. ZipClip will open by itself.", "Почти готово. ZipClip ще се отвори сам.").to_string() + &room(open.options), None),
                    Step::Finished(result) => {
                        open.result = Some(std::mem::replace(result, Ok(())));
                        drop(step);
                        send(TDM_ENABLE_BUTTON, IDCANCEL.0 as usize, 1);
                        send(TDM_CLICK_BUTTON, IDCANCEL.0 as usize, 0);
                        return S_OK;
                    }
                }
            };
            if text != open.shown {
                send(TDM_SET_ELEMENT_TEXT, TDE_CONTENT.0 as usize, HSTRING::from(&text).as_ptr() as isize);
                open.shown = text;
            }
            if open.marquee != share.is_none() {
                open.marquee = share.is_none();
                send(TDM_SET_MARQUEE_PROGRESS_BAR, open.marquee as usize, 0);
                send(TDM_SET_PROGRESS_BAR_MARQUEE, open.marquee as usize, 0);
                // Stopping halfway through copying files would leave a broken app.
                send(TDM_ENABLE_BUTTON, IDCANCEL.0 as usize, !open.marquee as isize);
            }
            if let Some(share) = share {
                send(TDM_SET_PROGRESS_BAR_POS, share.min(100) as usize, 0);
            }
        }
        // Too late to stop once files are being copied.
        TDN_BUTTON_CLICKED if open.result.is_none() && matches!(*open.progress.lock().unwrap(), Step::Installing) => return S_FALSE,
        _ => {}
    }
    S_OK
}

/// The window takes the keyboard when it opens, and Cancel is its only button. A space or Enter meant for another
/// program would otherwise stop everything without a word.
pub fn ask_stop(options: &Options) -> bool {
    const STOP: i32 = 101;
    const GO_ON: i32 = 102;
    let title = HSTRING::from(if options.update { pick(options, "Stop the update?", "Да спре ли обновяването?") } else { pick(options, "Stop the installation?", "Да спре ли инсталацията?") });
    let text = HSTRING::from(if options.update {
        pick(options, "ZipClip stays as it is. You can update it later.", "ZipClip остава както е. Може да го обновиш по-късно.")
    } else {
        pick(options, "You can open Setup again later.", "Може да отвориш инсталатора пак по-късно.")
    });
    let (go_on, stop) = (HSTRING::from(pick(options, "Keep going", "Продължи")), HSTRING::from(pick(options, "Stop", "Спри")));
    let buttons = [
        TASKDIALOG_BUTTON { nButtonID: GO_ON, pszButtonText: PCWSTR(go_on.as_ptr()) },
        TASKDIALOG_BUTTON { nButtonID: STOP, pszButtonText: PCWSTR(stop.as_ptr()) },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_USE_HICON_MAIN,
        pszWindowTitle: PCWSTR(windows::core::w!("ZipClip").0),
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { hMainIcon: icon() },
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: GO_ON,
        ..Default::default()
    };
    let mut pressed = 0;
    unsafe { TaskDialogIndirect(&config, Some(&mut pressed), None, None) }.is_ok() && pressed == STOP
}

pub fn ask_retry(options: &Options, error: &str) -> bool {
    let text = match error {
        "update-offline" => pick(options, "Check your internet connection and try again.", "Провери интернета и опитай пак."),
        "update-key" => pick(options, "GitHub didn't accept the saved key.", "GitHub не прие запазения ключ."),
        "update-none" => pick(options, "There is no version to download yet.", "Още няма версия за изтегляне."),
        "signature" => pick(options, "The download was damaged, so it was not installed.", "Изтегленият файл е повреден и не беше инсталиран."),
        "disk" => pick(options, "Windows couldn't save the download. Check your free disk space.", "Windows не успя да запази файла. Провери свободното място."),
        "install" => pick(options, "Windows couldn't finish the installation.", "Windows не успя да завърши инсталацията."),
        _ => pick(options, "GitHub didn't answer properly. Try again later.", "GitHub не отговори правилно. Опитай по-късно."),
    };
    let title = HSTRING::from(if options.update { pick(options, "ZipClip wasn't updated", "ZipClip не беше обновен") } else { pick(options, "ZipClip wasn't installed", "ZipClip не беше инсталиран") });
    let text = HSTRING::from(text);
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        dwCommonButtons: TDCBF_RETRY_BUTTON | TDCBF_CLOSE_BUTTON,
        pszWindowTitle: PCWSTR(windows::core::w!("ZipClip").0),
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: TD_WARNING_ICON },
        ..Default::default()
    };
    let mut pressed = 0;
    unsafe { TaskDialogIndirect(&config, Some(&mut pressed), None, None) }.is_ok() && pressed == IDRETRY.0
}
