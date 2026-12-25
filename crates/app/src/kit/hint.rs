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

fn hint_of(field: HWND) -> Option<Rc<Hint>> {
    let hint = HINT.with(|slot| slot.borrow().clone());
    hint.filter(|hint| hint.field == field)
}

fn is_empty(field: HWND) -> bool {
    // SAFETY: asks for a number
    unsafe { DefSubclassProc(field, WM_GETTEXTLENGTH, WPARAM(0), LPARAM(0)) }.0 == 0
}

extern "system" fn on_message(
    field: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if message == WM_PAINT && hint_of(field).is_some() && is_empty(field) {
        // SAFETY: only a handle. The hint is always drawn as a whole, and on top of an old one it would look bolder. So the ground has to be new everywhere
        let _ = unsafe { InvalidateRect(Some(field), None, true) };
    }
    // SAFETY: hands the message on as it came
    let answer = unsafe { DefSubclassProc(field, message, wparam, lparam) };
    let Some(hint) = hint_of(field) else {
        return answer;
    };
    let is_empty = is_empty(field);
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

#[cfg(test)]
mod tests {
    use windows::core::w;

    use super::*;
    use crate::kit::layout::Scale;
    use crate::kit::theme::Theme;
    use crate::kit::win32::client_area;
    use crate::testing::Screen;

    /// Alone on the screen, and without the keyboard: no cursor blinks in it.
    struct Field(HWND);

    impl Field {
        fn new() -> Field {
            let outer = WS_EX_NOACTIVATE | WS_EX_TOPMOST;
            // SAFETY: a window of this thread, of a class that Windows brings along. It is closed at the end of the test
            unsafe {
                let field = CreateWindowExW(
                    outer,
                    w!("Edit"),
                    w!(""),
                    WS_POPUP,
                    40,
                    40,
                    200,
                    24,
                    None,
                    None,
                    None,
                    None,
                );
                let field = Field(field.unwrap());
                let _ = ShowWindow(field.0, SW_SHOWNOACTIVATE);
                field
            }
        }

        /// The colours as they stand on the screen.
        fn dots(&self) -> Vec<u8> {
            let place = client_area(self.0);
            let mut dots = vec![0; (place.w * place.h * 4) as usize];
            // SAFETY: the picture is as large as `dots`, and everything that is taken here is given back
            unsafe {
                let screen = GetDC(Some(self.0));
                let page = CreateCompatibleDC(Some(screen));
                let picture = CreateBitmap(place.w, place.h, 1, 32, None);
                let before = SelectObject(page, picture.into());
                BitBlt(page, 0, 0, place.w, place.h, Some(screen), 0, 0, SRCCOPY).unwrap();
                SelectObject(page, before);
                GetBitmapBits(picture, dots.len() as i32, dots.as_mut_ptr().cast());
                let _ = DeleteObject(picture.into());
                let _ = DeleteDC(page);
                ReleaseDC(Some(self.0), screen);
            }
            dots
        }
    }

    impl Drop for Field {
        fn drop(&mut self) {
            forget();
            // SAFETY: made by `new`, on this thread
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }

    /// As it happens when another window goes away that has covered a corner of the field.
    #[test]
    fn the_hint_is_not_bolder_after_a_part_of_the_field_was_drawn_again() {
        let (_screen, field) = (Screen::mine(60), Field::new());
        let look = Rc::new(Look::new(Theme::Light, Scale(96)).unwrap());
        show(field.0, &look, "Find in the list");
        // SAFETY: only a handle
        let draws = || unsafe { UpdateWindow(field.0) }.unwrap();
        draws();
        let first = field.dots();
        let corner = RECT {
            right: 3,
            bottom: 3,
            ..Default::default()
        };
        // SAFETY: the rectangle lives as long as the call
        unsafe { InvalidateRect(Some(field.0), Some(&corner), true) }.unwrap();
        draws();
        assert!(field.dots() == first);

        hint_of(field.0).unwrap().draw();
        assert!(field.dots() != first, "this test would not see it");
    }
}
