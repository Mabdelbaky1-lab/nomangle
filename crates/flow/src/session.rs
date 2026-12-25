//! One file, from the first click to the end. Events go in, acts come out. No clock, no thread, no window: so every way can be played in a test.

use std::path::{Path, PathBuf};

use crate::folder::Place;
use crate::home::Home;
use crate::names::name_of;
use crate::page::{Page, Tick};
use crate::pages;
use crate::start::{Next, Start};
use crate::texts::Words;
use crate::world::{Lang, World};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// A CSV was chosen, dropped, or given by "Open with".
    Open(PathBuf),
    /// The window: a button, an answer or a link, by its number in `page::id`.
    ///
    /// The first number of these five is the `turn` of the page on which it happened. When another page stands there now, nothing is done:
    /// Excel may have saved in between, or the next question may stand there, and the person has not seen what would be written.
    Press(u32, u16),
    Tick(u32, bool),
    Search(u32, String),
    /// The selected line of the list.
    Select(u32, usize),
    /// One of `Page::choices`.
    Choose(u32, usize),
    Language(Lang),
    /// The workbook has other bytes than before. Comes at most once for each save, and only when the file is whole (`Refused::try_again` of the
    /// core says when it is not). Not whole for ten seconds: it comes as it is, so the window can say it.
    Saved(Vec<u8>),
    /// Nobody has the workbook open any more.
    Closed,
    /// Every two seconds, and when the window comes to the front: is the CSV still ours?
    Look,
    /// Windows could not start a program for the workbook.
    NotOpened(i32),
    /// The program for the workbook has not answered for ten seconds.
    NoAnswer,
    /// The person has moved the window or changed its size.
    Moved(Place),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Show(Box<Page>),
    /// Above the other windows, with a sound, without taking the keyboard.
    Appear,
    OpenInExcel(PathBuf),
    /// Look at this file from now on, until `Forget`.
    Watch(PathBuf),
    Forget,
    PickFile,
    /// Another window of ours has this CSV already: that one comes to the front, and the workbook with it.
    GoTo(PathBuf),
    ShowInFolder(PathBuf),
    ShowFolder(PathBuf),
    /// Opens a file of ours as a double click would: `licences.txt`.
    OpenText(PathBuf),
    Copy(String),
    /// The window speaks this language from now on and begins at its side. Always the first act of a session.
    Language(Lang),
    /// The window goes to the place where the person had it last time. Without this act it chooses one.
    MoveTo(Place),
    /// The keyboard goes back to the program that had it before the person clicked here. Our window stays above it.
    BackToExcel,
    Minimise,
    /// The window goes away and the program ends with this number: 0 done, 1 wrong command, 2 nothing touched, 3 unexpected, 4 changes not written.
    End(i32),
}

pub struct Session<W: World> {
    pub world: W,
    w: Words,
    stage: Stage,
    /// The last one that was shown, or that of `busy`, which is shown only when the work takes long.
    page: Page,
    /// Where the window stands, as far as we know.
    place: Option<Place>,
}

enum Stage {
    /// Nothing has happened yet, and there is no window.
    New,
    /// No CSV is open.
    Start(Start),
}

impl<W: World> Session<W> {
    /// `lang`: what stands behind `--lang`, for this one start.
    pub fn new(world: W, lang: Option<Lang>) -> Session<W> {
        let settings = Home(&world).settings();
        let lang = lang.or(settings.language);
        Session {
            w: Words(lang.unwrap_or_else(|| world.language())),
            stage: Stage::New,
            page: Page::default(),
            place: settings.place,
            world,
        }
    }

    /// The first window, when no file was given.
    pub fn start(&mut self) -> Vec<Act> {
        let mut acts = self.begin();
        let start = Start::new(&self.world, self.w);
        acts.extend(self.show(start.page(&self.world, self.w)));
        self.stage = Stage::Start(start);
        acts
    }

