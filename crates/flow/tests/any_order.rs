//! Any events in any order, also those that come too late, while a person works in Excel and other programs and the power do what they want.
//!
//! Whatever happens: a CSV is another one only when the person has agreed to it, and then it holds what the list has said and what she has typed, and nothing
//! else. What was written over lies in a copy. And no window goes in silence while something of hers is not in the file.
//!
//! `ROUNDS=20000 SEED=1 cargo test --release --test any_order` plays more of them. One seed is the same play on every PC.

mod checks;
mod fake;
mod office;
mod person;
mod real;
mod window;
mod work;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::env;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use nomangle_flow::folder::{Card, Place};
use nomangle_flow::home::Home;
use nomangle_flow::page::{List, Page, id};
use nomangle_flow::session::{Act, Event};
use nomangle_flow::texts::Words;
use nomangle_flow::world::{Lang, Trouble};

use fake::{Break, DOCUMENTS, EXCEL, HOME, Hold, Pc, Program};
use office::Office;
use person::{Sheet, shop};
use real::common::{self, Dice};
use window::Window;
use work::{CSV, everything, is_somewhere};

/// The same name in another folder.
const NORTH: &str = "C:/Users/Sara/Documents/north/products.csv";
/// It does not say its alphabet.
const STAFF: &str = "C:/Users/Sara/Documents/staff.csv";
/// A quotation mark in it is never closed.
const ORDERS: &str = "C:/Users/Sara/Documents/orders.csv";
const NOWHERE: &str = "C:/Users/Sara/Documents/nowhere.csv";

/// So much is done in one window before its program is ended by force.
const EVENTS: usize = 40;

/// So many rounds are played with every run of the tests.
const USUAL: u64 = 200;

/// A play that never comes to a window proves nothing about it.
const WINDOWS: [&str; 28] = [
    "again",
    "alphabet",
    "ask",
    "back",
    "cannot-locked",
    "cannot-quote",
    "cannot-rows",
    "changed-3",
    "check-after",
    "close-early",
    "close-unwritten",
    "conflict",
    "damage",
    "first",
    "forget",
    "home",
    "lost",
    "opening",
    "pc",
    "remove",
    "removed",
    "same",
    "sorted",
    "unclear",
    "undo",
    "undone",
    "waiting",
    "written",
];

/// The files below the documents, with what stands in them.
type Csvs = BTreeMap<String, Vec<u8>>;

struct Play {
    pc: Pc,
    dice: Dice,
    /// The time of the clock, in minutes after 11:00.
    minutes: usize,
    /// A number for everything that needs a name of its own.
    count: usize,
    /// The workbook that Excel has open, and what she sees there. `None`: a file with other columns, and she only looks at it.
    excel: Option<(PathBuf, Option<Sheet>)>,
    /// What stands in every workbook that she has saved.
    saved: HashMap<Vec<u8>, Sheet>,
    window: Known,
    /// The CSVs that may be written without a question: she has put the mark there, or has seen it.
    always: BTreeSet<PathBuf>,
    /// She has asked for the new order once.
    has_ordered: bool,
    /// She has deleted what we know about a CSV.
    has_deleted: bool,
    /// What stood in the CSVs when our program was the next to do something, and what it was asked to do then.
    before: Csvs,
    asked: Option<(Page, Event)>,
    /// What other programs have written into a CSV since then, and before.
    foreign: Foreign,
    foreign_before: BTreeSet<Vec<u8>>,
    /// Everything that has ever stood in a CSV.
    ever: BTreeSet<Vec<u8>>,
    /// What has happened, to be read when something is wrong.
    story: Vec<String>,
    /// The names of all pages that were shown.
    seen: BTreeSet<&'static str>,
}

type Foreign = Rc<RefCell<BTreeSet<Vec<u8>>>>;

/// What the program for Windows knows about the file that its window has open.
#[derive(Default)]
struct Known {
    /// Excel was asked for this workbook and has not opened it yet.
    starts: Option<PathBuf>,
    /// The workbook that Windows is asked to look at, and its bytes as they were told last.
    watched: Option<(PathBuf, Vec<u8>)>,
    /// What our program can have read there. She may save again and again before it hears of it.
    read: HashSet<Vec<u8>>,
    /// What has stood in the CSV itself. Her answer "Keep" means one of these, also when somebody else writes the CSV before she presses "Write".
    had: HashSet<Vec<u8>>,
    /// What stood in the CSV when our program was the next to do something, and before the writing that has gone wrong.
    stood: Option<Vec<u8>>,
    from_before: Option<Vec<u8>>,
    is_closed: bool,
    /// She has taken something back, and since then she has not saved.
    is_back: bool,
}

