//! How large the window is and where it stands.

use std::rc::Rc;
use std::time::Instant;

use nomangle_flow::folder::Place;
use nomangle_flow::page::Page;
use nomangle_flow::session::Event;
use nomangle_flow::world::Lang;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::{RAISE_AGAIN, Window};
use crate::kit::layout::{Area, Layout, Scale, lay_out};
use crate::kit::place::{self, Chosen, GAP};
use crate::kit::win32::{client_area, style_of, window_area};
use crate::kit::{appear, draw, speech};

impl Window {
    /// The size that the person has chosen, when this page can use it.
    pub(super) fn given_size(&self, page: &Page) -> Option<(i32, i32)> {
        page.list.as_ref()?;
        if self.is_on_the_full_screen() {
            let now = client_area(self.handle);
            return Some((now.w, now.h));
        }
        self.kept.get()
    }

    /// The window becomes as large as its page, and the controls get their places. When Windows gives it less room, the list gets shorter.
    pub(super) fn stand_as_large_as(&self, layout: &Layout) {
        self.layout.replace(Rc::new(layout.clone())); // first of all: Windows asks for the smallest size in between
        if !self.is_on_the_full_screen() {
            self.takes_size(self.outer_size(layout.size));
        }
        let now = client_area(self.handle);
        let is_smaller = !self.is_minimised() && (now.w, now.h) != layout.size;
        let has_a_list = self.page().list.is_some();
        self.arrange(match is_smaller && has_a_list {
            true => self.laid_out_for((now.w, now.h)),
            false => layout.clone(),
        });
    }

    fn laid_out_for(&self, size: (i32, i32)) -> Layout {
        let (page, look) = (self.page(), self.look());
        lay_out(&page, &look.ruler, look.scale, Some(size))
    }

    /// With the title bar and the edges that this window has.
    fn outer_size(&self, inner: (i32, i32)) -> (i32, i32) {
        let mut rect = draw::rect(Area::new(0, 0, inner.0, inner.1));
        // SAFETY: Windows fills the rectangle, and reads the style of a window of ours
        unsafe {
            let outer = WINDOW_EX_STYLE(GetWindowLongPtrW(self.handle, GWL_EXSTYLE) as u32);
            let style = WINDOW_STYLE(style_of(self.handle));
            let _ = AdjustWindowRectExForDpi(
                &mut rect,
                style,
                false,
                outer,
                GetDpiForWindow(self.handle),
            );
        }
        let area = draw::area(rect);
        (area.w, area.h)
    }

    fn takes_size(&self, size: (i32, i32)) {
        let old = self.normal_area();
        let turned = self.lang.get() == Lang::Ar;
        let at = match self.chosen.get() {
            Chosen::Nobody if !self.has_been_seen.get() => {
                place::in_the_middle(size, work_area_in_front())
            }
            Chosen::Corner => {
                let work = work_area(old);
                place::in_the_corner(size, work, turned, self.look().scale.px(GAP))
            }
            Chosen::Nobody | Chosen::Person => {
                place::after_a_change(old, size, work_area(old), turned)
            }
        };
        self.stands_at(at, size);
    }

