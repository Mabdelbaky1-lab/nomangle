//! One function for each window that shows no list of changes and no question about a value: those two stand in `listing.rs` and `asking.rs`.
//!
//! Plain facts go in, a [`Page`] comes out. Nothing in here reads a file or decides what comes next. The numbers of the controls say what a click means, and
//! `session.rs` does it.

use std::iter::repeat;

use nomangle_core::{Damage, FileHarm, Harm, HarmAt, Stop};

use crate::excerpt::Reading;
use crate::folder::Stopped;
use crate::harm;
use crate::listing::News;
use crate::numbers::{About, Did};
use crate::page::{
    Answer, Button, Cell, Choice, Column, ColumnKind, Excerpt, Form, List, Page, Row, RowKind,
    Sign, Text, Tick, Tone, id,
};
use crate::shape::alphabet_name;
use crate::texts::{Words, counted, counted_key, isolated, number, size, unframed};
use crate::world::{Moment, Stands};

// ---- parts that many windows have ----

fn question(name: &'static str, width: u16, sign: Sign, title: String) -> Page {
    Page {
        name,
        form: Form::Question,
        width,
        title,
        sign,
        close: id::HARMLESS,
        ..Page::default()
    }
}

/// The three buttons that change nothing: `b.close`, `b.cancel`, `b.later`, or one with words of its own.
pub(crate) fn harmless(w: Words, key: &str) -> Button {
    Button::new(id::HARMLESS, w.t(key, &[]))
}

fn button(w: Words, id: u16, key: &str) -> Button {
    Button::new(id, w.t(key, &[]))
}

fn answer(w: Words, id: u16, key: &str, note: Option<&str>) -> Answer {
    Answer {
        id,
        text: w.t(key, &[]),
        note: note.map_or(String::new(), |note| w.t(note, &[])),
    }
}

fn tick(w: Words, id: u16, key: &str, on: bool) -> Tick {
    Tick {
        id,
        text: w.t(key, &[]),
        on,
        help: String::new(),
    }
}

/// "Always write this file without asking".
pub(crate) fn always(w: Words, on: bool) -> Tick {
    Tick {
        help: w.t("changed.always.tip", &[]),
        ..tick(w, id::TICK, "changed.always", on)
    }
}

fn plain(lines: Vec<String>) -> Vec<Text> {
    lines.into_iter().map(Text::plain).collect()
}

/// The same window, and below its sentences why something was not possible just now. So the person can put it right and press once more.
pub fn with_reason(page: Page, why: &[String]) -> Page {
    let tones = [Tone::Warning].into_iter().chain(repeat(Tone::Plain));
    let why = why.iter().zip(tones);
    let why = why.map(|(line, tone)| Text::plain(line).toned(tone));
    Page {
        lines: page.lines.into_iter().chain(why).collect(),
        ..page
    }
}

/// Of two texts the one for this program. From the Microsoft Store it is Windows that installs it, shows the entry and takes the program away again.
fn by_origin(stands: Stands, usual: &'static str, from_the_store: &'static str) -> &'static str {
    match stands {
        Stands::Store => from_the_store,
        _ => usual,
    }
}

/// The box for the entry in the right-click menu. There is none where an entry would soon lead nowhere.
fn entry_box(w: Words, stands: Stands, on: bool) -> Option<Tick> {
    let key = by_origin(stands, "home.entry", "home.entry.store");
    (stands != Stands::Temporary).then(|| tick(w, id::MENU_ENTRY, key, on))
}

/// The program from the Store and the .exe from GitHub stand on the same PC. Each of them has its own entry, and nobody would know why there are two.
pub fn with_another_entry(w: Words, mut page: Page) -> Page {
    let line = || w.s("home.twice", &[]).toned(Tone::Quiet);
    match page.name {
        "first" | "home" => page.small.push(line()),
        "pc" => page.lines.push(line()),
        _ => {}
    }
    page
}

// ---- the start ----