/// Two files with the same name, and one of them was written four times already. And the workbook as she has left it.
fn some_days_later() -> (Pc, Sheet) {
    let pc = Pc::new();
    pc.write(CSV, shop(8));
    pc.write(NORTH, shop(5));
    pc.write(STAFF, b"name;team\r\n\xd3\xe3\xed\xd1;7\r\n");
    pc.write(ORDERS, "no,name\r\n1,\"Clay cup\r\n2,Tray\r\n");
    let mut sheet = Sheet::of(shop(8).as_bytes()).unwrap();
    let mut office = Office::open(&pc, CSV);
    for (minute, new) in [(35, "3.5"), (40, "4.5"), (45, "5.5"), (50, "6.5")] {
        pc.clock(&format!("2026-12-25T14:{minute}:00"));
        sheet.costs(1, new);
        office.saves(sheet.workbook());
        office.writes();
    }
    office.closes_excel();
    pc.clock("2026-12-26T10:00:00");
    (pc, sheet)
}

impl Play {
    fn new(number: u64, (start, sheet): &(Pc, Sheet)) -> Play {
        let mut dice = Dice(number);
        let pc = match dice.below(4) {
            0 => Pc::new(),
            _ => start.copy(),
        };
        for name in [CSV, NORTH, STAFF, ORDERS] {
            pc.write(name, start.read(name).unwrap());
        }
        let ever = everything(&pc).into_values().collect(); // the kept versions too
        Play {
            pc,
            dice,
            minutes: 0,
            count: 0,
            excel: None,
            saved: HashMap::from([(sheet.workbook(), sheet.clone())]),
            window: Known::default(),
            always: BTreeSet::new(),
            has_ordered: false,
            has_deleted: false,
            before: Csvs::new(),
            asked: None,
            foreign: Foreign::default(),
            foreign_before: BTreeSet::new(),
            ever,
            story: vec![],
            seen: BTreeSet::new(),
        }
    }

    fn one_of<T: Clone>(&mut self, all: &[T]) -> Option<T> {
        let at = self.dice.below(all.len().max(1));
        all.get(at).cloned()
    }

    fn csvs(&self) -> Csvs {
        let names = self.pc.list(DOCUMENTS).into_iter();
        let read = |name: String| {
            let data = self.pc.read(Path::new(DOCUMENTS).join(&name));
            (name, data.unwrap())
        };
        let names = names.filter(|name| name.ends_with(".csv"));
        names.map(read).collect()
    }

    /// The CSV that our window has open.
    fn its_csv(&self) -> Option<PathBuf> {
        let (workbook, _) = self.window.watched.as_ref()?;
        self.card_of(workbook).map(|(_, card)| card.csv)
    }

    /// The folder and the card of the CSV to which this workbook belongs. When a break came just then, two of them name it, and the later one has it.
    fn card_of(&self, workbook: &Path) -> Option<(PathBuf, Card)> {
        let files = Path::new(HOME).join("files");
        let names = self.pc.list(&files).into_iter();
        let cards = names.filter_map(|name| {
            let folder = files.join(name.strip_suffix("/file.json")?);
            let data = self.pc.read(folder.join("file.json"))?;
            let card: Card = serde_json::from_slice(&data).ok()?;
            let its = card.workbook.as_ref()?;
            let is_it = Path::new(HOME).join(&its.name) == workbook;
            is_it.then_some((its.turn, folder, card))
        });
        let last = cards.max_by_key(|(turn, ..)| *turn);
        last.map(|(_, folder, card)| (folder, card))
    }

    /// Three times our program is started, and it ends or is cut off.
    fn whole_day(&mut self) {
        let pc = self.pc.clone();
        for _ in 0..3 {
            let is_whole = pc.run(|world| self.one_program(world)).is_some();
            self.judge(None);
            if !is_whole || self.dice.below(3) == 0 {
                self.story.push("the PC is switched on".into());
                pc.switch_on();
                self.excel = None;
            }
        }
        self.next_morning();
    }

