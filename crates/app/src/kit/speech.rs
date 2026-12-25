//! For people who hear the window instead of seeing it.

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, HSTRING};

windows::core::link!("user32.dll" "system" fn MessageBeep(kind: u32) -> BOOL); // the crate has it in a part that we do not use

/// Says the page. A screen reader that ignores windows in the background says nothing, so there is a short sound as well: then Alt+Tab, and it reads the headline.
pub fn say(window: HWND, headline: HWND, text: &str) {
    if !somebody_listens() {
        return;
    }
    // SAFETY: only handles, numbers and texts that live as long as the calls. When one of them fails, the person still finds the text in the window
    unsafe {
        NotifyWinEvent(EVENT_OBJECT_LIVEREGIONCHANGED, headline, OBJID_CLIENT.0, 0);
        if let Ok(provider) = UiaHostProviderFromHwnd(window) {
            let how = (
                NotificationKind_ActionCompleted,
                NotificationProcessing_ImportantMostRecent,
            );
            let _ = UiaRaiseNotificationEvent(
                &provider,
                how.0,
                how.1,
                &BSTR::from(text),
                &BSTR::from("page"),
            );
        }
    }
}

/// The sound for a window that comes by itself, only for people who listen.
pub fn sound() {
    if somebody_listens() {
        // SAFETY: takes a number
        let _ = unsafe { MessageBeep(MB_ICONASTERISK.0) };
    }
}

fn somebody_listens() -> bool {
    let mut reader = BOOL(0);
    // SAFETY: Windows fills the one number. Narrator does not set it, so the second question is asked too
    unsafe {
        let known = SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            Some((&raw mut reader).cast()),
            Default::default(),
        );
        (known.is_ok() && reader.as_bool()) || UiaClientsAreListening().as_bool()
    }
}

/// What is said for a control, whatever Windows itself would make of its text.
pub fn name(control: HWND, name: &str) {
    // SAFETY: COM is started by the thread of the window. When it fails, a reader says "list" for a list, and for the others their text without an `&`
    unsafe {
        let names: windows::core::Result<IAccPropServices> =
            CoCreateInstance(&CAccPropServices, None, CLSCTX_INPROC_SERVER);
        if let Ok(names) = names {
            let _ = names.SetHwndPropStr(
                control,
                OBJID_CLIENT.0 as u32,
                CHILDID_SELF,
                PROPID_ACC_NAME,
                &HSTRING::from(name),
            );
        }
    }
}