/// As long as no CSV was opened. `entry`: the box, ticked at the first start. `program`: what Windows opens for .xlsx.
pub fn first(w: Words, stands: Stands, entry: bool, program: Option<&str>) -> Page {
    let place = match stands {
        Stands::Firm | Stands::Store => None,
        Stands::Downloads => Some(w.s("home.downloads", &[])),
        Stands::Temporary => Some(w.s("home.temporary", &[])),
    };
    // Everybody knows Excel. Another program is no mistake, but a person must not be surprised by it
    let other = program.filter(|name| !name.contains("Excel"));
    let other = other.map(|name| {
        w.s("home.excel", &[("program", &isolated(name))])
            .toned(Tone::Quiet)
    });
    Page {
        name: "first",
        width: 560,
        title: w.app(),
        sign: Sign::Ours,
        headline: w.t("home.head", &[]),
        lines: [w.s("home.body", &[])]
            .into_iter()
            .chain(no_program(w, program.is_some()))
            .collect(),
        answers: vec![
            answer(w, id::OPEN, "home.open", Some("home.open.note")),
            answer(w, id::SAMPLE, "home.sample", Some("home.sample.note")),
        ],
        small: place.into_iter().chain(other).collect(),
        tick: entry_box(w, stands, entry),
        foot: vec![button(w, id::WHAT_CHANGES, "home.pc")],
        language: Some((w.t("home.language", &[]), w.0)),
        main: Some(id::OPEN),
        close: id::HARMLESS,
        ..Page::default()
    }
}

/// Without Excel or another program for its files nothing works here, and nobody shall learn that only when a file is chosen.
fn no_program(w: Words, has_one: bool) -> Option<Text> {
    (!has_one).then(|| w.s("home.noexcel", &[]).toned(Tone::Warning))
}

/// One CSV that was opened with NoMangle.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Recent {
    pub name: String,
    pub path: String,
    pub last: Option<(Moment, Did)>,
    /// "Always write this file without asking" is ticked.
    pub always: bool,
}

/// Every later start. `files`: the newest first, at least one. `has_program`: Windows knows one for .xlsx.
pub fn home(w: Words, files: &[Recent], selected: usize, now: Moment, has_program: bool) -> Page {
    let column = |key, share| Column::new(w.t(key, &[]), share, ColumnKind::Plain);
    let chosen = files.get(selected);
    Page {
        name: "home",
        width: 620,
        title: w.app(),
        headline: w.t("home.recent.head", &[]),
        lines: [w.s("home.recent.body", &[])]
            .into_iter()
            .chain(no_program(w, has_program))
            .collect(),
        list: Some(List {
            columns: vec![
                column("home.recent.file", 32),
                column("home.recent.last", 23),
                column("home.recent.what", 28),
                column("home.recent.asks", 17),
            ],
            rows: files.iter().map(|file| recent(w, file, now)).collect(),
            selected: chosen.map(|_| selected),
            ..List::default()
        }),
        small: vec![w.link("home.forget", &[], id::FORGET)],
        tick: chosen.map(|file| always(w, file.always)),
        foot: vec![button(w, id::WHAT_CHANGES, "home.pc")],
        language: Some((w.t("home.language", &[]), w.0)),
        buttons: vec![
            button(w, id::OPEN, "b.open.file"),
            button(w, id::UNDO, "b.undo.more").when(chosen.is_some_and(|file| file.last.is_some())),
        ],
        main: Some(id::OPEN),
        close: id::HARMLESS,
        ..Page::default()
    }
}

fn recent(w: Words, file: &Recent, now: Moment) -> Row {
    let (last, what) = match &file.last {
        None => (Cell::ours(w.t("home.recent.never", &[])), String::new()),
        Some((at, did)) => (Cell::value(unframed(&w.time(*at, now))), done(w, did)),
    };
    let asks = match file.always {
        true => "home.recent.asks.no",
        false => "home.recent.asks.yes",
    };
    let name = Cell {
        whole: Some(file.path.clone()), // two folders can have a file with the same name
        ..Cell::value(file.name.clone())
    };
    let cells = vec![name, last, Cell::value(what), Cell::value(w.t(asks, &[]))];
    Row::new(RowKind::Plain, cells)
}

/// What a writing has done, as the end of a line.
pub fn done(w: Words, did: &Did) -> String {
    match did {
        Did::Changes(numbers) => w.joined(&numbers.parts(w)),
        Did::Order => w.t("written.part.order", &[]),
        Did::Back => w.t("home.recent.back", &[]),
    }
}

// ---- while Excel has the file ----