    /// The first call when a file was given: `Event::Open`.
    pub fn on(&mut self, event: Event) -> Vec<Act> {
        if !self.is_possible(&event) {
            return vec![];
        }
        if let Some(busy) = self.busy(&event) {
            self.page = busy; // whether it was shown or not, now each page that follows is another one
        }
        let mut acts = vec![];
        match event {
            Event::Moved(place) => self.place = Some(place),
            Event::Language(lang) if lang != self.w.0 => {
                self.w = Words(lang);
                acts.push(Act::Language(lang));
            }
            _ => {}
        }
        let next = match (&mut self.stage, &event) {
            (Stage::Start(start), event) => start.on(&self.world, self.w, event),
            (Stage::New, Event::Open(csv)) => {
                acts.extend(self.begin());
                Next::Open(csv.clone())
            }
            (Stage::New, _) => return acts,
        };
        acts.extend(match next {
            Next::Open(csv) => self.open(&csv),
            Next::Do(Act::End(code)) => self.end(code),
            Next::Do(act) => self.show_what_is_so().into_iter().chain([act]).collect(),
            Next::Nothing => self.show_what_is_so().into_iter().collect(),
        });
        acts
    }

    /// What the window shows when this event needs longer than one second. Asked before `on`, which may take half a minute.
    ///
    /// Behind such an event `on` shows a page in any case, or it ends: else this one would stay. And its turn is its own, so no click on it counts for the
    /// page before or behind it.
    pub fn busy(&self, event: &Event) -> Option<Page> {
        if !self.is_possible(event) {
            return None;
        }
        let page = match (&self.stage, event) {
            (_, Event::Open(csv)) => Some(pages::opening(self.w, &name_of(csv), false)),
            (Stage::Start(start), event) => start.busy(self.w, &self.page, event),
            (Stage::New, _) => None,
        };
        let turn = self.page.turn + 1;
        page.map(|page| Page { turn, ..page })
    }

    /// What the window shows now.
    pub fn page(&self) -> Page {
        self.page.clone()
    }

    /// Only what the page that stands there now offers. An event of an older page comes too late: see `Event`.
    fn is_possible(&self, event: &Event) -> bool {
        let page = &self.page;
        let list = page.list.as_ref();
        match event {
            Event::Press(turn, id) => *turn == page.turn && page.offers(*id),
            Event::Tick(turn, _) => *turn == page.turn && page.tick.is_some(),
            Event::Search(turn, _) => {
                *turn == page.turn && list.is_some_and(|list| list.search.is_some())
            }
            Event::Select(turn, line) => {
                *turn == page.turn && list.is_some_and(|list| *line < list.rows.len())
            }
            Event::Choose(turn, line) => *turn == page.turn && *line < page.choices.len(),
            Event::Language(_) => page.language.is_some(),
            _ => true,
        }
    }

    // ---- the first act and the last one

    /// Before the first window: its side and its place. And what broke off the last time comes to its end, whatever is opened today.
    fn begin(&self) -> Vec<Act> {
        Home(&self.world).finish_writings();
        let place = self.place.map(Act::MoveTo);
        [Act::Language(self.w.0)].into_iter().chain(place).collect()
    }

    fn end(&self, code: i32) -> Vec<Act> {
        let is_removed = matches!(&self.stage, Stage::Start(start) if start.is_removed());
        let home = Home(&self.world);
        // a window that was moved is no reason for a folder of ours
        if !is_removed && home.is_there() {
            // without this line the window chooses its place the next time
            let _ = home.change_settings(|settings| settings.place = self.place);
        }
        vec![Act::End(code)]
    }

    // ---- the window

    fn show_what_is_so(&mut self) -> Option<Act> {
        let page = match &self.stage {
            Stage::Start(start) => start.page(&self.world, self.w),
            Stage::New => return None,
        };
        self.show(page)
    }

    /// `None`: this page stands there already.
    fn show(&mut self, page: Page) -> Option<Act> {
        let turn = self.page.turn;
        let page = Page { turn, ..page };
        if page == self.page {
            return None;
        }
        let is_new = !is_only_marked(&self.page, &page);
        self.page = Page {
            turn: turn + u32::from(is_new),
            ..page
        };
        Some(Act::Show(Box::new(self.page.clone())))
    }

    // ---- a CSV

    fn open(&mut self, csv: &Path) -> Vec<Act> {
        todo!("the work on {}: package 2, step 5", csv.display())
    }
}

/// The two differ only in what the person has marked: a line, a box, a version. So a press that is on its way means the same on both.
fn is_only_marked(before: &Page, now: &Page) -> bool {
    let unmarked = |page: &Page| {
        let mut page = page.clone();
        page.chosen = 0;
        page.tick = page.tick.map(|tick| Tick { on: false, ..tick });
        if let Some(list) = &mut page.list {
            list.selected = None;
        }
        for button in &mut page.buttons {
            button.enabled = true; // not every button can be pressed for every line
        }
        page
    };
    unmarked(before) == unmarked(now)
}