    fn stands_at(&self, at: (i32, i32), size: (i32, i32)) {
        // SAFETY: moves a window of ours. A minimised one only remembers where it will stand
        unsafe {
            if self.is_minimised() {
                let mut known = WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    ..Default::default()
                };
                if GetWindowPlacement(self.handle, &mut known).is_ok() {
                    known.rcNormalPosition = draw::rect(Area::new(at.0, at.1, size.0, size.1));
                    known.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
                    let _ = SetWindowPlacement(self.handle, &known);
                }
                return;
            }
            let how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
            let _ = SetWindowPos(self.handle, None, at.0, at.1, size.0, size.1, how);
        }
    }

    /// Where the window stands, or will stand when it is not minimised any more.
    fn normal_area(&self) -> Area {
        if !self.is_minimised() {
            return window_area(self.handle);
        }
        let mut known = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        // SAFETY: Windows fills the structure
        let _ = unsafe { GetWindowPlacement(self.handle, &mut known) };
        draw::area(known.rcNormalPosition)
    }

    fn is_minimised(&self) -> bool {
        // SAFETY: asks a handle
        unsafe { IsIconic(self.handle) }.as_bool()
    }
    fn is_on_the_full_screen(&self) -> bool {
        // SAFETY: asks a handle
        unsafe { IsZoomed(self.handle) }.as_bool()
    }

    /// Only a list can use a whole screen.
    pub(super) fn leave_the_full_screen(&self, next: &Page) {
        if next.list.is_none() && self.is_on_the_full_screen() {
            // SAFETY: a window of ours
            let _ = unsafe { ShowWindow(self.handle, SW_SHOWNOACTIVATE) };
        }
    }

    // ---- in front ----

    pub(super) fn appear_for_the_first_time(&self) {
        self.has_been_seen.set(true);
        // SAFETY: a window of ours
        unsafe {
            let _ = ShowWindow(self.handle, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(self.handle);
        }
    }

    /// The first time in the corner beside the table, later where the person has put it.
    pub(super) fn appear(&self) {
        self.before.remember(self.handle);
        if self.chosen.get() == Chosen::Nobody {
            self.chosen.set(Chosen::Corner);
            let size = self.normal_area();
            let gap = self.look().scale.px(GAP);
            let turned = self.lang.get() == Lang::Ar;
            let size = (size.w, size.h);
            self.stands_at(
                place::in_the_corner(size, work_area_in_front(), turned, gap),
                size,
            );
        }
        self.shown_at.set(Instant::now());
        let _ = appear::raise(self.handle); // when it fails the button in the taskbar still says that there is something
        appear::flash(self.handle);
        speech::sound();
        speech::say(self.handle, self.headline(), &self.page().said());
    }

    pub(super) fn back_to_the_other_program(&self) {
        if self.before.gets_it_back(self.handle) {
            let _ = appear::raise(self.handle);
            // SAFETY: a clock of ours. The other program comes to the front in its own time, and then it stands above us
            unsafe { SetTimer(Some(self.handle), RAISE_AGAIN, 200, None) };
        }
    }

    pub(super) fn raise_again(&self) {
        // SAFETY: a clock of ours
        let _ = unsafe { KillTimer(Some(self.handle), RAISE_AGAIN) };
        self.raise();
    }

    pub(super) fn raise(&self) {
        if self.is_visible() {
            let _ = appear::raise(self.handle);
        }
    }

    pub(super) fn come_to_the_front(&self) {
        if !self.is_visible() {
            return;
        }
        // SAFETY: a window of ours. The program that calls us has the right to be in front and gives it away
        unsafe {
            if self.is_minimised() {
                let _ = ShowWindow(self.handle, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.handle);
        }
    }

    pub(super) fn hide(&self) {
        self.before.gets_it_back(self.handle);
        // SAFETY: a window of ours
        let _ = unsafe { ShowWindow(self.handle, SW_HIDE) };
    }

    pub(super) fn minimise(&self) {
        // SAFETY: a window of ours
        let _ = unsafe { ShowWindow(self.handle, SW_MINIMIZE) };
    }

    // ---- the person moves it ----

    pub(super) fn is_held(&self) {
        self.held.set(window_area(self.handle));
    }

    pub(super) fn is_let_go(&self) {
        let (old, new) = (self.held.get(), window_area(self.handle));
        if old == new {
            return;
        }
        self.chosen.set(Chosen::Person);
        if (old.w, old.h) != (new.w, new.h) {
            let inner = client_area(self.handle);
            self.kept.set(Some((inner.w, inner.h)));
        }
        let points = |pixels: i32| pixels * 96 / self.look().scale.0.max(1);
        let (width, height) = self.kept.get().unwrap_or((0, 0)); // 0: the window is as large as its page
        self.say(Event::Moved(Place {
            left: new.x,
            top: new.y,
            width: points(width),
            height: points(height),
        }));
    }

    pub(super) fn move_to(&self, place: Place) {
        let scale = self.look().scale;
        let size = self.normal_area();
        let there = Area::new(
            place.left,
            place.top,
            size.w.max(scale.px(200)),
            size.h.max(scale.px(100)),
        );
        // SAFETY: reads the rectangle
        let screen = unsafe { MonitorFromRect(&draw::rect(there), MONITOR_DEFAULTTONULL) };
        if screen.is_invalid() {
            return;
        }
        self.chosen.set(Chosen::Person);
        if place.width > 0 && place.height > 0 {
            self.kept
                .set(Some((scale.px(place.width), scale.px(place.height))));
        }
        self.stands_at((place.left, place.top), (size.w, size.h));
    }

    // ---- what Windows asks and tells ----

    pub(super) fn limit_the_size(&self, lparam: LPARAM) {
        let least = self.outer_size(self.layout().least);
        // SAFETY: this message comes with this structure, and it lives until we answer
        let limits = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
        limits.ptMinTrackSize = POINT {
            x: least.0,
            y: least.1,
        };
        if self.fixed.scale.is_some() {
            limits.ptMaxTrackSize = POINT {
                x: 16_000,
                y: 16_000,
            }; // a picture for 200 percent is larger than the screen of the test machine
        }
    }

    pub(super) fn on_size(&self, how: u32) {
        if how == SIZE_MINIMIZED || self.is_changing.get() || self.page().list.is_none() {
            return;
        }
        let now = client_area(self.handle);
        if (now.w, now.h) != self.layout().size {
            self.arrange(self.laid_out_for((now.w, now.h)));
            self.redraw();
        }
    }

    /// The window has come to a screen with other points, or the person has chosen another scale.
    pub(super) fn on_other_scale(&self, dpi: u16, lparam: LPARAM) {
        let (old, new) = (self.look().scale, Scale(i32::from(dpi)));
        if self.fixed.scale.is_some() || old == new {
            return;
        }
        let kept = self.kept.get();
        self.kept
            .set(kept.map(|(w, h)| (w * new.0 / old.0.max(1), h * new.0 / old.0.max(1))));
        // SAFETY: this message comes with a rectangle that lives until we answer. Without this place the window could jump between two screens for ever
        let wanted = draw::area(unsafe { *(lparam.0 as *const RECT) });
        self.stands_at((wanted.x, wanted.y), (wanted.w, wanted.h));
        let theme = self.look().theme;
        self.takes_look(|| theme, new);
    }
}

/// The part of a screen that no taskbar covers.
fn work_area(near: Area) -> Area {
    // SAFETY: reads the rectangle
    let screen = unsafe { MonitorFromRect(&draw::rect(near), MONITOR_DEFAULTTONEAREST) };
    work_area_of(screen)
}

/// The screen on which the person is working.
fn work_area_in_front() -> Area {
    // SAFETY: only handles. Without a window in front Windows takes the main screen
    let screen = unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY) };
    work_area_of(screen)
}

fn work_area_of(screen: HMONITOR) -> Area {
    let mut known = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: Windows fills the structure, and knows its size from its first field
    let _ = unsafe { GetMonitorInfoW(screen, &mut known) };
    draw::area(known.rcWork)
}
