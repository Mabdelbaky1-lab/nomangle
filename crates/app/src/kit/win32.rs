//! The few calls that every control needs, in one place.

use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, Result};

use super::layout::Area;

/// The sign of the program in the .exe, see `build.rs`.
pub const OUR_SIGN: PCWSTR = PCWSTR(std::ptr::without_provenance(1));

/// Only for messages that carry numbers. One with an address goes through [`send_text`] or [`send_to`].
pub fn send(handle: HWND, message: u32, number: usize, other: isize) -> isize {
    // SAFETY: Windows checks the handle, and numbers cannot point to anything
    unsafe { SendMessageW(handle, message, Some(WPARAM(number)), Some(LPARAM(other))).0 }
}

pub fn send_text(handle: HWND, message: u32, number: usize, text: &str) -> isize {
    let text = HSTRING::from(text);
    // SAFETY: the text ends with a zero and lives until the answer is there
    unsafe {
        SendMessageW(
            handle,
            message,
            Some(WPARAM(number)),
            Some(LPARAM(text.as_ptr() as isize)),
        )
        .0
    }
}

/// For messages that read or fill a structure: `value` must be the one that Microsoft names for this message.
pub fn send_to<T>(handle: HWND, message: u32, number: usize, value: &mut T) -> isize {
    // SAFETY: the structure lives until the answer is there, and nobody else has it meanwhile
    unsafe {
        SendMessageW(
            handle,
            message,
            Some(WPARAM(number)),
            Some(LPARAM(&raw mut *value as isize)),
        )
        .0
    }
}

pub fn instance() -> HINSTANCE {
    // SAFETY: asks for the running program itself, and that is always there
    unsafe { GetModuleHandleW(None) }.map_or(HINSTANCE::default(), HINSTANCE::from)
}

/// A control inside `parent`, still without a size.
pub fn control(
    parent: HWND,
    class: PCWSTR,
    text: &str,
    style: u32,
    outer_style: WINDOW_EX_STYLE,
    number: u16,
) -> Result<HWND> {
    let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style);
    let number = HMENU(usize::from(number) as *mut _); // for a child window Windows reads its number here
    // SAFETY: the texts live as long as the call, and the parent destroys its children itself
    unsafe {
        let text = HSTRING::from(text);
        CreateWindowExW(
            outer_style,
            class,
            &text,
            style,
            0,
            0,
            0,
            0,
            Some(parent),
            Some(number),
            Some(instance()),
            None,
        )
    }
}

pub fn client_area(handle: HWND) -> Area {
    let mut rect = RECT::default();
    // SAFETY: fills the rectangle, or leaves it empty for a window that is gone
    let _ = unsafe { GetClientRect(handle, &mut rect) };
    super::draw::area(rect)
}

pub fn window_area(handle: HWND) -> Area {
    let mut rect = RECT::default();
    // SAFETY: as above
    let _ = unsafe { GetWindowRect(handle, &mut rect) };
    super::draw::area(rect)
}

pub fn style_of(handle: HWND) -> u32 {
    // SAFETY: reads a number of the window
    unsafe { GetWindowLongPtrW(handle, GWL_STYLE) as u32 }
}

pub fn outer_style_of(handle: HWND) -> u32 {
    // SAFETY: as above
    unsafe { GetWindowLongPtrW(handle, GWL_EXSTYLE) as u32 }
}

pub fn text_of(handle: HWND) -> String {
    // SAFETY: Windows writes at most as many letters as there is room for
    unsafe {
        let mut letters = vec![0; GetWindowTextLengthW(handle).max(0) as usize + 1];
        let count = GetWindowTextW(handle, &mut letters).max(0) as usize;
        String::from_utf16_lossy(letters.get(..count).unwrap_or_default())
    }
}

/// The first window of this session of which this is true, from the front to the back.
pub fn first_window(mut fits: impl FnMut(HWND) -> bool) -> Option<HWND> {
    struct Search<'a> {
        fits: &'a mut dyn FnMut(HWND) -> bool,
        found: Option<HWND>,
    }

    extern "system" fn look_at(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: the value of the function below, and nobody else uses it during the call
        let search = unsafe { &mut *(search.0 as *mut Search) };
        if (search.fits)(window) {
            search.found = Some(window);
        }
        search.found.is_none().into()
    }

    let mut search = Search {
        fits: &mut fits,
        found: None,
    };
    // SAFETY: `search` lives longer than the call. The answer only says that the search ended early
    let _ = unsafe { EnumWindows(Some(look_at), LPARAM((&raw mut search) as isize)) };
    search.found
}
