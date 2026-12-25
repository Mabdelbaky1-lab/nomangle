//! From one page to the next.

use std::rc::Rc;
use std::time::Instant;

use nomangle_flow::page::{Form, Page, id};
use nomangle_flow::session::Event;
use nomangle_flow::world::Lang;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result};

use super::Window;
use crate::kit::controls::{self, Around};
use crate::kit::layout::{Layout, Part, Scale, lay_out};
use crate::kit::look::{Look, theme_of_windows};
use crate::kit::parts::{Kind, Wanted, is_news, wanted};
use crate::kit::win32::send;
use crate::kit::{draw, list, speech};

/// What has to be drawn after that.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Draw {
    Everything,
    /// The controls do it by themselves.
    WhatHasChanged,
}

/// Why the controls are gone through once more.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Because {
    OfThePage,
    OfTheLook,
}

impl Window {
    pub(super) fn show(&self, page: Rc<Page>) -> Result<()> {
        let old = self.page.replace(page.clone());
        let (is_new_page, is_news) = (old.name != page.name, is_news(&old, &page));
        if is_news {
            self.shown_at.set(Instant::now());
            forget_the_click_that_has_begun(self.handle);
        }
        self.leave_the_full_screen(&page);
        self.take_the_form(&page);
        let title = draw::as_a_sentence(&page.title, self.lang.get());
        // SAFETY: the text lives as long as the call
        let _ = unsafe { SetWindowTextW(self.handle, &HSTRING::from(title)) };
        let draw = self.exchange(Because::OfThePage, is_new_page)?;
        if !self.is_visible() && !self.has_been_seen.get() {
            self.appear_for_the_first_time();
        } else if draw == Draw::Everything {
            self.redraw();
        }
        self.focus_the_right_control(is_new_page);
        self.marks_the_main_button();
        self.asks_for_the_same_lines(&page);
        if self.is_visible() && (is_new_page || old.said() != page.said()) {
            speech::say(self.handle, self.headline(), &page.said());
        }
        Ok(())
    }

    /// The list of a new save comes with all its lines, and what the person has typed still stands in the field. So it is said once more.
    fn asks_for_the_same_lines(&self, page: &Page) {
        let controls = self.controls.borrow();
        let field = controls.iter().find(|control| control.is(id::SEARCH));
        let has_all = (page.list.as_ref()).is_some_and(|list| list.searched.is_empty());
        let typed = field.map(|field| controls::typed(field.handle));
        if let Some(typed) = typed.filter(|typed| has_all && !typed.is_empty()) {
            self.say(Event::Search(page.turn, typed));
        }
    }

    pub(super) fn speak(&self, lang: Lang) {
        if self.lang.replace(lang) == lang {
            return;
        }
        // A control takes the direction of its window when it is made, so all of them are made again
        self.quietly(|| drop(self.controls.take()));
        // SAFETY: changes the style of a window of ours
        unsafe {
            let style = GetWindowLongPtrW(self.handle, GWL_EXSTYLE) & !(WS_EX_LAYOUTRTL.0 as isize);
            let turned = if lang == Lang::Ar {
                WS_EX_LAYOUTRTL.0 as isize
            } else {
                0
            };
            SetWindowLongPtrW(self.handle, GWL_EXSTYLE, style | turned);
        }
    }

    /// A window with a list can be made larger. A question has only the X.
    fn take_the_form(&self, page: &Page) {
        let kept = WS_VISIBLE | WS_MINIMIZE | WS_MAXIMIZE;
        let form = match (page.form, &page.list) {
            (Form::Window, Some(_)) => WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME,
            (Form::Window, None) => WS_MINIMIZEBOX,
            (Form::Question, _) => WINDOW_STYLE(0),
        };
        // SAFETY: changes the style of a window of ours. `stands.rs` tells Windows that the frame is another one
        unsafe {
            let now = WINDOW_STYLE(GetWindowLongPtrW(self.handle, GWL_STYLE) as u32) & kept;
            let style = now | WS_POPUP | WS_CAPTION | WS_SYSMENU | form;
            SetWindowLongPtrW(self.handle, GWL_STYLE, style.0 as isize);
        }
    }

    fn exchange(&self, because: Because, is_new_page: bool) -> Result<Draw> {
        let (page, look) = (self.page(), self.look());
        let layout = lay_out(&page, &look.ruler, look.scale, self.given_size(&page));
        let around = Around {
            window: self.handle,
            page: &page,
            look: &look,
            lang: self.lang.get(),
            is_new_page,
            is_new_look: because == Because::OfTheLook,
        };
        let wanted = wanted(&page, &layout);
        if because == Because::OfThePage && !is_new_page && self.has_these(&wanted, &layout) {
            self.fill_again(&around);
            return Ok(Draw::WhatHasChanged);
        }
        self.quietly(|| {
            let known = self.controls.take();
            let new = controls::exchange(&around, known, wanted)?;
            self.controls.replace(new);
            self.stand_as_large_as(&layout);
            Ok(Draw::Everything)
        })
    }

    /// The same controls with the same words in the same places.
    fn has_these(&self, wanted: &[Wanted], layout: &Layout) -> bool {
        let controls = self.controls.borrow();
        let known = controls.iter().map(|control| &control.wanted);
        known.eq(wanted) && *self.layout() == *layout
    }

