//! The few calls that every control needs, in one place.

use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    DefSubclassProc, RemoveWindowSubclass, SUBCLASSPROC, SetWindowSubclass,
};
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

/// A window can have more than one listener with the same function. We never need that.
const THE_ONLY_ONE: usize = 1;

/// From now on `listener` gets every message of this window before the window does, together with `data`. It hands them on with [`hand_on`].
pub fn listen(window: HWND, listener: SUBCLASSPROC, data: usize) {
    // SAFETY: a function lives as long as the program, and what `data` means is only known to the function itself
    let _ = unsafe { SetWindowSubclass(window, listener, THE_ONLY_ONE, data) };
}

/// The message goes on to the window. With the last one the listener is taken out, because Windows wants it to be gone before the window is.
///
/// # Safety
///
/// Only from inside of `listener`, and with the message as it came.
pub unsafe fn hand_on(
    window: HWND,
    listener: SUBCLASSPROC,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: as above
    unsafe {
        if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(window, listener, THE_ONLY_ONE);
        }
        DefSubclassProc(window, message, wparam, lparam)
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use windows::Win32::UI::Shell::GetWindowSubclass;
    use windows::core::w;

    use super::*;

    thread_local! {
        /// Whether `ours` was still there after the last message.
        static HAS_STAYED: Cell<Option<bool>> = const { Cell::new(None) };
    }

    fn is_there(window: HWND) -> bool {
        // SAFETY: only a question
        unsafe { GetWindowSubclass(window, Some(ours), THE_ONLY_ONE, None) }.as_bool()
    }

    extern "system" fn ours(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        // SAFETY: the message as it came
        unsafe { hand_on(window, Some(ours), message, wparam, lparam) }
    }

    /// Who came last hears a message first, and sees what the others have done with it.
    extern "system" fn the_test(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        // SAFETY: the message as it came
        let answer = unsafe { hand_on(window, Some(the_test), message, wparam, lparam) };
        if message == WM_NCDESTROY {
            HAS_STAYED.set(Some(is_there(window)));
        }
        answer
    }

    #[test]
    fn a_listener_is_gone_before_the_window_is() {
        // SAFETY: a window of this thread that nobody can see, of a class that Windows brings along
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("Edit"),
                w!(""),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();
        listen(window, Some(ours), 0);
        listen(window, Some(the_test), 0);
        assert!(is_there(window));
        // SAFETY: made above
        unsafe { DestroyWindow(window) }.unwrap();
        assert_eq!(HAS_STAYED.get(), Some(false));
    }
}
