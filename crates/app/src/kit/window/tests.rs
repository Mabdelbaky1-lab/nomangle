//! The window with the controls that a real Windows makes.

use std::thread;

use nomangle_flow::page::{NAMES, id};
use nomangle_flow::texts::Words;
use nomangle_flow::{pages, samples};

use super::*;
use crate::clipboard;
use crate::kit::controls;
use crate::kit::list;
use crate::kit::parts::{Kind, wanted};
use crate::kit::win32::{
    client_area, outer_style_of, send_text, send_to, style_of, text_of, window_area,
};
use crate::testing::Screen;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

mod reader;

/// How Windows sends a key: pressed now, or held down since the last time.
const ONCE: LPARAM = LPARAM(1);
const HELD_DOWN: LPARAM = LPARAM(1 | 1 << 30);

const NOTHING: [u16; 0] = [];

fn page_of(name: &str, lang: Lang) -> Page {
    match name {
        "hard" => samples::hard(lang),
        name => samples::page(name, lang).unwrap(),
    }
}

/// One window, and what the person does in it.
struct Stage {
    window: Rc<Window>,
    said: Rc<RefCell<Vec<Event>>>,
    _screen: Screen,
}

impl Stage {
    fn new(lang: Lang) -> Stage {
        let screen = Screen::mine(120);
        let said: Rc<RefCell<Vec<Event>>> = Rc::default();
        let known = said.clone();
        let out = move |said| match said {
            Said::Event(Event::Look) => {} // the window is in front, and that depends on what else happens on this PC
            Said::Event(event) => known.borrow_mut().push(event),
            _ => {}
        };
        let fixed = Fixed {
            theme: Some(Theme::Light),
            scale: Some(Scale(96)),
        };
        Stage {
            window: Window::open(lang, fixed, out).unwrap(),
            said,
            _screen: screen,
        }
    }

    fn shows(&self, name: &str) -> Rc<Page> {
        self.shows_page(page_of(name, self.window.lang.get()))
    }

    fn shows_page(&self, page: Page) -> Rc<Page> {
        let page = Rc::new(page);
        self.window.show(page.clone()).unwrap();
        page
    }

    /// What the window has said since the last time.
    fn said(&self) -> Vec<Event> {
        let mut message = MSG::default();
        // SAFETY: Windows fills the message
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            self.window.passes_on(&message);
        }
        self.said.take()
    }

    fn control(&self, number: u16) -> HWND {
        // SAFETY: asks for a handle
        unsafe { GetDlgItem(Some(self.window.handle), number.into()) }.unwrap()
    }

    /// In the order in which a reader comes to them.
    fn controls(&self) -> Vec<HWND> {
        let next = |handle, which| {
            // SAFETY: asks for a handle
            unsafe { GetWindow(handle, which) }.ok()
        };
        let first = next(self.window.handle, GW_CHILD);
        std::iter::successors(first, |control| next(*control, GW_HWNDNEXT)).collect()
    }

    /// As the test scripts press it.
    fn press(&self, number: u16) {
        self.tells(number, BN_CLICKED);
    }

    fn tells(&self, number: u16, code: u32) {
        let number_and_code = usize::from(number) | (code as usize) << 16;
        let control = self.control(number).0 as isize;
        send(self.window.handle, WM_COMMAND, number_and_code, control);
    }

    fn key(&self, key: VIRTUAL_KEY) {
        self.key_in(
            self.window.first_control().unwrap_or(self.window.handle),
            key,
            ONCE,
        );
    }

    fn key_in(&self, place: HWND, key: VIRTUAL_KEY, how: LPARAM) {
        // SAFETY: a message for a window of ours, as the keyboard sends it
        unsafe { PostMessageW(Some(place), WM_KEYDOWN, WPARAM(key.0.into()), how) }.unwrap();
    }

    /// Which buttons it takes for pressed since the last time.
    fn pressed(&self) -> Vec<u16> {
        let button = |event| match event {
            Event::Press(_, button) => Some(button),
            _ => None,
        };
        self.said().into_iter().filter_map(button).collect()
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.window.close();
    }
}

fn number_of(control: HWND) -> u16 {
    // SAFETY: asks for a number
    unsafe { GetDlgCtrlID(control) as u16 }
}

fn is_turned(window: HWND) -> bool {
    outer_style_of(window) & WS_EX_LAYOUTRTL.0 != 0
}

/// Windows never mirrors a field in which somebody types. It writes from the right in it, and that looks the same.
fn is_turned_as(kind: Kind, control: HWND) -> bool {
    let from_the_right = WS_EX_RIGHT.0 | WS_EX_RTLREADING.0;
    match kind {
        Kind::Search => outer_style_of(control) & from_the_right == from_the_right,
        _ => is_turned(control),
    }
}