    /// Nobody holds a file any more. What broke off comes to its end with the first start, and what lies beside a CSV goes when it is opened.
    fn next_morning(&mut self) {
        let pc = self.pc.clone();
        pc.switch_on();
        pc.unguard();
        self.story.push("the next morning".into());
        self.ask(Page::default(), Event::Look);
        let start = Window::start(&pc);
        self.judge(Some(&start));
        assert!(["first", "home"].contains(&start.page.name));
        let csvs = self.csvs();
        for name in ["products.csv", "north/products.csv"] {
            assert!(csvs.contains_key(name), "{name} has not come back");
        }
        for name in csvs.into_keys() {
            self.window = Known::default();
            self.ask(Page::default(), Event::Open(name.clone().into()));
            let window = Window::open(pc.start(), Path::new(DOCUMENTS).join(name), None);
            self.judge(Some(&window));
        }
        let mut names = pc.list(DOCUMENTS).into_iter();
        let ours = names.find(|name| !name.ends_with(".csv"));
        let is_clean = ours.is_none() || self.has_deleted;
        assert!(is_clean, "{ours:?} has stayed beside a CSV, and we know it");
    }

    fn one_program(&mut self, world: Program) {
        self.window = Known::default();
        let lang = self.one_of(&[None, None, Some(Lang::En), Some(Lang::Ar)]);
        let csv = self.one_of(&[None, Some(CSV), Some(CSV), Some(CSV), Some(NORTH)]);
        let (lang, csv) = (lang.flatten(), csv.flatten());
        self.story.push(format!("a start: {csv:?}, {lang:?}"));
        self.ask(Page::default(), Event::Open(csv.unwrap_or_default().into()));
        let mut window = match csv {
            None => Window::of(world, lang),
            Some(csv) => Window::open(world, csv, lang),
        };
        self.judge(Some(&window));
        for _ in 0..EVENTS {
            if window.end.is_some() {
                return;
            }
            if self.dice.below(5) == 0 {
                self.somebody_else(&window);
            }
            if self.dice.below(3) == 0 {
                self.she_works();
            }
            if let Some(event) = self.next_event(&window) {
                self.one_event(&mut window, event);
            }
        }
    }

    fn ask(&mut self, page: Page, event: Event) {
        self.before = self.csvs();
        self.ever.extend(self.before.values().cloned());
        self.foreign_before.append(&mut self.foreign.borrow_mut());
        let watched = self.window.watched.as_ref();
        let workbook = match &event {
            Event::Saved(data) => Some(data.clone()),
            _ => watched.and_then(|(path, _)| self.pc.read(path)),
        };
        self.window.read.extend(workbook);
        let csv = self.its_csv().and_then(|csv| self.pc.read(csv));
        self.window.had.extend(csv.clone());
        self.window.stood = csv;
        self.asked = Some((page, event));
    }

    fn one_event(&mut self, window: &mut Window, event: Event) {
        let page = window.page.clone();
        self.story.push(told(&page, &event));
        let is_late = turn_of(&event).is_some_and(|turn| turn != page.turn);
        self.has_ordered |= event == Event::Press(page.turn, id::ORDER);
        let deletes = [("forget", id::ANSWER), ("remove", id::MAIN)];
        let deletes = deletes.map(|(name, id)| (name, Event::Press(page.turn, id)));
        self.has_deleted |= deletes.contains(&(page.name, event.clone()));
        if event == Event::Tick(page.turn, true) {
            // this counts, also when the power goes before the window can show it
            self.always.extend(self.box_on(&page).map(|(csv, _)| csv));
        }
        let is_busy = window.session.busy(&event).is_some();
        self.ask(page.clone(), event);
        window.on(self.asked.clone().unwrap().1);

        let now = self.csvs();
        let is_as_before = now == self.before;
        let has_come_home = now.len() > self.before.len();
        let is_said = is_as_before || is_busy || has_come_home;
        assert!(is_said, "a CSV is another one, and no window has said so");
        if is_late {
            assert!(is_as_before && !is_busy && window.acts.is_empty());
            assert_eq!((&window.page, window.end), (&page, None));
        }
        self.judge(Some(window));
    }
}

// ---- what our program must be

