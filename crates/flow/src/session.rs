//! One file, from the first click to the end. Events go in, acts come out. No clock, no thread, no window: so every way can be played in a test.

use std::mem;
use std::path::{Path, PathBuf};

use crate::folder::Place;
use crate::home::Home;
use crate::names::name_of;
use crate::opening::{self, Opened, Opening};
use crate::page::{Page, Tick};
use crate::pages;
use crate::start::{Next, Start};
use crate::texts::Words;
use crate::work::{Step, Work};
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
    /// Since this turn every page had the name of the one that stands there now, and so the search box is the same too.
    same_since: u32,
    /// Where the window stands, as far as we know.
    place: Option<Place>,
    /// The program was started without a CSV. So it goes back to its first window when one cannot be opened.
    has_start: bool,
}

enum Stage {
    /// Nothing has happened yet, and there is no window. Also for the moment in which an event takes the stage apart.
    New,
    /// No CSV is open.
    Start(Start),
    /// One is on its way into Excel, and the person has to say something before.
    Opening(Box<Opening>),
    /// One is open.
    Work(Box<Work>),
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
            same_since: 0,
            place: settings.place,
            has_start: false,
            world,
        }
    }

    /// The first window, when no file was given.
    pub fn start(&mut self) -> Vec<Act> {
        let mut acts = self.begin();
        acts.extend(self.back_to_start());
        acts
    }

    /// The first call when a file was given: `Event::Open`.
    pub fn on(&mut self, event: Event) -> Vec<Act> {
        if !self.is_possible(&event) {
            return vec![];
        }
        let busy = self.busy(&event);
        let was_busy = busy.is_some();
        if let Some(busy) = busy {
            self.set(busy); // whether it was shown or not, now each page that follows is another one
        }
        match event {
            Event::Moved(place) => {
                self.place = Some(place);
                vec![]
            }
            Event::Language(lang) if lang != self.w.0 => {
                self.w = Words(lang);
                let mut acts = vec![Act::Language(lang)];
                acts.extend(self.hand_on(&event, was_busy));
                acts
            }
            event => self.hand_on(&event, was_busy),
        }
    }

    fn hand_on(&mut self, event: &Event, was_busy: bool) -> Vec<Act> {
        match (mem::replace(&mut self.stage, Stage::New), event) {
            (Stage::New, Event::Open(csv)) => {
                let mut acts = self.begin();
                acts.extend(self.open(csv));
                acts
            }
            (Stage::New, _) => vec![],
            (Stage::Start(mut start), event) => {
                let next = start.on(&self.world, self.w, event);
                self.stage = Stage::Start(start);
                match next {
                    Next::Open(csv) => self.open(&csv),
                    Next::Do(Act::End(code)) => self.end(code),
                    Next::Do(act) => self.show_and(vec![act]),
                    Next::Nothing => self.show_and(vec![]),
                }
            }
            (Stage::Opening(opening), event) => {
                let opened = opening.on(&self.world, self.w, event);
                self.has_opened(opened)
            }
            (Stage::Work(mut work), event) => {
                let step = work.on(&self.world, self.w, event);
                self.stage = Stage::Work(work);
                match step {
                    // the page of `busy` must not stay
                    Step::Quiet if was_busy => self.show_and(vec![]),
                    Step::Quiet => vec![],
                    Step::Show(acts) => self.show_and(acts),
                    Step::Left => {
                        let mut acts = vec![Act::Forget];
                        acts.extend(self.leave());
                        acts
                    }
                    Step::End(code) => self.end(code),
                }
            }
        }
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
            (Stage::Work(work), event) => work.busy(self.w, &self.page, event),
            (Stage::Opening(opening), event) => opening.busy(self.w, &self.page, event),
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
            // Whoever types is faster than a long list. Each letter brings the whole text, so nothing gets mixed up
            Event::Search(turn, _) => {
                let is_this_box = (self.same_since..=page.turn).contains(turn);
                is_this_box && list.is_some_and(|list| list.search.is_some())
            }
            Event::Select(turn, line) => {
                *turn == page.turn && list.is_some_and(|list| *line < list.rows.len())
            }
            Event::Choose(turn, line) => *turn == page.turn && *line < page.choices.len(),
            Event::Language(_) => page.language.is_some(),
            // one window has one CSV
            Event::Open(_) => matches!(self.stage, Stage::New | Stage::Start(_)),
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

    fn show_and(&mut self, acts: Vec<Act>) -> Vec<Act> {
        self.show_what_is_so().into_iter().chain(acts).collect()
    }

    fn show_what_is_so(&mut self) -> Option<Act> {
        let page = match &self.stage {
            Stage::Start(start) => start.page(&self.world, self.w),
            Stage::Opening(opening) => opening.page(&self.world, self.w),
            Stage::Work(work) => work.page(&self.world, self.w),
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
        self.set(Page {
            turn: turn + u32::from(is_new),
            ..page
        });
        Some(Act::Show(Box::new(self.page.clone())))
    }

    fn set(&mut self, page: Page) {
        if page.name != self.page.name {
            self.same_since = page.turn;
        }
        self.page = page;
    }

    // ---- a CSV

    fn open(&mut self, csv: &Path) -> Vec<Act> {
        let opened = opening::open(&self.world, self.w, csv);
        self.has_opened(opened)
    }

    fn has_opened(&mut self, opened: Opened) -> Vec<Act> {
        match opened {
            Opened::Work(work, acts) => {
                self.stage = Stage::Work(work);
                self.show_and(acts)
            }
            Opened::Asks(opening, acts) => {
                self.stage = Stage::Opening(opening);
                self.show_and(acts)
            }
            Opened::Elsewhere(csv) if self.has_start => {
                let mut acts = self.back_to_start();
                acts.push(Act::GoTo(csv));
                acts
            }
            Opened::Elsewhere(csv) => {
                let mut acts = vec![Act::GoTo(csv)];
                acts.extend(self.end(0));
                acts
            }
            Opened::Left => self.leave(),
        }
    }

    /// No CSV was opened. She may have picked the wrong one, and then the first window is still of use.
    fn leave(&mut self) -> Vec<Act> {
        match self.has_start {
            true => self.back_to_start(),
            false => self.end(2),
        }
    }

    fn back_to_start(&mut self) -> Vec<Act> {
        self.has_start = true;
        self.stage = Stage::Start(Start::new(&self.world, self.w));
        self.show_and(vec![])
    }
}

/// The two differ only in what the person has marked: a line, a box, a version, or in a text that finds the same lines. So a press that is on its way means the
/// same on both.
fn is_only_marked(before: &Page, now: &Page) -> bool {
    let unmarked = |page: &Page| {
        let mut page = page.clone();
        page.chosen = 0;
        page.tick = page.tick.map(|tick| Tick { on: false, ..tick });
        if let Some(list) = &mut page.list {
            list.selected = None;
            list.searched.clear();
        }
        for button in &mut page.buttons {
            button.enabled = true; // not every button can be pressed for every line
        }
        page
    };
    unmarked(before) == unmarked(now)
}