/// `silent`: Excel has not answered for ten seconds.
pub fn opening(w: Words, file: &str, silent: bool) -> Page {
    let line = silent.then(|| w.s("no.excel-busy", &[]).toned(Tone::Warning));
    Page {
        name: "opening",
        headline: w.t("busy.open", &[("file", &isolated(file))]),
        lines: line.into_iter().collect(),
        ..beside_excel(w, file)
    }
}

pub fn comparing(w: Words, file: &str) -> Page {
    Page {
        name: "comparing",
        headline: w.t("wait.head", &[("file", &isolated(file))]),
        lines: vec![w.s("busy.compare", &[])],
        ..beside_excel(w, file)
    }
}

/// The page on which somebody has pressed "Write" or "Undo", as long as that takes: the person sees what is being written, and can press nothing twice.
pub fn writing(w: Words, file: &str, now: &Page) -> Page {
    let grey = |buttons: &[Button]| -> Vec<Button> {
        let buttons = buttons.iter().cloned();
        buttons.map(|button| button.when(false)).collect()
    };
    let is_there = |main: &u16| now.buttons.iter().any(|button| button.id == *main);
    Page {
        lines: vec![w.s("busy.write", &[("file", &isolated(file))])],
        small: vec![],
        tick: None,
        answers: vec![],
        foot: grey(&now.foot),
        buttons: grey(&now.buttons),
        main: now.main.filter(is_there),
        ..now.clone()
    }
}

fn beside_excel(w: Words, file: &str) -> Page {
    Page {
        width: 560,
        title: w.titled(file),
        close: id::HARMLESS, // the X asks first: `close_early`
        ..Page::default()
    }
}

/// What a person has to know while the file is open in Excel.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Waiting {
    /// So many cells would have been damaged by Excel alone.
    pub damage: usize,
    /// This Windows has another separator than the file, so Excel alone would not split its lines.
    pub falls_together: bool,
    /// The columns look as last time, and so many of them are hidden.
    pub look: Option<usize>,
    /// The CSV comes from the internet, so Excel opens the workbook without letting anybody type.
    pub marked: bool,
    pub read_only: bool,
    /// Somebody else has changed the CSV.
    pub changed: bool,
    /// The workbook from before cannot be compared with anything any more, because one of our own files is damaged. It lies in `workbooks\`.
    pub kept: bool,
    /// "Always write this file without asking". `None`: it was never ticked, so there is no box either.
    pub always: Option<bool>,
    /// She has put this list away with "Not now".
    pub unwritten: Option<News>,
}

pub fn waiting(w: Words, file: &str, facts: &Waiting) -> Page {
    let body = match facts.always {
        Some(true) => "wait.body.always",
        _ => "wait.body",
    };
    let mut lines = vec![w.s(body, &[])];
    if let Some(news) = &facts.unwritten {
        let parts = w.joined(&news.parts(w));
        let line = w.link("wait.unwritten", &[("parts", &parts)], id::UNWRITTEN);
        lines.push(line.toned(Tone::Warning));
    }
    if facts.marked {
        lines.push(w.s("wait.marked", &[]));
    }
    if facts.kept {
        lines.push(w.s("again.new.note", &[]));
    }
    if facts.changed {
        let changed = w.s("wait.changed", &[("file", &isolated(file))]);
        lines.push(changed.toned(Tone::Warning));
    }
    if facts.read_only {
        lines.push(w.s("no.readonly", &[]).toned(Tone::Warning));
    }
    if facts.falls_together {
        lines.push(w.link("wait.damage.sep", &[], id::DAMAGE));
    } else if facts.damage > 0 {
        let key = counted_key("wait.damage", facts.damage, w.0);
        lines.push(w.link(&key, &[("n", &number(facts.damage))], id::DAMAGE));
    }
    if let Some(hidden) = facts.look {
        let key = match hidden {
            0 => "wait.look",
            _ => "wait.look.hidden",
        };
        let look = w.link(key, &[("n", &number(hidden))], id::PLAIN_LOOK);
        lines.push(look.toned(Tone::Quiet));
    }
    Page {
        name: "waiting",
        headline: w.t("wait.head", &[("file", &isolated(file))]),
        lines,
        tick: facts.always.map(|on| always(w, on)),
        ..beside_excel(w, file)
    }
}

