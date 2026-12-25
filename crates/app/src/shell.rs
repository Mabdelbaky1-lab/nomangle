//! What we ask of Windows itself: open the workbook, the entry under "Open with", the folder.

use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::*;

/// Opens the workbook as a double click would. Runs on a thread of its own: Excel may take half a minute to answer.
pub fn open_workbook(workbook: &HSTRING, window: HWND) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
        let _ = AllowSetForegroundWindow(ASFW_ANY); // Excel, not we, comes to the front
        let mut wish = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI | SEE_MASK_FLAG_LOG_USAGE,
            hwnd: window,
            lpFile: PCWSTR(workbook.as_ptr()), // C:\Users\...\NoMangle\orders.csv.xlsx, without \\?\
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut wish) // no answer says when Excel ends: never wait for a process here
    }
}