/// One window goes through all of them, so each page also proves that nothing of the one before it is left.
#[test]
fn every_page_has_its_controls_in_their_order_and_says_nothing_by_itself() {
    for lang in Lang::ALL {
        let stage = Stage::new(lang);
        for name in NAMES.into_iter().chain(["hard"]) {
            let page = stage.shows(name);
            let must: Vec<(u16, bool)> = wanted(&page, &stage.window.layout())
                .iter()
                .map(|one| (one.number, one.enabled))
                .collect();
            let is_there = |control: &HWND| {
                let style = style_of(*control);
                let is_enabled = style & WS_DISABLED.0 == 0;
                (style & WS_VISIBLE.0 != 0).then_some((number_of(*control), is_enabled))
            };
            let are: Vec<(u16, bool)> = stage.controls().iter().filter_map(is_there).collect();
            assert_eq!(are, must, "{name}, {}", lang.name());
            assert_eq!(stage.said(), [], "{name}, {}", lang.name());
        }
    }
}

#[test]
fn the_x_and_esc_say_the_same_on_every_page() {
    let stage = Stage::new(Lang::En);
    for name in NAMES {
        let page = stage.shows(name);
        send(stage.window.handle, WM_CLOSE, 0, 0);
        stage.key(VK_ESCAPE);
        let closed = Event::Press(page.turn, page.close);
        assert_eq!(stage.said(), [closed.clone(), closed], "{name}");
    }
}

#[test]
fn nothing_is_answered_in_the_first_half_second() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("changed-3");
    stage.press(id::MAIN);
    stage.key(VK_RETURN);
    assert_eq!(stage.said(), []);
    stage.press(id::HARMLESS);
    let harmless = Event::Press(page.turn, id::HARMLESS);
    assert_eq!(stage.said(), [harmless], "this one can be pressed at once");
    thread::sleep(HALF_A_SECOND);
    stage.key(VK_RETURN);
    stage.press(id::MAIN);
    let main = Event::Press(page.turn, id::MAIN);
    assert_eq!(stage.said(), [main.clone(), main]);

    let page = stage.shows("ask");
    stage.press(id::ANSWER);
    assert_eq!(stage.said(), []);
    thread::sleep(HALF_A_SECOND);
    stage.press(id::ANSWER + 1);
    assert_eq!(stage.said(), [Event::Press(page.turn, id::ANSWER + 1)]);
    stage.window.appear();
    stage.press(id::ANSWER);
    assert_eq!(stage.said(), [], "the window has just come before the eyes");
}

#[test]
fn a_grey_button_and_a_number_that_is_not_there_do_nothing() {
    let stage = Stage::new(Lang::En);
    stage.shows("back");
    thread::sleep(HALF_A_SECOND);
    stage.press(id::MAIN);
    send(stage.window.handle, WM_COMMAND, id::ANSWER.into(), 0);
    assert_eq!(stage.said(), []);
}

#[test]
fn what_the_person_ticks_types_and_chooses_is_said() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("first");
    let was_on = page.tick.as_ref().unwrap().on;
    stage.press(id::MENU_ENTRY);
    stage.press(id::MENU_ENTRY);
    let tick = |on| Event::Tick(page.turn, on);
    assert_eq!(stage.said(), [tick(!was_on), tick(was_on)]);
    for (at, lang) in Lang::ALL.into_iter().enumerate() {
        send(stage.control(id::LANGUAGE), CB_SETCURSEL, at, 0);
        stage.tells(id::LANGUAGE, CBN_SELCHANGE);
        assert_eq!(stage.said(), [Event::Language(lang)]);
    }

    let page = stage.shows("changed-300");
    send_text(stage.control(id::SEARCH), WM_SETTEXT, 0, "قهوة 12");
    let typed = Event::Search(page.turn, "قهوة 12".into());
    assert_eq!(stage.said(), [typed]);
}

#[test]
fn the_button_can_be_pressed_right_after_the_box_was_ticked() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("changed-3");
    thread::sleep(HALF_A_SECOND);
    stage.press(id::TICK);
    stage.press(id::MAIN);
    let main = Event::Press(page.turn, id::MAIN);
    let tick = Event::Tick(page.turn, true);
    assert_eq!(stage.said(), [tick, main.clone()]);
    let mut ticked = Page::clone(&page);
    ticked.tick.as_mut().unwrap().on = true;
    stage.shows_page(ticked);
    stage.press(id::MAIN);
    assert_eq!(stage.said(), [main], "this page is no news");
}

