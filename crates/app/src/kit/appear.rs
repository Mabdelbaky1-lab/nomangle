//! The window comes in front, and the keyboard stays where it is.

use std::cell::Cell;

use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Shows the window above Excel, but the keyboard stays where it is: in the cell of the person.
pub fn raise(window: HWND) -> Result<()> {
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
    // SAFETY: only a handle, flags and numbers
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        }
        SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, how)?;
        SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, how) // seen, but not in front for ever
    }
}

/// The button in the taskbar lights up until the person looks at the window.
pub fn flash(window: HWND) {
    let light = FLASHWINFO {
        cbSize: size_of::<FLASHWINFO>() as u32,
        hwnd: window,
        dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
        uCount: 3,
        dwTimeout: 0,
    };
    // SAFETY: reads the structure
    let _ = unsafe { FlashWindowEx(&light) };
}

/// Who had the keyboard before a window of ours.
#[derive(Default)]
pub struct Before(Cell<HWND>);

impl Before {
    pub fn remember(&self, ours: HWND) {
        // SAFETY: asks for a handle
        let now = unsafe { GetForegroundWindow() };
        if now != ours && !now.is_invalid() {
            self.0.set(now);
        }
    }

    /// False: the keyboard is not with us, or the other window is gone.
    pub fn gets_it_back(&self, ours: HWND) -> bool {
        let before = self.0.get();
        // SAFETY: asks and tells handles
        unsafe {
            GetForegroundWindow() == ours
                && IsWindow(Some(before)).as_bool()
                && SetForegroundWindow(before).as_bool()
        }
    }
}