    /// Only lines or ticks are others, as after every letter in the field to search in. If everything were drawn again, the window would flicker.
    fn fill_again(&self, around: &Around) {
        let before = self.is_changing.replace(true);
        for control in self.controls.borrow().iter() {
            control.fill(around, false);
        }
        if let Some(list) = list::shown() {
            list.takes_its_room();
        }
        self.is_changing.set(before);
    }

    /// Puts every control in its place, in the order in which they are read.
    pub(super) fn arrange(&self, layout: Layout) {
        let scale = self.look().scale;
        let controls = self.controls.borrow();
        let mut behind = None;
        for (control, (_, area)) in controls.iter().zip(&layout.parts) {
            control.stand(*area, behind, scale);
            behind = Some(control.handle);
        }
        self.layout.replace(Rc::new(layout));
    }

    /// Nobody sees the steps in between, and what the controls say meanwhile is not the work of the person.
    pub(super) fn quietly<T>(&self, work: impl FnOnce() -> T) -> T {
        let (was_visible, before) = (self.is_visible(), self.is_changing.replace(true));
        if was_visible {
            send(self.handle, WM_SETREDRAW, 0, 0);
        }
        let answer = work();
        if was_visible {
            send(self.handle, WM_SETREDRAW, 1, 0);
        }
        self.is_changing.set(before);
        answer
    }

    pub(super) fn redraw(&self) {
        // SAFETY: only a handle of ours and flags
        let _ = unsafe {
            RedrawWindow(
                Some(self.handle),
                None,
                None,
                RDW_ERASE | RDW_FRAME | RDW_INVALIDATE | RDW_ALLCHILDREN,
            )
        };
    }

    // ---- the keyboard ----

    fn focus_the_right_control(&self, is_new_page: bool) {
        // SAFETY: asks for handles
        let (now, in_front) = unsafe { (GetFocus(), GetForegroundWindow() == self.handle) };
        let is_there = self
            .controls
            .borrow()
            .iter()
            .any(|control| control.handle == now && control.wanted.enabled); // a grey one hears no key
        if is_there && !is_new_page {
            return; // the person is in the middle of something
        }
        match in_front {
            true => self.focus_the_first_control(),
            false => self.waits_for_the_keyboard.set(true),
        }
    }

    /// A page with nothing but links leaves the keyboard to the window. The frame around a link would only say "press here", and Tab goes to the first one.
    pub(super) fn focus_the_first_control(&self) {
        match self.first_control() {
            Some(first) => controls::focus(self.handle, first),
            None => {
                // SAFETY: a window of ours
                let _ = unsafe { SetFocus(Some(self.handle)) };
            }
        }
    }

    /// The list, else what Enter takes, else the first one that waits for a key.
    pub(super) fn first_control(&self) -> Option<HWND> {
        let page = self.page();
        let controls = self.controls.borrow();
        let find = |wish: &dyn Fn(&controls::Control) -> bool| {
            controls
                .iter()
                .find(|control| control.wanted.enabled && wish(control))
                .map(|control| control.handle)
        };
        find(&|control| control.wanted.part == Part::List)
            .or_else(|| find(&|control| page.main.is_some_and(|main| control.is(main))))
            .or_else(|| {
                let waits = |kind| !matches!(kind, Kind::Label | Kind::Excerpt | Kind::Link);
                find(&|control| waits(control.wanted.kind))
            })
    }

    /// Enter presses the main button wherever the keyboard is, and the person sees which one that is. Windows gives this look away and takes it back while the
    /// keyboard goes its way, so this comes last. Another button that has the keyboard keeps the look: there Enter presses that one.
    fn marks_the_main_button(&self) {
        let main = self.page().main.unwrap_or(0);
        if send(self.handle, DM_GETDEFID, 0, 0) as u16 != main {
            send(self.handle, DM_SETDEFID, main.into(), 0);
        }
        // SAFETY: asks for a handle
        let focus = unsafe { GetFocus() };
        let controls = self.controls.borrow();
        let buttons = || controls.iter().filter(|control| control.is_a_button());
        let is_on_a_button = buttons().any(|button| button.handle == focus);
        for button in buttons() {
            button.is_default(match is_on_a_button {
                true => button.handle == focus,
                false => button.is(main),
            });
        }
    }

    pub(super) fn headline(&self) -> HWND {
        let controls = self.controls.borrow();
        let found = controls
            .iter()
            .find(|control| control.wanted.part == Part::Headline);
        found.map_or(self.handle, |control| control.handle)
    }

    // ---- other colours, another scale ----

    pub(super) fn takes_other_colours(&self) {
        if self.fixed.theme.is_none() {
            self.takes_look(theme_of_windows, self.look().scale);
        }
    }

    pub(super) fn takes_look(&self, theme: impl Fn() -> super::Theme, scale: Scale) {
        let Ok(new) = Look::new(theme(), scale) else {
            return;
        }; // the old one stays
        let old = self.look.replace(Rc::new(new));
        self.title_bar_in_our_colours();
        if self.exchange(Because::OfTheLook, false).is_err() {
            return;
        }
        self.marks_the_main_button();
        self.redraw();
        drop(old); // only now has every control let go of its fonts
    }
}

/// A person holds the mouse or the space bar on a button while another page comes. The button that stands there then was never clicked.
fn forget_the_click_that_has_begun(window: HWND) {
    // SAFETY: asks for a handle of this thread
    let holder = unsafe { GetCapture() };
    if !holder.is_invalid() && holder != window {
        send(holder, WM_CANCELMODE, 0, 0);
    }
}
