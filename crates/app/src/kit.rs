//! One function draws every `Page`. Windows' own controls, nothing of our own.

use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Shows the window above Excel, but the keyboard stays where it is: in the cell of the person.
pub fn appear(window: HWND) -> Result<()> {
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        }
        SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, how)?;
        SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, how)?; // seen, but not in front for ever
        let light = FLASHWINFO {
            cbSize: size_of::<FLASHWINFO>() as u32,
            hwnd: window,
            dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
            uCount: 3,
            dwTimeout: 0,
        };
        let _ = FlashWindowEx(&light);
    }
    Ok(())
}