/// Saved, and nothing is to be written.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Same {
    /// The rows stand in another order in Excel, and the file keeps its own.
    pub order: Option<Text>,
    /// The CSV is not the one that was opened: something was written before.
    pub is_new: bool,
    /// So many answers keep something out of the CSV that Excel shows.
    pub held: usize,
}

pub fn same(w: Words, file: &str, facts: Same) -> Page {
    let is_as_opened = !facts.is_new && facts.held == 0;
    let (part, body) = match facts.held {
        _ if is_as_opened => ("same.part", w.s("same.body", &[])),
        0 => ("same.new", w.s("same.new.body", &[])),
        held => {
            let n = number(held);
            ("same.new", w.link("same.held", &[("n", &n)], id::ANSWERS))
        }
    };
    Page {
        name: "same",
        width: 560,
        title: w.titled(file),
        headline: w.head(file, &[w.t(part, &[])]),
        lines: [body].into_iter().chain(facts.order).collect(),
        buttons: vec![button(w, id::MINIMISE, "b.hide")],
        main: Some(id::MINIMISE),
        close: id::HARMLESS,
        ..Page::default()
    }
}

/// How it stands after a writing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AfterWriting {
    pub did: Did,
    /// So many questions have no answer yet.
    pub open: usize,
    /// Nobody has pressed a button for this writing.
    pub by_itself: bool,
    /// The workbook is still open.
    pub in_excel: bool,
    /// Nothing stood there before: it is a second file.
    pub is_new: bool,
    /// And somebody else had changed the first one, so each of the two misses something.
    pub is_apart: bool,
}

/// The new CSV stands on the disk and was read again. `is_always`: the box "Always write this file without asking" is ticked.
pub fn written(w: Words, file: &str, after: &AfterWriting, is_always: bool) -> Page {
    let part = match &after.did {
        Did::Changes(numbers) => w.n("written.part", numbers.all()),
        Did::Order => w.t("written.part.order", &[]),
        Did::Back => w.t("home.recent.back", &[]),
    };
    let body = match (after.is_new, after.is_apart) {
        (true, true) => "written.new.apart",
        (true, false) => "written.new",
        (false, _) => "written.body",
    };
    let asks = || w.s("written.asks", &[("n", &number(after.open))]);
    let mut lines = vec![w.s(body, &[])];
    lines.extend((after.open > 0).then(asks));
    lines.extend(after.in_excel.then(|| w.s("written.goon", &[])));
    let undo = button(w, id::UNDO, "b.undo").when(!after.is_new);
    let page = after_writing(w, file, undo);
    // what is open is easily forgotten, and nothing else here leads to it
    let answer = || Button::new(id::DECIDE, w.n("changed.answer", after.open));
    let answer = (after.open > 0).then(answer);
    Page {
        name: "written",
        sign: Sign::Done,
        headline: w.head(file, &[part]),
        lines,
        tick: after.by_itself.then(|| always(w, is_always)),
        main: answer.as_ref().map(|button| button.id).or(page.main),
        buttons: answer.into_iter().chain(page.buttons).collect(),
        ..page
    }
}

/// An earlier version is back. `at`: the time that stood in the list of versions. `in_excel`: the workbook is still open.
pub fn undone(w: Words, file: &str, at: Moment, now: Moment, in_excel: bool) -> Page {
    let time = w.time_inside(at, now);
    let page = Page {
        name: "undone",
        sign: Sign::Done,
        headline: w.t("undo.done", &[("file", &isolated(file)), ("time", &time)]),
        lines: vec![w.s("undo.done.body", &[])],
        ..after_writing(w, file, button(w, id::UNDO, "b.undo.more"))
    };
    if in_excel {
        return page;
    }
    Page {
        lines: vec![w.s("undo.done.kept", &[])],
        buttons: vec![button(w, id::UNDO, "b.undo.more"), harmless(w, "b.close")],
        main: Some(id::HARMLESS),
        ..page
    }
}

fn after_writing(w: Words, file: &str, undo: Button) -> Page {
    Page {
        width: 560,
        title: w.titled(file),
        foot: vec![button(w, id::SHOW_IN_FOLDER, "b.show")],
        buttons: vec![undo, button(w, id::MINIMISE, "b.hide")],
        main: Some(id::MINIMISE),
        close: id::HARMLESS,
        ..Page::default()
    }
}

