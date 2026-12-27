//! Answers, boxes and round marks. They are Windows' own buttons, but we draw them: only then a value on an answer looks exactly as in the file, and only then
//! their words can be read on a dark ground.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use super::draw::{self, Brush, How};
use super::layout::{Area, Font, MARK, inside_answer};
use super::look::Look;
use super::signs::Shape;
use super::win32::{client_area, send};

/// What the mouse and the keyboard do with a button now.
struct State(u32);

impl State {
    fn of(button: HWND) -> State {
        let mut state = send(button, BM_GETSTATE, 0, 0) as u32;
        if !shows_the_focus(button) {
            state &= !BST_FOCUS;
        }
        State(state)
    }
    fn is(&self, what: u32) -> bool {
        self.0 & what != 0
    }
}

/// Windows shows the frame of the keyboard only to people who use the keyboard.
fn shows_the_focus(button: HWND) -> bool {
    send(button, WM_QUERYUISTATE, 0, 0) & UISF_HIDEFOCUS as isize == 0
}

/// The words as they are seen, without any meaning of an `&`.
pub struct Words<'a> {
    pub text: &'a str,
    pub note: &'a str,
    pub font: Font,
}

/// `is_main`: Enter takes this one.
pub fn draw_answer(look: &Look, dc: HDC, button: HWND, words: Words, is_main: bool) {
    let (area, state) = (client_area(button), State::of(button));
    let hot = state.is(BST_HOT | BST_PUSHED);
    let colours = &look.colours;
    let ground = if hot {
        colours.answer_hot
    } else {
        colours.pane
    };
    draw::fill(dc, area, &look.brush(ground));
    if is_main || state.is(BST_PUSHED) {
        frame(
            dc,
            area,
            look.scale.px(1),
            &look.brush(colours.answer_frame),
        );
    }
    let place = inside_answer(words.text, words.note, area.w, &look.ruler, look.scale);
    if let Some(arrow) = look.sign(Shape::Arrow, place.arrow.w) {
        arrow.draw(dc, place.arrow);
    }
    for (font, text, usual, area) in [
        (Font::Headline, words.text, colours.head, place.text),
        (Font::Body, words.note, colours.text, place.note),
    ] {
        let ink = draw::colour(colours.in_an_answer(usual, hot));
        draw::text(dc, look.fonts.get(font), ink, text, area, How::Lines);
    }
    if state.is(BST_FOCUS) {
        let inner = look.scale.px(3);
        focus(
            dc,
            Area::new(inner, inner, area.w - 2 * inner, area.h - 2 * inner),
        );
    }
}

/// A box or a round mark, and its words behind it.
pub fn draw_mark(look: &Look, dc: HDC, button: HWND, words: Words, is_round: bool, ground: &Brush) {
    let (area, state) = (client_area(button), State::of(button));
    draw::fill(dc, area, ground);
    let line = look.scale.px(1);
    let start = look.scale.px(MARK);
    let place = Area::new(start, 0, area.w - start, area.h);
    let ink = draw::colour(look.colours.text);
    draw::text(
        dc,
        look.fonts.get(words.font),
        ink,
        words.text,
        place,
        How::Lines,
    );
    let size = look.scale.px(13);
    glyph(
        dc,
        button,
        Area::new(0, (area.h - size) / 2, size, size),
        is_round,
        &state,
    );
    if state.is(BST_FOCUS) {
        focus(
            dc,
            Area::new(start - 2 * line, 0, area.w - start + 2 * line, area.h),
        );
    }
}

/// The box as this Windows draws it.
fn glyph(dc: HDC, button: HWND, place: Area, is_round: bool, state: &State) {
    let part = if is_round {
        BP_RADIOBUTTON
    } else {
        BP_CHECKBOX
    };
    let checked = if state.is(BST_CHECKED.0) { 4 } else { 0 };
    let now = match () {
        () if state.is(BST_PUSHED) => 3,
        () if state.is(BST_HOT) => 2,
        () => 1,
    };
    // SAFETY: the theme is closed again, and the rectangle lives as long as the call
    unsafe {
        let theme = OpenThemeData(Some(button), w!("Button"));
        let _ = DrawThemeBackground(theme, dc, part.0, checked + now, &draw::rect(place), None);
        let _ = CloseThemeData(theme);
    }
}

/// Does Enter press this one now? Windows has given it the look, see `marks_the_main_button`. A grey button is no goal for anybody.
pub fn is_the_goal(button: HWND) -> bool {
    // SAFETY: both only ask
    let (style, is_enabled) = unsafe {
        let style = GetWindowLongPtrW(button, GWL_STYLE) as i32;
        (style & BS_TYPEMASK, IsWindowEnabled(button).as_bool())
    };
    is_enabled && style == BS_DEFPUSHBUTTON
}

/// A blue frame on top of the button that Windows has drawn. In dark windows its own frame is only a little lighter than that of the others.
pub fn draw_goal(look: &Look, dc: HDC, button: HWND) {
    let (edge, line, corner) = (look.scale.px(1), look.scale.px(2), look.scale.px(8));
    let area = client_area(button);
    // SAFETY: a pen of ours, which is given back after the page has got its own things again
    unsafe {
        let pen = CreatePen(PS_INSIDEFRAME, line, draw::colour(look.colours.accent));
        let before = [
            SelectObject(dc, pen.into()),
            SelectObject(dc, GetStockObject(HOLLOW_BRUSH)),
        ];
        let (right, bottom) = (area.end() - edge, area.bottom() - edge);
        let _ = RoundRect(
            dc,
            area.x + edge,
            area.y + edge,
            right,
            bottom,
            corner,
            corner,
        );
        for thing in before {
            SelectObject(dc, thing);
        }
        let _ = DeleteObject(pen.into());
    }
}

fn frame(dc: HDC, area: Area, line: i32, brush: &Brush) {
    for side in [
        Area::new(area.x, area.y, area.w, line),
        Area::new(area.x, area.bottom() - line, area.w, line),
        Area::new(area.x, area.y, line, area.h),
        Area::new(area.end() - line, area.y, line, area.h),
    ] {
        draw::fill(dc, side, brush);
    }
}

fn focus(dc: HDC, area: Area) {
    // SAFETY: draws a line of points into the page that Windows has given us
    let _ = unsafe { DrawFocusRect(dc, &draw::rect(area)) };
}
