//! What the person does with the mouse and the keyboard.

use std::time::Instant;

use nomangle_flow::page::id;
use nomangle_flow::session::Event;
use nomangle_flow::world::Lang;
use nomangle_flow::{reasons, texts};
use windows::Win32::Foundation::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::{HALF_A_SECOND, Theme, Window};
use crate::clipboard;
use crate::kit::buttons::{self, Words};
use crate::kit::controls::{self, typed};
use crate::kit::layout::{Font, Part, font_of_choice, without_alt};
use crate::kit::list::{self, Done};
use crate::kit::parts::Kind;
use crate::kit::plain;
use crate::kit::win32::send;

impl Window {
    /// A click, a key, or a message of a test script: all of them come this way. Only what the person can see and press counts.
    pub(super) fn on_command(&self, number: u16, code: u32) {
        if self.is_changing.get() {
            return;
        }
        let known = self
            .controls
            .borrow()
            .iter()
            .find(|control| control.is(number))
            .map(|control| {
                (
                    control.handle,
                    control.wanted.kind,
                    control.wanted.part,
                    control.wanted.enabled,
                )
            });
        let Some((handle, kind, part, enabled)) = known else {
            if number == id::HARMLESS {
                self.on_close(); // Esc in a window without such a button
            }
            return;
        };
        let turn = self.page().turn;
        match (kind, part, code) {
            _ if !enabled => {}
            (Kind::Search, _, EN_CHANGE) => self.say(Event::Search(turn, typed(handle))),
            (Kind::Language, _, CBN_SELCHANGE) => {
                let at = send(handle, CB_GETCURSEL, 0, 0);
                let chosen = usize::try_from(at).ok().and_then(|at| Lang::ALL.get(at));
                if let Some(lang) = chosen {
                    self.say(Event::Language(*lang));
                }
            }
            (Kind::Tick, _, BN_CLICKED) => {
                let on = send(handle, BM_GETCHECK, 0, 0) == 0;
                send(handle, BM_SETCHECK, usize::from(on), 0);
                self.say(Event::Tick(turn, on));
            }
            (Kind::Choice, Part::Choice(at), BN_CLICKED) => self.choose(at),
            (Kind::Button | Kind::Answer | Kind::Link, _, BN_CLICKED) => self.press(number),
            _ => {}
        }
    }

    fn press(&self, number: u16) {
        let is_an_answer = (id::ANSWER..id::ANSWER + 10).contains(&number);
        if (number == id::MAIN || is_an_answer) && self.is_too_early() {
            return;
        }
        self.say(Event::Press(self.page().turn, number));
    }

    fn is_too_early(&self) -> bool {
        self.shown_at.get().elapsed() < HALF_A_SECOND
    }

    fn choose(&self, at: usize) {
        for control in self.controls.borrow().iter() {
            if let Part::Choice(this) = control.wanted.part {
                control.is_chosen(this == at);
            }
        }
        self.say(Event::Choose(self.page().turn, at));
    }

    /// The X, or Esc.
    pub(super) fn on_close(&self) {
        let page = self.page();
        self.say(Event::Press(page.turn, page.close));
    }

    pub(super) fn on_notify(&self, lparam: LPARAM) -> Option<isize> {
        // SAFETY: every notice begins with this head
        let head = unsafe { *(lparam.0 as *const NMHDR) };
        if let Some(list) = list::shown().filter(|list| list.handle == head.hwndFrom) {
            let (answer, done) = list.on_notify(lparam);
            done.into_iter().for_each(|done| self.on_list(done));
            return answer;
        }
        match head.code {
            NM_CLICK | NM_RETURN => self.on_command(head.idFrom as u16, BN_CLICKED),
            NM_CUSTOMDRAW => {
                // SAFETY: this notice comes with this structure
                return self.draw_a_button(unsafe { &*(lparam.0 as *const NMCUSTOMDRAW) });
            }
            _ => return None,
        }
        Some(0)
    }

    fn on_list(&self, done: Done) {
        let page = self.page();
        match (done, page.list.is_some()) {
            (Done::Selected(line), true) => self.say(Event::Select(page.turn, line)),
            (Done::Selected(line), false) => self.say(Event::Choose(page.turn, line)),
            (Done::Opened(line), true) => {
                self.say(Event::Select(page.turn, line));
                self.say(Event::Press(page.turn, id::LIST));
            }
            (Done::Opened(line), false) => {
                self.say(Event::Choose(page.turn, line));
                if let Some(main) = page.main {
                    self.press(main);
                }
            }
        }
    }