// ---- before and after the work ----

/// The file does not say with which alphabet it was written. `more`: there are others that are not shown.
pub fn alphabet(w: Words, file: &str, readings: &[Reading], chosen: usize, more: bool) -> Page {
    let choice = |reading: &Reading| Choice {
        text: isolated(&reading.line),
        note: alphabet_name(reading.letters),
    };
    let more = more.then(|| w.link("abc.more", &[], id::ALPHABETS));
    let keep = w.s("abc.keep", &[]).toned(Tone::Quiet);
    Page {
        headline: w.t("abc.head", &[]),
        lines: vec![w.s("abc.body", &[("file", &isolated(file))])],
        choices: readings.iter().map(choice).collect(),
        chosen,
        small: more.into_iter().chain([keep]).collect(),
        buttons: vec![button(w, id::MAIN, "b.open"), harmless(w, "b.cancel")],
        main: Some(id::MAIN),
        ..question("alphabet", 470, Sign::Ask, w.app())
    }
}

/// There is a workbook from before with something in it that the CSV does not have. `saved`: when Excel wrote it the last time.
pub fn again(w: Words, file: &str, saved: Moment, now: Moment) -> Page {
    Page {
        headline: w.t("again.head", &[("file", &isolated(file))]),
        lines: vec![w.s("again.body", &[("time", &w.time_inside(saved, now))])],
        answers: vec![
            answer(w, id::ANSWER, "again.go", None),
            answer(w, id::ANSWER + 1, "again.new", Some("again.new.note")),
        ],
        buttons: vec![harmless(w, "b.cancel")],
        main: Some(id::ANSWER),
        ..question("again", 470, Sign::Ask, w.titled(file))
    }
}

/// An earlier version of the CSV.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Version {
    /// It stood there until this writing.
    Before(Moment, Did),
    /// The very first one, opened at this time.
    First(Moment),
    /// Another program wrote it. Only the time of our copy is known.
    Unknown(Moment),
}

impl Version {
    /// `first`: it is the oldest of all. `copied`: when our copy was made, for a version about which nothing is written down.
    pub fn of(about: Option<About>, first: bool, copied: Moment) -> Version {
        match about {
            Some(about) if first => Version::First(about.opened),
            Some(about) => Version::Before(about.at, about.did),
            None if first => Version::First(copied),
            None => Version::Unknown(copied),
        }
    }

    /// The time by which a person knows this version.
    pub fn at(&self) -> Moment {
        match self {
            Version::Before(at, _) | Version::First(at) | Version::Unknown(at) => *at,
        }
    }

    /// `Today at 14:32, before 3 changes`
    pub fn said(&self, w: Words, now: Moment) -> String {
        let time = w.time(self.at(), now);
        let values = [("time", time.as_str())];
        match self {
            Version::Before(_, Did::Changes(numbers)) => {
                counted("undo.item", numbers.all(), w.0, &values)
            }
            Version::Before(_, Did::Order) => w.t("undo.item.order", &values),
            Version::Before(_, Did::Back) => w.t("undo.item.back", &values),
            Version::First(_) => w.t("undo.item.first", &values),
            Version::Unknown(_) => time,
        }
    }
}

/// Which version shall come back? `versions`: the newest first.
pub fn undo(w: Words, file: &str, versions: &[Version], chosen: usize, now: Moment) -> Page {
    let choice = |version: &Version| Choice {
        text: version.said(w, now),
        note: String::new(),
    };
    Page {
        headline: w.t("undo.head", &[("file", &isolated(file))]),
        lines: vec![w.s("undo.body", &[])],
        choices: versions.iter().map(choice).collect(),
        chosen,
        buttons: vec![button(w, id::MAIN, "undo.do"), harmless(w, "b.cancel")],
        main: Some(id::MAIN),
        ..question("undo", 470, Sign::Back, w.app())
    }
}

/// Somebody closes our window while Excel has the file.
pub fn close_early(w: Words, file: &str) -> Page {
    Page {
        headline: w.t("wait.close.head", &[("file", &isolated(file))]),
        lines: vec![w.s("wait.close.body", &[])],
        buttons: vec![
            harmless(w, "wait.close.stay"),
            button(w, id::ANSWER, "wait.close.go"),
        ],
        main: Some(id::HARMLESS),
        ..question("close-early", 470, Sign::Warning, w.titled(file))
    }
}