impl Play {
    /// Whatever has happened, and wherever it broke off. `window`: the one that stands there after the event.
    fn judge(&mut self, window: Option<&Window>) {
        let now = self.csvs();
        let its = self.its_csv();
        let is_said = window.is_some_and(|window| window.page.name == "written");
        for name in self.before.keys().chain(now.keys()) {
            let (old, new) = (self.before.get(name), now.get(name));
            if old == new {
                continue;
            }
            let is_its = its == Some(Path::new(DOCUMENTS).join(name));
            let is_foreign = new.is_some_and(|new| self.foreign.borrow().contains(new));
            if is_foreign && !is_its {
                continue; // that file is nothing to us
            }
            assert!(!is_foreign || !is_said, "{name} is not what was written");
            let is_kept = old.is_none_or(|old| is_somewhere(&self.pc, old));
            assert!(is_kept, "{name} is gone, and there is no copy of it");
            if let Some(new) = new.filter(|_| !is_foreign) {
                let agreed = self.is_agreed(old, new);
                agreed.unwrap_or_else(|why| panic!("{name} is another one: {why}"));
            }
        }
        if let Some(window) = window {
            self.the_right_one_comes_back(window);
        }
        self.ever.extend(now.values().cloned());
        self.before = now;
        self.asked = None;
        if let Some(window) = window {
            self.seen.insert(window.page.name);
            self.follow(window);
            self.nothing_is_forgotten(window);
            self.nothing_is_claimed(window);
        }
    }

    /// Only these events may change a CSV, and each of them only in this way.
    fn is_agreed(&self, old: Option<&Vec<u8>>, new: &[u8]) -> Result<(), String> {
        let was_there = self.ever.contains(new);
        let (page, event) = self.asked.as_ref().ok_or("nobody has asked")?;
        let pressed = match event {
            Event::Press(_, id) => Some(*id),
            _ => None,
        };
        let is_always = self.its_csv().is_some_and(|csv| self.always.contains(&csv));
        let old = old.map_or(&[][..], |old| old);
        match (page.name, pressed) {
            ("undo" | "lost" | "check-after", Some(id::MAIN)) if was_there => Ok(()),
            // "Try again" stands in other windows too, and there it never writes
            ("close-unwritten" | "cannot-locked", Some(id::MAIN)) => self.is_typed(old, new),
            ("conflict" | "cannot-locked", Some(id::ANSWER)) => self.is_her_version(new),
            ("changed-3" | "changed-300" | "unclear" | "sorted" | "columns", Some(id::MAIN)) => {
                self.is_in_the_list(old, new, page)?;
                self.is_typed(old, new)
            }
            _ if old.is_empty() && was_there => Ok(()), // it was lost, and it comes home
            _ if is_always => self.is_typed(old, new),
            (name, _) => Err(format!("nobody has agreed to it in {name}")),
        }
    }

    fn sheets(&self) -> impl Iterator<Item = &Sheet> {
        let read = self.window.read.iter();
        read.filter_map(|workbook| self.saved.get(workbook))
    }

    /// The CSV holds what she has typed, and nothing else.
    fn is_typed(&self, old: &[u8], new: &[u8]) -> Result<(), String> {
        let is_typed = self.sheets().any(|sheet| sheet.is_in(new, old));
        let why = || format!("she has not typed {}", String::from_utf8_lossy(new));
        is_typed.then_some(()).ok_or_else(why)
    }

    /// A second file has all of her work. What she wants to keep was never in that file, but in the CSV when she was asked.
    fn is_her_version(&self, new: &[u8]) -> Result<(), String> {
        let had = self.window.had.iter();
        let mut typed = had.map(|old| self.is_typed(old, new));
        typed.find(Result::is_ok).unwrap_or(self.is_typed(&[], new))
    }

    /// The old CSV with every line of the list is the new one. So nothing was written that she could not see.
    fn is_in_the_list(&self, old: &[u8], new: &[u8], page: &Page) -> Result<(), String> {
        let only_the_order = List::default();
        let list = page.list.as_ref().unwrap_or(&only_the_order);
        let mut why = "nobody has saved".to_owned();
        for sheet in self.sheets() {
            match sheet.is_as_listed(old, new, list, self.has_ordered) {
                Ok(()) => return Ok(()),
                Err(other) => why = format!("{other}\n{}", list.copied()),
            }
        }
        Err(why)
    }

