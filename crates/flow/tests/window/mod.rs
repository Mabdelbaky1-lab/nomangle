//! Our window without Windows. It shows the last page, a person presses only what stands on it, and every act is kept.
//!
//! It looks at everything that a session says: each page is complete, no page comes twice, none stays only because the work is over, and nothing comes behind
//! the end.
#![allow(dead_code)] // every test file uses other parts of it

use std::path::Path;

use nomangle_flow::page::{Page, id};
use nomangle_flow::session::{Act, Event, Session};
use nomangle_flow::texts::unframed;
use nomangle_flow::world::Lang;

use crate::checks;
use crate::fake::{Pc, Program};

pub struct Window {
    pub session: Session<Program>,
    pub page: Page,
    pub lang: Option<Lang>,
    /// What the last event has brought, besides a page and a language.
    pub acts: Vec<Act>,
    /// The number with which the program has ended.
    pub end: Option<i32>,
}

impl Window {
    /// A double click on the program.
    pub fn start(pc: &Pc) -> Window {
        Window::start_with(pc, None)
    }

    /// `wish`: what stands behind `--lang`.
    pub fn start_with(pc: &Pc, wish: Option<Lang>) -> Window {
        Window::of(pc.start(), wish)
    }

    pub fn of(world: Program, wish: Option<Lang>) -> Window {
        let mut window = Window::new(world, wish);
        let acts = window.session.start();
        window.begin(acts);
        window
    }

    /// A double click on this CSV, or "Open with". Then it is the first thing that the session hears.
    pub fn open(world: Program, csv: impl AsRef<Path>, wish: Option<Lang>) -> Window {
        let mut window = Window::new(world, wish);
        let event = Event::Open(csv.as_ref().into());
        let busy = window.session.busy(&event).expect("it can take long");
        let acts = window.session.on(event);
        window.begin(acts);
        window.comes_behind(&busy, 0);
        window
    }

    fn new(world: Program, wish: Option<Lang>) -> Window {
        Window {
            session: Session::new(world, wish),
            page: Page::default(),
            lang: None,
            acts: vec![],
            end: None,
        }
    }

    fn begin(&mut self, acts: Vec<Act>) {
        let is_right = matches!(acts.first(), Some(Act::Language(_)));
        assert!(is_right, "a window has to know its side first: {acts:?}");
        self.take(acts);
    }

    pub fn on(&mut self, event: Event) {
        assert_eq!(self.end, None, "nobody is there any more to hear {event:?}");
        let busy = self.session.busy(&event);
        let before = self.page.turn;
        let acts = self.session.on(event);
        self.take(acts);
        if let Some(busy) = busy {
            self.comes_behind(&busy, before);
        }
    }

    /// Work that lasts longer than a second has this page. It stands there until another one comes, there is nothing to press on it, and the X counts for no
    /// other one.
    fn comes_behind(&self, busy: &Page, before: u32) {
        checks::check(busy.name, busy);
        let mut buttons = busy.buttons.iter().chain(&busy.foot);
        let something = buttons.find(|button| button.enabled);
        assert_eq!(something, None, "{}", busy.name);
        assert!(busy.turn > before, "{} has the old turn", busy.name);
        if self.end.is_none() {
            assert!(self.page.turn > busy.turn, "{} stays for ever", busy.name);
        }
    }

    fn take(&mut self, acts: Vec<Act>) {
        self.acts.clear();
        for act in acts {
            assert_eq!(self.end, None, "{act:?} comes behind the end");
            match act {
                Act::Show(page) => self.show(*page),
                Act::Language(lang) => {
                    let before = self.lang.replace(lang);
                    assert_ne!(before, self.lang, "the window turns round for nothing");
                }
                Act::End(code) => self.end = Some(code),
                act => self.acts.push(act),
            }
        }
        if self.end.is_none() {
            assert_eq!(self.session.page(), self.page);
        }
    }

    fn show(&mut self, page: Page) {
        checks::check(page.name, &page);
        assert_ne!(page, self.page, "the same page once more");
        let old = &self.page;
        if page.turn == old.turn {
            // a press that is on its way already must mean the same on both of them
            let meaning = |page: &Page| (page.name, page.headline.clone(), page.answers.clone());
            assert_eq!(meaning(&page), meaning(old));
            let rows = |page: &Page| page.list.as_ref().map(|list| list.rows.clone());
            assert_eq!(rows(&page), rows(old));
            assert_eq!(page.choices, old.choices);
        }
        self.page = page;
    }

    // ---- what a person does

    pub fn press(&mut self, id: u16) {
        assert!(self.has(id), "nobody can press {id} in {}", self.page.name);
        self.on(Event::Press(self.page.turn, id));
    }

    /// The X, or Esc.
    pub fn close(&mut self) {
        self.on(Event::Press(self.page.turn, self.page.close));
    }

    /// A click on the box: it is the other way round then.
    pub fn tick(&mut self) {
        let is_on = self.page.tick.as_ref().expect("a box").on;
        self.on(Event::Tick(self.page.turn, !is_on));
    }

    pub fn select(&mut self, line: usize) {
        self.on(Event::Select(self.page.turn, line));
    }

    pub fn choose(&mut self, line: usize) {
        self.on(Event::Choose(self.page.turn, line));
    }

    // ---- what a person sees

    /// It stands in the window and is not grey.
    pub fn has(&self, id: u16) -> bool {
        self.controls().contains(&id)
    }

    /// Everything that can be pressed.
    pub fn controls(&self) -> Vec<u16> {
        let page = &self.page;
        let buttons = page.buttons.iter().chain(&page.foot);
        let buttons = buttons.filter(|button| button.enabled);
        let links = page.lines.iter().chain(&page.small);
        let links = links.filter_map(|line| line.link.as_ref());
        let list = page.list.as_ref().map(|_| id::LIST);
        let answers = page.answers.iter().map(|answer| answer.id);
        let all = buttons.map(|button| button.id).chain(answers);
        all.chain(links.map(|(id, _)| *id)).chain(list).collect()
    }

    pub fn headline(&self) -> String {
        unframed(&self.page.headline)
    }

    /// The sentences below the headline.
    pub fn lines(&self) -> Vec<String> {
        let lines = self.page.lines.iter();
        lines.map(|line| unframed(&line.text)).collect()
    }

    pub fn is_ticked(&self) -> Option<bool> {
        self.page.tick.as_ref().map(|tick| tick.on)
    }

    /// The lines of the list, each cell as it is drawn.
    pub fn rows(&self) -> Vec<Vec<&str>> {
        let rows = self.page.list.iter().flat_map(|list| &list.rows);
        rows.map(|row| row.cells.iter().map(|cell| &*cell.text).collect())
            .collect()
    }
}