/// Excel has closed the file, and something is not in the CSV yet. `parts`: the parts of the headline of the list. `write`: its main button.
pub fn close_unwritten(w: Words, file: &str, parts: &[String], mut buttons: Vec<Button>) -> Page {
    let parts = w.joined(parts);
    let main = buttons.first().map(|button| button.id);
    buttons.push(harmless(w, "changed.close.go"));
    Page {
        headline: w.t("changed.close.head", &[("parts", &parts)]),
        lines: vec![w.s("changed.close.body", &[("file", &isolated(file))])],
        buttons,
        main,
        ..question("close-unwritten", 470, Sign::Ask, w.titled(file))
    }
}

// ---- when it is not possible ----

/// A CSV was not opened. `why`: see `reasons.rs`. `again`: a moment later it can be possible.
pub fn cannot_open(
    w: Words,
    file: &str,
    why: Vec<String>,
    excerpt: Vec<Excerpt>,
    again: bool,
) -> Page {
    let mut lines = plain(why);
    lines.push(w.s("no.open.safe", &[]));
    let retry = again.then(|| button(w, id::MAIN, "b.retry"));
    let form = match excerpt.is_empty() {
        true => question("cannot-rows", 470, Sign::Warning, w.app()),
        false => question("cannot-quote", 500, Sign::Warning, w.app()),
    };
    Page {
        headline: w.t("no.open", &[("file", &isolated(file))]),
        lines,
        excerpt,
        buttons: retry.into_iter().chain([harmless(w, "b.close")]).collect(),
        main: Some(if again { id::MAIN } else { id::HARMLESS }),
        ..form
    }
}

/// "Save my version as a second file".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Second<'a> {
    pub name: &'a str,
    /// It goes into our folder, because the one of the CSV is not there any more, or Windows keeps new files in it private.
    pub ours: bool,
    /// Somebody else has changed the CSV, and the second file will not have that.
    pub is_apart: bool,
}

impl Second<'_> {
    fn answer(self, w: Words) -> Answer {
        let note = match (self.ours, self.is_apart) {
            (false, false) => "conflict.second.note",
            (false, true) => "conflict.second.note.apart",
            (true, _) => "conflict.second.ours",
        };
        Answer {
            id: id::ANSWER,
            text: w.t("conflict.second", &[]),
            note: w.t(note, &[("newfile", &isolated(self.name))]),
        }
    }
}

/// Nothing was written. `why`: the reason first and last what is safe, see `reasons.rs`. `again`: trying once more can help. `is_there`: the new file has its place,
/// and only the look at it afterwards did not work.
pub fn cannot_write(
    w: Words,
    file: &str,
    is_there: bool,
    why: Vec<String>,
    again: bool,
    second: Option<Second<'_>>,
) -> Page {
    let retry = again.then(|| button(w, id::MAIN, "b.retry"));
    let main = match (again, second) {
        (true, _) => id::MAIN,
        (false, Some(_)) => id::ANSWER,
        (false, None) => id::HARMLESS,
    };
    Page {
        headline: w.head(
            file,
            &[w.t(
                if is_there {
                    "no.not-read-again.part"
                } else {
                    "no.write"
                },
                &[],
            )],
        ),
        lines: plain(why),
        answers: second.map(|second| second.answer(w)).into_iter().collect(),
        buttons: retry.into_iter().chain([harmless(w, "b.close")]).collect(),
        main: Some(main),
        ..question("cannot-locked", 470, Sign::Warning, w.titled(file))
    }
}