    /// "Bring back the version from before" means what stood in the CSV before the writing that has gone wrong, however often she has to press it.
    fn the_right_one_comes_back(&mut self, window: &Window) {
        let is_rescue = |page: &Page| ["lost", "check-after"].contains(&page.name);
        let was_rescue = (self.asked.as_ref()).is_some_and(|(page, _)| is_rescue(page));
        let Some(csv) = self.its_csv() else { return };
        match (was_rescue, is_rescue(&window.page)) {
            (false, true) => self.window.from_before = self.window.stood.clone(),
            (true, false) if window.end.is_none() => {
                let is_back = self.pc.read(csv) == self.window.from_before;
                assert!(is_back, "it is not the version from before");
            }
            _ => {}
        }
    }

    /// The window has gone with "done". So everything that she has saved stands in the CSV, unless she has taken it back or somebody else was there.
    fn nothing_is_forgotten(&self, window: &Window) {
        let Some((path, _)) = &self.window.watched else {
            return;
        };
        let is_open = self.excel.as_ref().is_some_and(|(open, _)| open == path);
        if window.end != Some(0) || is_open || self.window.is_back {
            return;
        }
        let sheet = self.pc.read(path).and_then(|book| self.saved.get(&book));
        let csv = self.its_csv().and_then(|csv| self.pc.read(csv));
        if let (Some(sheet), Some(csv)) = (sheet, csv) {
            let is_there = sheet.is_in(&csv, &csv) || self.foreign_before.contains(&csv);
            assert!(is_there, "it goes, and nobody has said what is not written");
        }
    }

    /// While no CSV is open in our window, another one can have each of them.
    fn nothing_is_claimed(&self, window: &Window) {
        let is_start = ["first", "home"].contains(&window.page.name);
        if !is_start && window.end.is_none() {
            return;
        }
        for csv in [CSV, NORTH, STAFF, ORDERS] {
            let other = self.pc.start();
            let taken = Home(&other).take(Path::new(csv));
            assert!(!matches!(taken, Ok(None)), "nobody has given {csv} back");
        }
    }
}

// ---- what happens

impl Play {
    /// What the program for Windows does with the acts, and what she sees on the page.
    fn follow(&mut self, window: &Window) {
        for act in &window.acts {
            match act {
                Act::OpenInExcel(path) => self.window.starts = Some(path.clone()),
                Act::Watch(path) => {
                    let data = self.pc.read(path).unwrap_or_default();
                    self.window.read.insert(data.clone());
                    self.window.watched = Some((path.clone(), data));
                    self.window.is_closed = false;
                }
                Act::Forget => self.window.watched = None,
                _ => {}
            }
        }
        self.window.is_back |= window.page.name == "undone";
        self.sees_a_box(&window.page);
    }

    fn sees_a_box(&mut self, page: &Page) {
        match self.box_on(page) {
            Some((csv, true)) => drop(self.always.insert(csv)),
            Some((csv, false)) => drop(self.always.remove(&csv)),
            None => {}
        }
    }

    /// "Always write this file without asking" belongs to one CSV: the one of the window, or the chosen one on the start page. And is there a mark in it?
    fn box_on(&self, page: &Page) -> Option<(PathBuf, bool)> {
        let always = Lang::ALL.map(|lang| Words(lang).t("changed.always", &[]));
        let tick = page.tick.as_ref()?;
        if !always.contains(&tick.text) {
            return None;
        }
        let csv = match (page.name, &page.list) {
            ("home", Some(list)) => {
                let row = list.rows.get(list.selected?)?;
                row.cells[0].whole.clone()?.into()
            }
            _ => self.its_csv()?,
        };
        Some((csv, tick.on))
    }

    fn next_event(&mut self, window: &Window) -> Option<Event> {
        if let Some(event) = self.news_from_excel() {
            return Some(event);
        }
        let page = &window.page;
        let is_start = ["first", "home"].contains(&page.name);
        let turn = match self.dice.below(10) {
            0 => page.turn.wrapping_sub(1),
            _ => page.turn,
        };
        Some(match self.dice.below(24) {
            0..=4 if is_start => {
                let csv = self.one_of(&[CSV, CSV, NORTH, STAFF, ORDERS, NOWHERE])?;
                Event::Open(csv.into())
            }
            0..=8 => Event::Press(turn, self.one_of(&window.controls())?),
            9..=12 => Event::Press(turn, id::MAIN),
            13 => Event::Press(turn, page.close),
            14 => Event::Press(turn, self.dice.below(50) as u16),
            15 | 16 => Event::Tick(turn, self.dice.below(2) == 0),
            17 => Event::Select(turn, self.dice.below(8)),
            18 => Event::Choose(turn, self.dice.below(4)),
            19 | 20 => Event::Look,
            21 => Event::Language(self.one_of(&Lang::ALL)?),
            _ => self.rare_event(turn)?,
        })
    }