fn waits_for_drawing(control: HWND) -> bool {
    // SAFETY: asks for a number
    unsafe { GetUpdateRect(control, None, false) }.as_bool()
}

/// What the session answers to a word in the field: one line of all.
fn one_line_of(page: &Page, word: &str) -> Page {
    let mut found = Page::clone(page);
    found.turn += 1;
    let lines = found.list.as_mut().unwrap();
    lines.rows.truncate(1);
    lines.searched = word.into();
    found
}

/// Of each column, and then a zero: there are fewer than seven.
fn widths_of(list: HWND) -> Vec<isize> {
    let width = |at| send(list, LVM_GETCOLUMNWIDTH, at, 0);
    (0..7).map(width).collect()
}

/// The scroll bar goes with the lines, and the columns stay in their places nevertheless.
#[test]
fn a_letter_in_the_search_field_changes_only_the_lines() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("changed-300");
    let field = stage.control(id::SEARCH);
    send_text(field, WM_SETTEXT, 0, "soap");
    stage.said();
    let frame = || (stage.controls(), window_area(stage.window.handle));
    let (before, list) = (frame(), stage.control(id::LIST));
    let (widths, room) = (widths_of(list), client_area(list).w);

    stage.shows_page(one_line_of(&page, "soap"));
    assert_eq!(send(list, LVM_GETITEMCOUNT, 0, 0), 1);
    assert!(client_area(list).w > room, "there was a scroll bar");
    assert_eq!((frame(), widths_of(list)), (before, widths.clone()));
    assert_eq!(text_of(field), "soap");
    let drawn_again: Vec<u16> = (stage.controls().into_iter())
        .filter(|control| waits_for_drawing(*control))
        .map(number_of)
        .collect();
    assert_eq!(drawn_again, [id::LIST]);
    assert_eq!(stage.said(), []);

    // a new save, and its list has all lines again: what stands in the field is said once more
    let mut again = Page::clone(&page);
    again.turn += 2;
    stage.shows_page(again);
    assert_eq!(stage.said(), [Event::Search(page.turn + 2, "soap".into())]);
    assert_eq!((widths_of(list), client_area(list).w), (widths, room));

    stage.shows("written");
    stage.shows_page(Page::clone(&page));
    assert_eq!(text_of(stage.control(id::SEARCH)), "");
}

/// Another width of the window is the only thing that moves the columns during a search.
#[test]
fn in_a_wider_window_the_columns_fill_the_list_also_during_a_search() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("changed-300");
    send_text(stage.control(id::SEARCH), WM_SETTEXT, 0, "soap");
    stage.shows_page(one_line_of(&page, "soap"));
    let (window, list) = (stage.window.handle, stage.control(id::LIST));
    let left_empty = || client_area(list).w - widths_of(list).iter().sum::<isize>() as i32;
    assert!(left_empty() > 0, "where the scroll bar was");

    let (now, how) = (window_area(window), SWP_NOMOVE | SWP_NOZORDER);
    // SAFETY: a window of ours, as if the person had pulled at its edge
    unsafe { SetWindowPos(window, None, 0, 0, now.w + 100, now.h, how) }.unwrap();
    assert_eq!(left_empty(), 0);
}

/// Somebody who has typed a word and presses Enter wants to see the lines that were found, and not to write 300 changes.
#[test]
fn enter_in_the_search_field_goes_to_the_lines_and_writes_nothing() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("changed-300");
    let (field, list) = (stage.control(id::SEARCH), stage.control(id::LIST));
    stage.key_in(field, VK_SPACE, ONCE);
    let search = Event::Search(page.turn, " ".into());
    assert!(
        stage.said().contains(&search),
        "also in the first half second"
    );

    thread::sleep(HALF_A_SECOND);
    stage.key_in(field, VK_RETURN, ONCE);
    assert_eq!(stage.pressed(), NOTHING);
    // SAFETY: asks for a handle
    assert_eq!(unsafe { GetFocus() }, list);
    stage.key_in(list, VK_RETURN, ONCE);
    assert_eq!(stage.pressed(), NOTHING, "twice in a row is one Enter");
    thread::sleep(HALF_A_SECOND);
    stage.key_in(list, VK_RETURN, HELD_DOWN);
    assert_eq!(stage.pressed(), NOTHING);
    stage.key_in(list, VK_RETURN, ONCE);
    assert_eq!(stage.pressed(), [id::MAIN]);
}

