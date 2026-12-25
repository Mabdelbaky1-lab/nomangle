//! What a window is drawn with: colours, fonts and signs for one scale. When a person changes any of them in Windows, the window gets a new one.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};
use windows::core::Result;

use super::draw::{self, Brush, Fonts, GdiRuler, Icon};
use super::layout::Scale;
use super::signs::{Paint, Shape};
use super::theme::{Colours, DARK, LIGHT, Theme};
use crate::registry;

pub struct Look {
    pub scale: Scale,
    pub theme: Theme,
    pub colours: Colours,
    pub fonts: Rc<Fonts>,
    pub ruler: GdiRuler,
    pub pane: Brush,
    pub foot: Brush,
    pub field: Brush,
    signs: RefCell<HashMap<(Shape, i32), Rc<Icon>>>,
}

impl Look {
    pub fn new(theme: Theme, scale: Scale) -> Result<Look> {
        let colours = match theme {
            Theme::Light => LIGHT,
            Theme::Dark => DARK,
            Theme::Contrast => chosen_by_the_person(),
        };
        draw::ask_for_digits();
        let fonts = Rc::new(Fonts::new(scale)?);
        let brush = |rgb| Brush::new(draw::colour(rgb));
        Ok(Look {
            scale,
            theme,
            colours,
            ruler: GdiRuler::new(fonts.clone()),
            fonts,
            pane: brush(colours.pane),
            foot: brush(colours.foot),
            field: brush(colours.field),
            signs: RefCell::default(),
        })
    }

    /// A brush for a colour that is needed now and then.
    pub fn brush(&self, rgb: u32) -> Brush {
        Brush::new(draw::colour(rgb))
    }

    /// `None` when Windows has no room left for a picture. The words beside a sign say the same.
    pub fn sign(&self, shape: Shape, size: i32) -> Option<Rc<Icon>> {
        if let Some(known) = self.signs.borrow().get(&(shape, size)) {
            return Some(known.clone());
        }
        let paint = match shape {
            Shape::Arrow => Paint {
                ground: self.colours.accent,
                mark: self.colours.accent,
            },
            _ => Paint::usual(shape),
        };
        let new = Rc::new(Icon::new(shape, size, paint).ok()?);
        self.signs.borrow_mut().insert((shape, size), new.clone());
        Some(new)
    }
}

/// High contrast goes before everything: whoever has chosen it cannot read our colours.
pub fn theme_of_windows() -> Theme {
    if has_high_contrast() {
        Theme::Contrast
    } else if wants_dark() && has_dark_title_bars() {
        Theme::Dark
    } else {
        Theme::Light
    }
}

fn has_high_contrast() -> bool {
    let size = size_of::<HIGHCONTRASTW>() as u32;
    let mut answer = HIGHCONTRASTW {
        cbSize: size,
        ..Default::default()
    };
    // SAFETY: Windows fills the structure, and knows its size from its first field
    let known = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            size,
            Some((&raw mut answer).cast()),
            Default::default(),
        )
    };
    known.is_ok() && answer.dwFlags.contains(HCF_HIGHCONTRASTON)
}

fn wants_dark() -> bool {
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    registry::number(HKEY_CURRENT_USER, key, "AppsUseLightTheme") == Some(0)
}

/// Windows 11. A dark window below a white title bar would be worse than a light one.
fn has_dark_title_bars() -> bool {
    let key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = registry::text(HKEY_LOCAL_MACHINE, key, "CurrentBuildNumber");
    build
        .and_then(|number| number.parse::<u32>().ok())
        .is_some_and(|number| number >= 22_000)
}

fn chosen_by_the_person() -> Colours {
    let of = |index| {
        // SAFETY: takes a number and gives a number
        let colour = unsafe { GetSysColor(index) };
        (colour & 0xff) << 16 | colour & 0xff00 | colour >> 16 & 0xff
    };
    let (pane, text) = (of(COLOR_WINDOW), of(COLOR_WINDOWTEXT));
    let (row, row_text) = (of(COLOR_HIGHLIGHT), of(COLOR_HIGHLIGHTTEXT));
    Colours {
        pane,
        text,
        head: text,
        dim: text,
        link: of(COLOR_HOTLIGHT),
        accent: of(COLOR_HOTLIGHT),
        foot: pane,
        foot_line: text,
        list_line: text,
        group: text,
        group_line: text,
        row,
        row_text,
        answer_frame: text,
        answer_hot: row,
        answer_hot_text: row_text,
        field: pane,
        code: pane,
        code_mark: row,
        code_mark_text: row_text,
    }
}