    fn rare_event(&mut self, turn: u32) -> Option<Event> {
        let place = Place {
            left: self.dice.below(100) as i32,
            top: 0,
            width: 800,
            height: 600,
        };
        self.one_of(&[
            Event::Moved(place),
            Event::Search(turn, "item".into()),
            Event::Saved(b"half a workbook".into()),
            Event::NoAnswer,
            Event::NotOpened(1155),
            Event::Open(CSV.into()),
        ])
    }

    /// Excel opens what it was asked to open, or not. Our window hears of every save, and only then of the end of Excel.
    fn news_from_excel(&mut self) -> Option<Event> {
        if let Some(path) = self.window.starts.clone() {
            match self.dice.below(8) {
                0 => return Some(Event::NotOpened(1155)),
                1 => return Some(Event::NoAnswer),
                2 => {}
                _ => {
                    self.window.starts = None;
                    self.excel_opens(path);
                    return Some(Event::Look);
                }
            }
        }
        let (path, told) = self.window.watched.clone()?;
        let data = self.pc.read(&path)?;
        if data != told {
            let is_heard = self.dice.below(4) > 0;
            return is_heard.then(|| {
                self.window.watched = Some((path, data.clone()));
                self.window.is_back = false;
                Event::Saved(data)
            });
        }
        let is_open = self.excel.as_ref().is_some_and(|(open, _)| *open == path);
        let can_close = !is_open && !self.window.is_closed && self.window.starts.is_none();
        (can_close && self.dice.below(3) == 0).then(|| {
            self.window.is_closed = true;
            Event::Closed
        })
    }

    fn excel_opens(&mut self, path: PathBuf) {
        let Some(book) = self.pc.read(&path) else {
            return;
        };
        self.story.push("Excel opens it".into());
        self.pc.open(&path, EXCEL, Hold::Firm);
        let folder = self.card_of(&path).map(|(folder, _)| folder);
        let csv = folder.and_then(|folder| self.pc.read(folder.join("original.csv")));
        let sheet = self.saved.get(&book).cloned();
        let sheet = sheet.or_else(|| Sheet::of(&csv?));
        self.excel = Some((path, sheet));
        self.window.is_closed = false;
    }

    fn she_works(&mut self) {
        let Some((path, sheet)) = &mut self.excel else {
            return;
        };
        if self.dice.below(6) == 0 {
            self.story.push("she closes Excel".into());
            self.pc.close(path);
            self.excel = None;
            return;
        }
        if let Some(sheet) = sheet {
            for _ in 0..=self.dice.below(3) {
                sheet.works(&mut self.dice, &mut self.count);
            }
            self.story.push(format!("she saves {sheet}"));
            let book = sheet.workbook();
            self.pc.save_in_excel(path, &book);
            self.saved.insert(book, sheet.clone());
        }
    }