    fn draw_a_button(&self, draw: &NMCUSTOMDRAW) -> Option<isize> {
        let look = self.look();
        let is_before = draw.dwDrawStage == CDDS_PREPAINT;
        let is_afterwards = draw.dwDrawStage == CDDS_POSTPAINT;
        if !is_before && !is_afterwards {
            return None;
        }
        let (page, controls) = (self.page(), self.controls.borrow());
        let control = controls
            .iter()
            .find(|control| control.handle == draw.hdr.hwndFrom)?;
        let (dc, button, part) = (draw.hdc, control.handle, control.wanted.part);
        if control.wanted.kind == Kind::Button {
            // Windows draws these. With high contrast and in light windows everybody sees which one Enter takes
            if look.theme != Theme::Dark || !buttons::is_the_goal(button) {
                return None;
            }
            if is_before {
                return Some(CDRF_NOTIFYPOSTPAINT as isize);
            }
            buttons::draw_goal(&look, dc, button);
            return Some(0);
        }
        if is_afterwards {
            return None;
        }
        match part {
            Part::Answer(at) => {
                let answer = page.answers.get(at)?;
                let words = Words {
                    text: &answer.text,
                    note: &answer.note,
                    font: Font::Headline,
                };
                buttons::draw_answer(&look, dc, button, words, page.main == Some(answer.id));
            }
            Part::Tick => {
                let text = without_alt(&page.tick.as_ref()?.text);
                let words = Words {
                    text: &text,
                    note: "",
                    font: Font::Body,
                };
                buttons::draw_mark(&look, dc, button, words, false, self.ground_of(&look, part));
            }
            Part::Choice(at) => {
                let choice = page.choices.get(at)?;
                let words = Words {
                    text: &choice.text,
                    note: "",
                    font: font_of_choice(&choice.note),
                };
                buttons::draw_mark(&look, dc, button, words, true, self.ground_of(&look, part));
            }
            _ => return None,
        }
        Some(CDRF_SKIPDEFAULT as isize)
    }

    // ---- the keyboard ----

    /// Keys that do not go to a control. -> whether this was one of them
    pub(super) fn takes_key(&self, message: &MSG) -> bool {
        if !matches!(message.message, WM_KEYDOWN | WM_CHAR) {
            return false;
        }
        let key = VIRTUAL_KEY(message.wParam.0 as u16);
        if self.is_the_search_field(message.hwnd) {
            return key == VK_RETURN && self.goes_to_the_lines();
        }
        if key == VK_RETURN || key == VK_SPACE {
            return self.is_too_early() || is_held_down(message); // it was meant for the table in Excel, or for the page before this one
        }
        message.message == WM_KEYDOWN && key == VK_C && is_held(VK_CONTROL) && self.copy()
    }

    fn is_the_search_field(&self, control: HWND) -> bool {
        let controls = self.controls.borrow();
        let is_it =
            |one: &controls::Control| one.wanted.kind == Kind::Search && one.handle == control;
        controls.iter().any(is_it)
    }

    /// Whoever types a word and presses Enter wants to see what was found. So here Enter does not press the main button, and the next one has to wait as on a new page.
    fn goes_to_the_lines(&self) -> bool {
        if let Some(list) = list::shown() {
            controls::focus(self.handle, list.handle);
        }
        self.shown_at.set(Instant::now());
        true
    }

    /// The marked lines of the list, or all of them.
    fn copy(&self) -> bool {
        let Some(list) = list::shown().filter(|_| self.page().list.is_some()) else {
            return false;
        };
        let lang = self.lang.get();
        if let Some(lines) = list.marked_lines() {
            if !clipboard::copy(self.handle, &lines, lang == Lang::Ar) {
                // nothing is borrowed here: this box keeps all messages of the window going
                let words = texts::Words(lang);
                plain::say(self.handle, words, &reasons::not_copied(words));
            }
            return true;
        }
        let has_a_button = {
            let controls = self.controls.borrow();
            controls.iter().any(|control| control.is(id::COPY))
        };
        if has_a_button {
            self.say(Event::Press(self.page().turn, id::COPY));
        }
        has_a_button
    }

    /// No control has it. Windows would give it to the first link in a sentence, or to the field to search in.
    pub(super) fn has_the_keyboard(&self) {
        if let Some(first) = self.first_control() {
            controls::focus(self.handle, first);
        }
    }

    pub(super) fn on_activate(&self, wparam: WPARAM, lparam: LPARAM) -> isize {
        // SAFETY: hands the message on as it came: Windows gives the keyboard back to the control that had it
        let answer = unsafe { DefDlgProcW(self.handle, WM_ACTIVATE, wparam, lparam) };
        if wparam.0 as u32 & 0xffff != WA_INACTIVE {
            if self.waits_for_the_keyboard.take() {
                self.focus_the_first_control();
            }
            self.say(Event::Look); // while the person was away, another program may have changed the file
        }
        answer.0
    }
}

/// The key sends itself again and again, until the person lets it go.
fn is_held_down(message: &MSG) -> bool {
    message.lParam.0 & (1 << 30) != 0
}

fn is_held(key: VIRTUAL_KEY) -> bool {
    // SAFETY: asks for the state of a key
    let state = unsafe { GetKeyState(key.0.into()) };
    state < 0
}