#[test]
fn a_tick_of_the_person_does_not_stop_the_hand_for_half_a_second() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("changed-3");
    thread::sleep(HALF_A_SECOND);
    let mut ticked = Page::clone(&page);
    ticked.turn += 1;
    ticked.tick.as_mut().unwrap().on = true;
    let ticked = stage.shows_page(ticked);
    stage.press(id::MAIN);
    assert_eq!(stage.said(), [Event::Press(ticked.turn, id::MAIN)]);

    let mut other = Page::clone(&ticked);
    other.turn += 1;
    other.list.as_mut().unwrap().rows.truncate(2);
    stage.shows_page(other);
    stage.press(id::MAIN);
    assert_eq!(stage.said(), [], "Excel has saved once more");
}

#[test]
fn one_of_a_few_choices_and_one_of_many_is_said_in_the_same_way() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("undo");
    stage.press(200 + 2);
    assert_eq!(stage.said(), [Event::Choose(page.turn, 2)]);

    let mut many = Page::clone(&page);
    many.choices = page.choices.iter().cycle().take(21).cloned().collect();
    many.turn += 1;
    let many = stage.shows_page(many);
    let list = list::shown().unwrap().handle;
    mark(list, 20);
    assert_eq!(stage.said(), [Event::Choose(many.turn, 20)]);
}

/// As a click on this line does it.
fn mark(list: HWND, line: usize) {
    let state = LIST_VIEW_ITEM_STATE_FLAGS(LVIS_FOCUSED.0 | LVIS_SELECTED.0);
    for (line, state) in [(usize::MAX, LIST_VIEW_ITEM_STATE_FLAGS(0)), (line, state)] {
        let mut item = LVITEMW {
            state,
            stateMask: LIST_VIEW_ITEM_STATE_FLAGS(LVIS_FOCUSED.0 | LVIS_SELECTED.0),
            ..Default::default()
        };
        send_to(list, LVM_SETITEMSTATE, line, &mut item);
    }
}

#[test]
fn enter_opens_a_line_that_waits_for_an_answer_and_else_presses_the_main_button() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("unclear");
    let rows = &page.list.as_ref().unwrap().rows;
    let find = |unclear| {
        let fits = |row: &nomangle_flow::page::Row| {
            (row.kind == nomangle_flow::page::RowKind::Unclear) == unclear
        };
        rows.iter().position(fits).unwrap()
    };
    thread::sleep(HALF_A_SECOND);
    let list = stage.control(id::LIST);
    // while a question is open the main button leads there
    assert_eq!(page.main, Some(id::DECIDE));
    for (line, pressed) in [(find(true), id::LIST), (find(false), id::DECIDE)] {
        mark(list, line);
        stage.said();
        stage.key(VK_RETURN);
        let said = stage.said();
        assert_eq!(
            said.last(),
            Some(&Event::Press(page.turn, pressed)),
            "{said:?}"
        );
    }
}

/// As if the person held this key down. It counts only for the thread of this test.
fn hold(key: VIRTUAL_KEY) {
    let mut keys = [0; 256];
    keys[usize::from(key.0)] = 0x80;
    // SAFETY: Windows reads the 256 bytes
    unsafe { SetKeyboardState(&keys) }.unwrap();
}

#[test]
fn a_marked_line_can_be_pasted_as_text_and_as_a_table() {
    let stage = Stage::new(Lang::Ar);
    stage.shows("unclear"); // the first question is marked from the beginning
    stage.said();
    hold(VK_CONTROL);
    stage.key(VK_C);
    assert_eq!(stage.said(), []);
    let (text, table) = clipboard::pasted();
    assert_eq!(
        text,
        "12\tشاي بالزعفران 50 جم\tالسعر\t14.00\t2026-05-14\tحوّلها إكسل إلى تاريخ"
    );
    assert_eq!(table, clipboard::as_html(&text, true));
}

#[test]
fn without_a_marked_line_the_whole_list_is_copied() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("changed-3");
    stage.said();
    hold(VK_CONTROL);
    stage.key(VK_C);
    assert_eq!(stage.said(), [Event::Press(page.turn, id::COPY)]);
}

/// Which buttons have the look of the one that Enter presses.
fn default_buttons(stage: &Stage, page: &Page) -> Vec<u16> {
    let is_default = |number: &u16| {
        let look = style_of(stage.control(*number)).cast_signed() & BS_TYPEMASK;
        look == BS_DEFPUSHBUTTON || look == BS_DEFCOMMANDLINK
    };
    let buttons = wanted(page, &stage.window.layout()).into_iter();
    let buttons = buttons.filter(|one| matches!(one.kind, Kind::Button | Kind::Answer));
    buttons.map(|one| one.number).filter(is_default).collect()
}