/// The CSV is not the one that this workbook knows, and nothing was written. Another person or program has changed it at this time, or she has brought back a version
/// that is older than the workbook: then `second` is not apart from anything.
pub fn conflict(w: Words, file: &str, at: Moment, now: Moment, second: Second<'_>) -> Page {
    let is_today = at.day_number() == now.day_number();
    let (head, body) = match (second.is_apart, is_today) {
        (false, _) => ("conflict.own.head", w.s("conflict.own.body", &[])),
        (true, true) => {
            let clock = isolated(&at.clock());
            ("conflict.head", w.s("conflict.body", &[("clock", &clock)]))
        }
        (true, false) => {
            let time = w.time_inside(at, now);
            (
                "conflict.head",
                w.s("conflict.body.day", &[("time", &time)]),
            )
        }
    };
    Page {
        headline: w.t(head, &[("file", &isolated(file))]),
        lines: vec![body],
        answers: vec![
            second.answer(w),
            answer(
                w,
                id::HARMLESS,
                "conflict.later",
                Some("conflict.later.note"),
            ),
        ],
        main: Some(id::ANSWER),
        ..question("conflict", 470, Sign::Warning, w.titled(file))
    }
}

/// The two worst ends of a writing. Each has one way out, and the folder with the version from before.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rescue {
    /// Nothing has the name of the CSV, and we could not put it back.
    Lost,
    /// The CSV does not hold what was written.
    CheckAfter,
}

impl Rescue {
    pub fn after(why: Stopped) -> Option<Rescue> {
        match why.stop {
            Stop::CsvLost => Some(Rescue::Lost),
            Stop::CheckAfter => Some(Rescue::CheckAfter),
            _ => None,
        }
    }
}

pub fn rescue(w: Words, file: &str, what: Rescue) -> Page {
    let (name, [head, body, act]) = match what {
        Rescue::Lost => (
            "lost",
            ["no.csv-lost.head", "no.csv-lost", "no.csv-lost.do"],
        ),
        Rescue::CheckAfter => (
            "check-after",
            ["no.check-after.head", "no.check-after", "no.check-after.do"],
        ),
    };
    Page {
        headline: w.t(head, &[("file", &isolated(file))]),
        lines: vec![w.s(body, &[])],
        buttons: vec![
            button(w, id::MAIN, act),
            button(w, id::SHOW_IN_FOLDER, "b.show"),
        ],
        main: Some(id::MAIN),
        ..question(name, 500, Sign::Warning, w.titled(file))
    }
}

// ---- what Excel alone would do ----

/// `examples`: for everything that would happen to the file as a whole, what stands there now and what would stand there then.
pub fn damage(w: Words, file: &str, found: &Damage, examples: &[(FileHarm, [String; 2])]) -> Page {
    let cells = harm::most_first(found);
    let mut rows = vec![];
    if !cells.is_empty() {
        rows.push(heading(w, "damage.group.values"));
        rows.extend(cells.into_iter().map(|cells| harmed(w, cells)));
    }
    if !examples.is_empty() {
        rows.push(heading(w, "damage.group.file"));
        let example = |(harm, [now, then]): &(FileHarm, [String; 2])| {
            let what = Cell::value(w.t(harm::key_for_the_file(*harm), &[]));
            let whole = Cell::ours(w.t("damage.whole", &[]));
            let [now, then] = Cell::pair(now, then);
            Row::new(RowKind::Plain, vec![what, whole, now, then])
        };
        rows.extend(examples.iter().map(example));
    }
    let column = |key, share, kind| Column::new(w.t(key, &[]), share, kind);
    Page {
        name: "damage",
        width: 700,
        title: w.t("damage.title", &[]),
        headline: harm::headline(w, file, found),
        lines: vec![w.s("damage.body", &[])],
        list: Some(List {
            columns: vec![
                column("damage.col.what", 40, ColumnKind::Plain),
                column("damage.col.cells", 13, ColumnKind::Number),
                column("damage.col.old", 23, ColumnKind::Plain),
                column("damage.col.new", 24, ColumnKind::New),
            ],
            rows,
            ..List::default()
        }),
        small: vec![
            w.s("damage.note", &[]),
            Text::all_link(w.t("b.copy", &[]), id::COPY),
        ],
        buttons: vec![harmless(w, "b.close")],
        main: Some(id::HARMLESS),
        close: id::HARMLESS,
        ..Page::default()
    }
}

fn heading(w: Words, key: &str) -> Row {
    Row::new(RowKind::Group, vec![Cell::ours(w.t(key, &[]))])
}

