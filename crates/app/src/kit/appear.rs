//! The window comes in front, and the keyboard stays where it is.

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