    /// Other programs, somebody with the mouse, a virus scanner, the clock, and the power.
    fn somebody_else(&mut self, window: &Window) {
        let pc = &self.pc;
        self.count += 1;
        let csv = [CSV, CSV, NORTH][self.dice.below(3)];
        let is_there = pc.read(csv).is_some();
        let what = match self.dice.below(12) {
            0 if is_there => {
                pc.open(csv, EXCEL, Hold::Firm);
                format!("Excel opens {csv} itself")
            }
            1 if is_there => {
                write_foreign(pc, csv, self.count, &self.foreign);
                format!("another program writes {csv}")
            }
            2 => {
                let (count, foreign) = (self.count, self.foreign.clone());
                pc.after("swap products.csv", move |pc| {
                    write_foreign(pc, csv, count, &foreign);
                });
                format!("another program writes {csv} right behind us")
            }
            3 | 4 => {
                let step = 1 + self.dice.below(20);
                let way = Break::ALL[self.dice.below(Break::ALL.len())];
                pc.at(step, way);
                format!("{way:?} at step {step} from now")
            }
            5 => {
                pc.at("swap products.csv", Break::Lost);
                pc.at("place products.csv", Break::Error(Trouble::Network));
                "the next writing leaves no file with the name of the CSV".into()
            }
            6 if is_there => {
                pc.mark(csv, |file| file.read_only = !file.read_only);
                format!("{csv} is write-protected, or not any more")
            }
            7 => {
                pc.guard(DOCUMENTS, Trouble::NoRight);
                "nobody may change anything in the documents".into()
            }
            8 | 9 => {
                self.minutes += 1;
                let (hour, minute) = (11 + self.minutes / 60, self.minutes % 60);
                pc.clock(&format!("2026-12-26T{hour}:{minute:02}:00"));
                "a minute goes by".into()
            }
            10 => return self.a_second_window(window),
            _ => {
                pc.unguard();
                for name in [CSV, NORTH] {
                    if pc.read(name).is_some() {
                        pc.close(name);
                    }
                }
                "all the others close their files, and the documents can be changed".into()
            }
        };
        self.story.push(what);
    }

    /// Somebody opens the same CSV once more. The new window brings the old one to the front, goes, and touches nothing of it.
    fn a_second_window(&mut self, window: &Window) {
        let watched = self.window.watched.as_ref();
        let watched = watched.filter(|_| window.end.is_none());
        let Some((workbook, (folder, card))) =
            watched.and_then(|(path, _)| Some((path, self.card_of(path)?)))
        else {
            return;
        };
        let its = |pc: &Pc| {
            let kept = pc.list(&folder).into_iter();
            let mut files: Vec<PathBuf> = kept.map(|name| folder.join(name)).collect();
            files.extend([card.csv.clone(), workbook.clone()]);
            files
                .into_iter()
                .map(|path| (pc.read(&path), path))
                .collect::<Vec<_>>()
        };
        let pc = self.pc.copy_as_it_runs();
        let second = Window::open(pc.start(), &card.csv, None);
        assert_eq!(second.end, Some(0));
        assert_eq!(second.acts.last(), Some(&Act::GoTo(card.csv.clone())));
        assert!(
            its(&pc) == its(&self.pc),
            "the second window has changed something"
        );
    }
}

/// One more row in this CSV, and nobody has told us.
fn write_foreign(pc: &Pc, csv: &str, count: usize, foreign: &Foreign) {
    if let Some(data) = pc.read(csv) {
        let row = format!("9{count:03},Foreign {count},1.00,1\r\n");
        let data = [data, row.into_bytes()].concat();
        foreign.borrow_mut().insert(data.clone());
        pc.write(csv, data);
    }
}

/// A line of the story.
fn told(page: &Page, event: &Event) -> String {
    let event = match event {
        Event::Saved(data) if data.starts_with(b"PK") => "Saved".to_owned(),
        event => format!("{event:?}"),
    };
    format!("{} {}: {event}", page.turn, page.name)
}

fn turn_of(event: &Event) -> Option<u32> {
    match event {
        Event::Press(turn, _)
        | Event::Tick(turn, _)
        | Event::Search(turn, _)
        | Event::Select(turn, _)
        | Event::Choose(turn, _) => Some(*turn),
        _ => None,
    }
}

fn number_of(name: &str, usual: u64) -> u64 {
    env::var(name).map_or(usual, |number| number.parse().unwrap())
}

#[test]
fn any_events_in_any_order_leave_everything_right() {
    let seed = number_of("SEED", 1);
    let start = some_days_later();
    let rounds = number_of("FROM", 0)..number_of("ROUNDS", USUAL);
    let mut seen = BTreeSet::new();
    for round in rounds.clone() {
        let mut play = Play::new((seed << 32) + round, &start);
        let played = panic::catch_unwind(AssertUnwindSafe(|| play.whole_day()));
        if let Err(why) = played {
            eprintln!("seed {seed}, round {round}:\n{}", play.story.join("\n"));
            panic::resume_unwind(why);
        }
        seen.extend(play.seen);
    }
    if rounds.end - rounds.start >= USUAL {
        let missing = WINDOWS.iter().find(|name| !seen.contains(*name));
        assert_eq!(missing, None, "every window comes in some of the rounds");
    }
}