/// One kind of damage with its count and its first example.
fn harmed(w: Words, (harm, count, at): (Harm, usize, &HarmAt)) -> Row {
    let what = Cell::value(w.t(harm::key(harm), &[]));
    let [old, new] = match &at.after {
        Some(after) => Cell::pair(&at.before, after),
        None => [
            Cell::shown(&at.before),
            Cell::ours(w.t(harm::key_afterwards(harm), &[])),
        ],
    };
    Row::new(
        RowKind::Plain,
        vec![what, Cell::value(number(count)), old, new],
    )
}

// ---- our own traces ----

/// `folder`: our folder. `bytes`: how much is in it, or `None` when there is none yet. `entry`: we stand in the right-click menu.
/// `may_have_an_entry`: not from a temporary folder.
pub fn pc(w: Words, folder: &str, bytes: Option<u64>, entry: bool, stands: Stands) -> Page {
    let folder = w.t("pc.folder", &[("path", &isolated(folder))]);
    let folder = match bytes {
        None => folder,
        Some(bytes) => {
            let size = w.t("pc.size", &[("size", &isolated(&size(bytes)))]);
            format!("{folder} {size}")
        }
    };
    let entry_key = by_origin(stands, "pc.entry", "pc.entry.store");
    let entry_line = entry.then(|| w.t(entry_key, &[]));
    let traces: Vec<String> = [folder].into_iter().chain(entry_line).collect();
    let numbered = (1..).zip(&traces).map(|(n, trace)| match traces.len() {
        1 => trace.clone(),
        _ => format!("{n}. {trace}"),
    });
    let mut lines = plain(numbered.collect());
    lines.push(w.s(by_origin(stands, "pc.nothing", "pc.nothing.store"), &[]));
    Page {
        headline: w.t("pc.head", &[]),
        lines,
        tick: entry_box(w, stands, entry),
        foot: vec![
            button(w, id::REMOVE, "home.remove"),
            button(w, id::LICENCES, "pc.licences"),
        ],
        buttons: vec![
            button(w, id::SHOW_IN_FOLDER, "pc.show").when(bytes.is_some()),
            harmless(w, "b.close"),
        ],
        main: Some(id::HARMLESS),
        ..question("pc", 470, Sign::Info, w.app())
    }
}

/// `versions`: how big the earlier versions are, `None` when there are none. `keep`: the box.
pub fn remove(w: Words, versions: Option<u64>, keep: bool) -> Page {
    let box_of = |bytes: u64| Tick {
        id: id::TICK,
        text: w.t("remove.keep", &[("size", &isolated(&size(bytes)))]),
        on: keep,
        help: String::new(),
    };
    Page {
        headline: w.t("remove.head", &[]),
        lines: vec![w.s("remove.body", &[])],
        tick: versions.map(box_of),
        buttons: vec![button(w, id::MAIN, "remove.do"), harmless(w, "b.cancel")],
        main: Some(id::MAIN),
        ..question("remove", 470, Sign::Ask, w.app())
    }
}

/// Everything is gone but the program itself. Its file can be deleted only by the person, and one from the Microsoft Store only by Windows: nobody has to
/// look for that in a folder.
pub fn removed(w: Words, exe: &str, stands: Stands) -> Page {
    let key = by_origin(stands, "remove.done", "remove.done.store");
    let has_a_file = stands != Stands::Store;
    let show = has_a_file.then(|| button(w, id::SHOW_IN_FOLDER, "b.show"));
    Page {
        headline: w.t(key, &[("exe", &isolated(exe))]),
        buttons: show.into_iter().chain([harmless(w, "b.close")]).collect(),
        main: Some(id::HARMLESS),
        ..question("removed", 470, Sign::Done, w.app())
    }
}

/// "Delete the copies of this file". Nothing brings them back, so "Cancel" is the blue one. `warnings`: what would be lost besides the versions.
pub fn forget(w: Words, file: &str, bytes: u64, warnings: &[String]) -> Page {
    let body = w.s("forget.body", &[("size", &isolated(&size(bytes)))]);
    let warnings = warnings.iter().map(Text::plain);
    let warnings = warnings.map(|line| line.toned(Tone::Warning));
    Page {
        headline: w.t("forget.head", &[("file", &isolated(file))]),
        lines: [body].into_iter().chain(warnings).collect(),
        buttons: vec![button(w, id::ANSWER, "forget.do"), harmless(w, "b.cancel")],
        main: Some(id::HARMLESS),
        ..question("forget", 470, Sign::Ask, w.app())
    }
}
