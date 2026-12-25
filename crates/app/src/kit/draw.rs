//! Fonts, texts and pictures of GDI. Everything that is made here is given back when nobody needs it any more.

use std::borrow::Cow;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IDIGITSUBSTITUTION};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::SystemParametersInfoForDpi;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DI_FLAGS, DI_NOMIRROR, DI_NORMAL, DestroyIcon, DrawIconEx, HICON, ICONINFO,
    NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS,
};
use windows::core::{PCWSTR, Result};

use super::layout::{Area, Font, Ruler, Scale};
use super::signs::{self, Paint, Shape};

/// 0xRRGGBB, as the drawings write a colour, to the order of Windows.
pub fn colour(rgb: u32) -> COLORREF {
    COLORREF((rgb & 0xff) << 16 | rgb & 0xff00 | rgb >> 16 & 0xff)
}

pub fn rect(area: Area) -> RECT {
    RECT {
        left: area.x,
        top: area.y,
        right: area.end(),
        bottom: area.bottom(),
    }
}

pub fn area(rect: RECT) -> Area {
    Area {
        x: rect.left,
        y: rect.top,
        w: rect.right - rect.left,
        h: rect.bottom - rect.top,
    }
}

static DIGITS_ARE_REPLACED: AtomicBool = AtomicBool::new(false);

/// Some PCs draw 123 with other digits, always or behind an Arabic word. In a window that promises "this stands in your file" that is a wrong picture.
pub fn ask_for_digits() {
    let mut answer = [0; 4];
    // SAFETY: Windows writes at most as many letters as `answer` has
    let letters =
        unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IDIGITSUBSTITUTION, Some(&mut answer)) };
    let never = letters > 0 && answer[0] == u16::from(b'1');
    DIGITS_ARE_REPLACED.store(!never, Ordering::Relaxed);
}

/// A text as it goes to Windows. The sign in front keeps the digits 0 to 9 and is not seen.
pub fn with_our_digits(text: &str) -> Cow<'_, str> {
    match DIGITS_ARE_REPLACED.load(Ordering::Relaxed) {
        true => format!("\u{206f}{text}").into(),
        false => text.into(),
    }
}

fn letters_of(text: &str) -> Vec<u16> {
    with_our_digits(text).encode_utf16().collect()
}

pub struct Brush(pub HBRUSH);

impl Brush {
    pub fn new(colour: COLORREF) -> Brush {
        // SAFETY: takes a number and gives a handle that belongs to us alone
        Brush(unsafe { CreateSolidBrush(colour) })
    }
}

impl Drop for Brush {
    fn drop(&mut self) {
        // SAFETY: the handle is ours, and nobody else has kept it
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}

pub fn fill(dc: HDC, area: Area, brush: &Brush) {
    // SAFETY: the rectangle lives as long as the call
    unsafe { FillRect(dc, &rect(area), brush.0) };
}

/// The font of Windows' own messages in the sizes of the drawings: 9 points for everything, 12 for a headline.
pub struct Fonts {
    body: HFONT,
    strong: HFONT,
    headline: HFONT,
    large: HFONT,
    code: HFONT,
}

impl Fonts {
    pub fn new(scale: Scale) -> Result<Fonts> {
        let usual = message_font(scale)?;
        let made = |change: &dyn Fn(&mut LOGFONTW)| {
            let mut font = usual;
            change(&mut font);
            // SAFETY: a complete description of a font
            unsafe { CreateFontIndirectW(&font) }
        };
        Ok(Fonts {
            body: made(&|_| ()),
            strong: made(&|font| {
                font.lfWeight = FW_SEMIBOLD.0 as i32;
                if font.lfFaceName == face("Segoe UI") {
                    font.lfFaceName = face("Segoe UI Semibold"); // a family of its own for GDI. Without its name the letters would be bold
                }
            }),
            headline: made(&|font| font.lfHeight = usual.lfHeight * 4 / 3),
            large: made(&|font| font.lfHeight = usual.lfHeight * 5 / 4),
            code: made(&|font| font.lfFaceName = face("Consolas")),
        })
    }

