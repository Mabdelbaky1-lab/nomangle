//! The words in the empty field to search in. Windows has such words too, but in one grey for every theme, and nobody can read that one on a dark ground.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::EM_GETRECT;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

use super::draw::{self, How};
use super::layout::Font;
use super::look::Look;
use super::win32::{outer_style_of, send_to};

struct Hint {
    field: HWND,
    look: Rc<Look>,
    text: String,
    /// Whether the field was empty when it was drawn the last time.
    is_seen: Cell<bool>,
}

thread_local! {
    /// A thread has one window, and a window has at most one field to search in.
    static HINT: RefCell<Option<Rc<Hint>>> = const { RefCell::new(None) };
}

/// From now on the field shows this text while it is empty.
pub fn show(field: HWND, look: &Rc<Look>, text: &str) {
    let is_the_same =
        |hint: &Rc<Hint>| hint.field == field && Rc::ptr_eq(&hint.look, look) && hint.text == text;
    if HINT.with(|slot| slot.borrow().as_ref().is_some_and(is_the_same)) {
        return; // this comes with every letter, and the field would flicker
    }
    let hint = Rc::new(Hint {
        field,
        look: look.clone(),
        text: text.into(),
        is_seen: Cell::new(false),
    });
    HINT.with(|slot| slot.replace(Some(hint)));
    // SAFETY: the function lives as long as the program, and Windows lets go of it together with the field
    unsafe {
        let _ = SetWindowSubclass(field, Some(on_message), 1, 0);
        let _ = InvalidateRect(Some(field), None, true);
    }
}

pub fn forget() {
    let gone = HINT.with(RefCell::take);
    drop(gone);
}

impl Hint {
    fn draw(&self) {
        let mut place = RECT::default();
        send_to(self.field, EM_GETRECT, 0, &mut place);
        let (font, ink) = (
            self.look.fonts.get(Font::Body),
            draw::colour(self.look.colours.dim),
        );
        // Windows does not mirror a field in which somebody types: in an Arabic window it writes from the right in it
        let how = How::Line {
            to_the_end: outer_style_of(self.field) & WS_EX_RIGHT.0 != 0,
        };
        // SAFETY: the page of a window of ours is given back at the end. The cursor blinks by turning colours around, so it has to be away meanwhile
        unsafe {
            let _ = HideCaret(Some(self.field));
            let page = GetDC(Some(self.field));
            draw::text(page, font, ink, &self.text, draw::area(place), how);
            ReleaseDC(Some(self.field), page);
            let _ = ShowCaret(Some(self.field));
        }
    }
}

extern "system" fn on_message(
    field: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: hands the message on as it came
    let answer = unsafe { DefSubclassProc(field, message, wparam, lparam) };
    let hint = HINT.with(|slot| slot.borrow().clone());
    let Some(hint) = hint.filter(|hint| hint.field == field) else {
        return answer;
    };
    // SAFETY: asks for a number
    let letters = unsafe { DefSubclassProc(field, WM_GETTEXTLENGTH, WPARAM(0), LPARAM(0)) };
    let is_empty = letters.0 == 0;
    if message == WM_PAINT {
        hint.is_seen.set(is_empty);
        if is_empty {
            hint.draw();
        }
    } else if hint.is_seen.get() != is_empty {
        // SAFETY: only a handle. The field draws only the letters that are new, and the hint would stay behind them
        let _ = unsafe { InvalidateRect(Some(field), None, true) };
    }
    answer
}