#[test]
fn the_main_button_looks_like_it_and_no_other_one_does() {
    let stage = Stage::new(Lang::En);
    for name in NAMES {
        let page = stage.shows(name);
        let main: Vec<u16> = page.main.into_iter().collect();
        assert_eq!(default_buttons(&stage, &page), main, "{name}");
        stage.window.takes_look(|| Theme::Light, Scale(96));
        assert_eq!(
            default_buttons(&stage, &page),
            main,
            "{name}, other colours"
        );
    }
    let page = stage.shows("changed-3");
    controls::focus(stage.window.handle, stage.control(id::HARMLESS));
    assert_eq!(default_buttons(&stage, &page), [id::HARMLESS]);
    let mut ticked = Page::clone(&page);
    ticked.tick.as_mut().unwrap().on = true;
    let page = stage.shows_page(ticked);
    assert_eq!(default_buttons(&stage, &page), [id::HARMLESS]);
}

#[test]
fn a_page_with_nothing_but_links_waits_for_tab() {
    let stage = Stage::new(Lang::En);
    // SAFETY: asks for a handle
    let focus = || unsafe { GetFocus() };
    for before in ["first", "changed-300"] {
        stage.shows(before);
        let page = stage.shows("waiting");
        // SAFETY: a window of ours. Another program may be in front, and then Windows would do this later
        let _ = unsafe { SetFocus(Some(stage.window.handle)) };
        assert_eq!(focus(), stage.window.handle, "after {before}");
        thread::sleep(HALF_A_SECOND); // else the two keys would not count in any case
        stage.key_in(focus(), VK_RETURN, ONCE);
        stage.key_in(focus(), VK_SPACE, ONCE);
        assert_eq!(stage.said(), []);
        stage.key_in(focus(), VK_TAB, ONCE);
        assert_eq!(stage.said(), []);
        let mut links = wanted(&page, &stage.window.layout()).into_iter();
        let first = links.find(|one| one.kind == Kind::Link).unwrap();
        assert_eq!(focus(), stage.control(first.number));
    }
}

/// Windows sends no key to a grey button. If the keyboard stayed there, Esc and Tab would be dead as long as the CSV is written.
#[test]
fn a_button_that_turns_grey_gives_the_keyboard_away() {
    let stage = Stage::new(Lang::En);
    let page = stage.shows("changed-3");
    controls::focus(stage.window.handle, stage.control(id::MAIN));
    stage.window.waits_for_the_keyboard.set(false);
    stage.shows_page(pages::writing(Words(Lang::En), "list.csv", &page));
    // SAFETY: asks for a handle
    let is_at_the_list = unsafe { GetFocus() } == stage.control(id::LIST);
    let will_be_there = stage.window.waits_for_the_keyboard.get(); // when another program is in front
    assert!(is_at_the_list || will_be_there);
}

#[test]
fn the_keyboard_goes_to_the_list_and_not_to_the_field_above_it() {
    let stage = Stage::new(Lang::En);
    for name in ["changed-300", "unclear", "home"] {
        stage.shows(name);
        // SAFETY: a window of ours
        let _ = unsafe { SetFocus(Some(stage.window.handle)) };
        // SAFETY: asks for a handle
        assert_eq!(unsafe { GetFocus() }, stage.control(id::LIST), "{name}");
    }
}

#[test]
fn everything_turns_around_with_the_language_except_an_excerpt() {
    let stage = Stage::new(Lang::En);
    for lang in [Lang::En, Lang::Ar, Lang::En] {
        stage.window.speak(lang);
        for name in ["changed-300", "first", "cannot-quote"] {
            let page = stage.shows(name);
            assert_eq!(is_turned(stage.window.handle), lang == Lang::Ar);
            let layout = stage.window.layout();
            for one in wanted(&page, &layout) {
                assert_eq!(
                    is_turned_as(one.kind, stage.control(one.number)),
                    lang == Lang::Ar && one.kind != Kind::Excerpt,
                    "{name}, {}: {one:?}",
                    lang.name()
                );
            }
        }
    }
}

#[test]
fn a_window_that_the_person_has_closed_comes_back_only_with_news() {
    let stage = Stage::new(Lang::En);
    assert!(!stage.window.is_visible());
    stage.shows("waiting");
    assert!(stage.window.is_visible());
    stage.window.hide();
    stage.shows("same");
    stage.window.raise();
    stage.window.come_to_the_front();
    assert!(!stage.window.is_visible());
    stage.window.appear();
    assert!(stage.window.is_visible());
}