    pub fn get(&self, font: Font) -> HFONT {
        match font {
            Font::Body => self.body,
            Font::Strong => self.strong,
            Font::Headline => self.headline,
            Font::Large => self.large,
            Font::Code => self.code,
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for font in [self.body, self.strong, self.headline, self.large, self.code] {
            // SAFETY: the five are ours. The window lets go of its controls before it lets go of its fonts
            let _ = unsafe { DeleteObject(font.into()) };
        }
    }
}

fn message_font(scale: Scale) -> Result<LOGFONTW> {
    let size = size_of::<NONCLIENTMETRICSW>() as u32;
    let mut all = NONCLIENTMETRICSW {
        cbSize: size,
        ..Default::default()
    };
    // SAFETY: Windows fills the structure, and knows its size from its first field
    unsafe {
        SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS.0,
            size,
            Some((&raw mut all).cast()),
            0,
            scale.0 as u32,
        )?
    };
    Ok(all.lfMessageFont)
}

fn face(name: &str) -> [u16; 32] {
    let mut letters = [0; 32];
    for (place, letter) in letters.iter_mut().take(31).zip(name.encode_utf16()) {
        *place = letter;
    }
    letters
}

/// The same flags as a label uses that breaks its lines: so what fits here fits there. A name without a space is broken too.
const AS_A_LABEL: DRAW_TEXT_FORMAT =
    DRAW_TEXT_FORMAT(DT_WORDBREAK.0 | DT_EDITCONTROL.0 | DT_NOPREFIX.0 | DT_EXPANDTABS.0);

/// Measures with the fonts of the window, but without the window.
pub struct GdiRuler {
    page: HDC,
    fonts: Rc<Fonts>,
}

impl GdiRuler {
    pub fn new(fonts: Rc<Fonts>) -> GdiRuler {
        // SAFETY: a page in memory that belongs to us alone
        let page = unsafe { CreateCompatibleDC(None) };
        GdiRuler { page, fonts }
    }
}

impl Drop for GdiRuler {
    fn drop(&mut self) {
        // SAFETY: made in `new`
        let _ = unsafe { DeleteDC(self.page) };
    }
}

impl Ruler for GdiRuler {
    fn measure(&self, font: Font, text: &str, width: i32) -> (i32, i32) {
        if text.is_empty() {
            return (0, self.measure(font, "x", width).1); // see `text` below
        }
        let mut letters = letters_of(text);
        let mut needed = RECT {
            right: width,
            ..RECT::default()
        };
        // SAFETY: with DT_CALCRECT nothing is drawn, only `needed` is filled
        unsafe {
            let before = SelectObject(self.page, self.fonts.get(font).into());
            DrawTextW(
                self.page,
                &mut letters,
                &mut needed,
                DT_CALCRECT | AS_A_LABEL,
            );
            SelectObject(self.page, before);
        }
        (needed.right, needed.bottom)
    }
}

/// How a text stands in its place. The start is the side where reading begins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    /// In one line, in the middle of the height. What does not fit ends with "…".
    Line {
        to_the_end: bool,
    },
    Lines,
}

pub fn text(dc: HDC, font: HFONT, ink: COLORREF, text: &str, place: Area, how: How) {
    if text.is_empty() {
        return; // Windows looks at the first letter also when it is told that there is none
    }
    let mut letters = letters_of(text);
    let flags = match how {
        How::Lines => AS_A_LABEL,
        How::Line { to_the_end } => {
            let side = if to_the_end { DT_RIGHT } else { DT_LEFT };
            DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS | side
        }
    };
    // SAFETY: the letters live as long as the call, and without DT_MODIFYSTRING they are only read
    unsafe {
        let before = SelectObject(dc, font.into());
        SetTextColor(dc, ink);
        SetBkMode(dc, TRANSPARENT);
        DrawTextW(dc, &mut letters, &mut rect(place), flags);
        SelectObject(dc, before);
    }
}

/// A sign as Windows can draw it, also into a mirrored window.
pub struct Icon {
    handle: HICON,
    turns: bool,
}

impl Icon {
    pub fn new(shape: Shape, size: i32, paint: Paint) -> Result<Icon> {
        let side = size.max(1);
        let pixels = signs::picture(shape, side as usize, paint);
        let nothing_hidden = vec![0_u8; (side as usize).div_ceil(16) * 2 * side as usize]; // one bit for each pixel, lines of whole words
        // SAFETY: both pictures have the size that is told, and Windows copies them into the icon
        unsafe {
            let colours = CreateBitmap(side, side, 1, 32, Some(pixels.as_ptr().cast()));
            let mask = CreateBitmap(side, side, 1, 1, Some(nothing_hidden.as_ptr().cast()));
            let handle = CreateIconIndirect(&ICONINFO {
                fIcon: true.into(),
                hbmMask: mask,
                hbmColor: colours,
                ..Default::default()
            });
            let _ = DeleteObject(colours.into());
            let _ = DeleteObject(mask.into());
            Ok(Icon {
                handle: handle?,
                turns: shape.is_turned_in_arabic(),
            })
        }
    }

    pub fn draw(&self, dc: HDC, place: Area) {
        draw_icon(dc, self.handle, place, self.turns);
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: made in `new`
        let _ = unsafe { DestroyIcon(self.handle) };
    }
}

/// `turns`: in a mirrored window the picture is mirrored too. An arrow must be, our own sign and a question mark must not.
pub fn draw_icon(dc: HDC, icon: HICON, place: Area, turns: bool) {
    let how = if turns {
        DI_NORMAL
    } else {
        DI_FLAGS(DI_NORMAL.0 | DI_NOMIRROR.0)
    };
    // SAFETY: only handles and numbers. When it fails, a sign is missing beside words that say the same
    let _ = unsafe { DrawIconEx(dc, place.x, place.y, icon, place.w, place.h, 0, None, how) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_without_a_letter_is_a_text_too() {
        let fonts = Rc::new(Fonts::new(Scale(96)).unwrap());
        let ruler = GdiRuler::new(fonts.clone());
        let place = Area::new(0, 0, 100, 20);
        for how in [
            How::Lines,
            How::Line { to_the_end: false },
            How::Line { to_the_end: true },
        ] {
            for words in ["", " ", "a"] {
                let ink = colour(0x1a1a1a);
                text(ruler.page, fonts.get(Font::Body), ink, words, place, how);
            }
        }
        let (width, height) = ruler.measure(Font::Body, "", 100);
        assert_eq!((width, height), (0, ruler.measure(Font::Body, "a", 100).1));
        assert!(height > 0);
    }
}
