//! One window as data. The program for Windows draws it and sends back numbers. It decides nothing and has no sentence of its own.
//!
//! From the top: `title`; `sign` and `headline`; `lines`; `choices`; `answers`; `list` and `small` under it. The last line has `foot` at its
//! start and `buttons` at its end. `tick` stands at the start of the last line too. When `foot` is not empty, it gets a line of its own above it.
//! `excerpt`, when there is one, stands above the last of the `lines`.
//!
//! **Values from the file** are made visible by `short_pair` of the core and are never touched after that: an `&` is an `&` and an `<a>` is an `<a>`. So the
//! window has to take care that Windows shows them (`SS_NOPREFIX`, `&&`). A person decides by what this window shows: "R&D" must never look like "RD". Only
//! `Button::text` and `Tick::text` have an `&` with a meaning, and they never hold a value.

use std::ops::Range;

use crate::world::Lang;

/// The numbers of the controls. The test scripts on Windows press them by number, so they never change.
pub mod id {
    pub const MAIN: u16 = 1; // Write, Try again, Bring back
    pub const HARMLESS: u16 = 2; // Not now, Cancel, Close. Esc presses it
    pub const HEADLINE: u16 = 10;
    pub const LIST: u16 = 11; // pressed: Enter or a double click on a line. `Event::Select` has told before which one
    pub const SEARCH: u16 = 12;
    pub const COPY: u16 = 13;
    pub const TICK: u16 = 14; // "Always write without asking", or the box of the page
    pub const UNDO: u16 = 15;
    pub const SHOW_IN_FOLDER: u16 = 16;
    pub const MINIMISE: u16 = 17;
    pub const OPEN: u16 = 20;
    pub const SAMPLE: u16 = 21;
    pub const MENU_ENTRY: u16 = 22;
    pub const LANGUAGE: u16 = 23;
    pub const WHAT_CHANGES: u16 = 24;
    pub const REMOVE: u16 = 25;
    pub const LICENCES: u16 = 26;
    pub const FORGET: u16 = 27; // "Delete the copies of this file"
    pub const ANSWER: u16 = 30; // 30 to 39: the answers of a question, from the top
    pub const LAST_ANSWER: u16 = 39;
    pub const LINK: u16 = 40; // 40 to 49: the links in the sentences. Each one means the same in every window
    pub const DECIDE: u16 = LINK; // the button "Answer 2 questions": the first one that is still open
    pub const ORDER: u16 = LINK + 1; // the rows in the new order, or in the old one again
    pub const DAMAGE: u16 = LINK + 2; // what Excel alone would change
    pub const PLAIN_LOOK: u16 = LINK + 3; // forget how the columns looked last time
    pub const ALPHABETS: u16 = LINK + 4; // all of them, not only the likely ones
    pub const ANSWERS: u16 = LINK + 5; // what she has answered before, and how to answer it once more
    pub const UNWRITTEN: u16 = LINK + 6; // the list that she has put away with "Not now"
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Form {
    /// Can be minimised, and made bigger when it has a list.
    #[default]
    Window,
    /// Only the X. The sign stands at the start, everything else beside it.
    Question,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Sign {
    #[default]
    None,
    Ours, // the sign of the program
    Done,
    Ask,
    Info,
    Back,
    Warning,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tone {
    #[default]
    Plain,
    Quiet, // grey: nobody misses anything who does not read it
    Strong,
    Value,   // the old and the new value of a question, one directly below the other
    Warning, // with the small warning sign in front of it
}

/// One sentence. `link`: these bytes of `text` are a link with this number.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Text {
    pub text: String,
    pub link: Option<(u16, Range<usize>)>,
    pub tone: Tone,
}

impl Text {
    pub fn plain(text: impl Into<String>) -> Text {
        Text {
            text: text.into(),
            ..Text::default()
        }
    }
    /// The whole sentence is a link.
    pub fn all_link(text: String, id: u16) -> Text {
        Text {
            link: Some((id, 0..text.len())),
            ..Text::plain(text)
        }
    }
    pub fn toned(self, tone: Tone) -> Text {
        Text { tone, ..self }
    }
}

/// A line of the person's file, exact, in letters of equal width. `mark`: these bytes are the mistake.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Excerpt {
    pub line: usize,
    pub text: String,
    pub mark: Option<Range<usize>>,
}

/// One of several lines with a round mark: a version of the file, a way to read its letters. More than 8 stand in a box that scrolls.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Choice {
    pub text: String,
    pub note: String, // small and grey at the end of the line
}

/// A big button with a small line under it: the first start and every question.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Answer {
    pub id: u16,
    pub text: String,
    pub note: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Button {
    pub id: u16,
    pub text: String, // with & before the letter for Alt
    pub enabled: bool,
}

impl Button {
    pub fn new(id: u16, text: String) -> Button {
        Button {
            id,
            text,
            enabled: true,
        }
    }
    /// Grey when this is not possible at the moment.
    pub fn when(self, enabled: bool) -> Button {
        Button { enabled, ..self }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tick {
    pub id: u16,
    pub text: String, // with & before the letter for Alt
    pub on: bool,
    pub help: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColumnKind {
    Plain,
    Number, // aligned to the end
    New,    // strong
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Column {
    pub title: String,
    pub share: u16, // of the width, in percent
    pub kind: ColumnKind,
}

impl Column {
    pub fn new(title: String, share: u16, kind: ColumnKind) -> Column {
        Column { title, share, kind }
    }
}

/// A value from the file, or a word of ours in its place: "(empty)", "new row", "–". Ours are grey, so nobody takes "(empty)" for a value.
///
/// The text has no signs for the direction in it, because it is searched and copied too. The window puts [`isolated`](crate::texts::isolated) around it
/// when it draws a cell that is not `ours`. In every other text of a page these signs are in their place already.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cell {
    pub text: String,
    pub ours: bool,
    pub whole: Option<String>, // when `text` does not say everything: shown while the mouse rests on it, and copied in its place
}

impl Cell {
    pub fn value(text: impl Into<String>) -> Cell {
        Cell {
            text: text.into(),
            ours: false,
            whole: None,
        }
    }
    pub fn ours(text: impl Into<String>) -> Cell {
        Cell {
            ours: true,
            ..Cell::value(text)
        }
    }
    /// A value from the file as a list shows it: what nobody would see is visible, and a long one is cut.
    pub fn shown(value: &str) -> Cell {
        let whole = nomangle_core::visible(value);
        Cell::cut(nomangle_core::short(&whole), whole)
    }
    /// The old and the new value, cut so that the difference between them can be seen.
    pub fn pair(old: &str, new: &str) -> [Cell; 2] {
        let [short_old, short_new] = nomangle_core::short_pair(old, new);
        [
            Cell::cut(short_old, nomangle_core::visible(old)),
            Cell::cut(short_new, nomangle_core::visible(new)),
        ]
    }
    /// Everything that it stands for: a search looks at this, and this is copied.
    pub fn all(&self) -> &str {
        self.whole.as_deref().unwrap_or(&self.text)
    }
    fn cut(text: String, whole: String) -> Cell {
        Cell {
            whole: Some(whole).filter(|whole| *whole != text),
            ..Cell::value(text)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowKind {
    Group,   // a heading over the lines below it
    Unclear, // with the warning sign, and read aloud as "not clear"
    Look,
    Plain,
    Summary, // one line for a whole column
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Row {
    pub kind: RowKind,
    pub cells: Vec<Cell>, // as many as there are columns, one for a group
}

impl Row {
    pub fn new(kind: RowKind, cells: Vec<Cell>) -> Row {
        Row { kind, cells }
    }
}

/// `rows` may hold 300,000 of them: the window asks only for the ones that can be seen. It shows 5 to 12 lines before it scrolls.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct List {
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
    pub selected: Option<usize>,
    pub search: Option<String>, // the grey text of the search box, None: no box
    /// The text for which these lines were found. A list from a new save begins with all of them. When something else stands in the box, the window has to say
    /// it once more with `Event::Search`: else it shows a text that nobody has looked for.
    pub searched: String,
}

impl List {
    pub fn copied(&self) -> String {
        copied(&self.columns, self.rows.iter().cloned())
    }
}

/// A list for the clipboard: tabs between the cells, CR LF behind each line. A sheet of Excel takes it like that.
pub fn copied(columns: &[Column], rows: impl Iterator<Item = Row>) -> String {
    let titles: Vec<&str> = columns.iter().map(|column| &*column.title).collect();
    let mut table = titles.join("\t") + "\r\n";
    for row in rows {
        let cells: Vec<&str> = row.cells.iter().map(Cell::all).collect();
        table += &cells.join("\t");
        table += "\r\n";
    }
    table
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Page {
    /// Which page of this window it is: one more for each page with other contents, and events carry it back, see `Event`. It stays when only the marks of
    /// the person are other ones: a double click marks a line and opens it with one and the same turn. In `samples` it is 0, so `tests/drawn.rs` sets it to 0
    /// before it compares.
    pub turn: u32,
    /// One of `NAMES` or `NOT_DRAWN`. The window keeps the scroll place while the name stays the same.
    pub name: &'static str,
    pub form: Form,
    pub width: u16, // in points at 100 percent. The height comes from what is in it
    pub title: String,
    pub sign: Sign,
    pub headline: String,
    pub aloud: Option<String>, // what a screen reader says in the place of the headline
    pub lines: Vec<Text>,
    pub excerpt: Vec<Excerpt>,
    pub choices: Vec<Choice>,
    pub chosen: usize,
    pub answers: Vec<Answer>,
    pub list: Option<List>,
    pub small: Vec<Text>, // under the list: the first at the start of the line, the last at its end
    pub tick: Option<Tick>,
    pub foot: Vec<Button>, // links, except `SHOW_IN_FOLDER`: that one is a button
    pub language: Option<(String, Lang)>, // "Language" and the present one, at the end of the last line: `Lang::ALL` to choose from
    pub buttons: Vec<Button>,             // in reading order
    pub main: Option<u16>, // the blue button or answer: the one that Enter presses. It writes only what is clear
    pub close: u16,        // what the X of the window and Esc mean
}

impl Page {
    /// Can a person press this here? A grey button cannot be pressed, and the X always.
    pub fn offers(&self, id: u16) -> bool {
        let buttons = self.buttons.iter().chain(&self.foot);
        let buttons = buttons.filter(|button| button.enabled);
        let links = self.lines.iter().chain(&self.small);
        let links = links.filter_map(|line| line.link.as_ref());
        let mut all = buttons
            .map(|button| button.id)
            .chain(self.answers.iter().map(|answer| answer.id))
            .chain(links.map(|(link, _)| *link))
            .chain(self.list.iter().map(|_| id::LIST))
            .chain([self.close]);
        all.any(|offered| offered == id)
    }

    /// What a screen reader says when the page appears. The box of a question stands behind its answers, and whoever has pressed one hears of it too late.
    pub fn said(&self) -> String {
        let first = self.aloud.as_ref().unwrap_or(&self.headline);
        let lines = self.lines.iter().map(|line| line.text.clone());
        let of_a_question = |_: &&Tick| self.form == Form::Question;
        let tick = self.tick.as_ref().filter(of_a_question);
        let tick = tick.map(|tick| tick.text.replace('&', ""));
        let all = [first.clone()].into_iter().chain(lines).chain(tick);
        all.collect::<Vec<String>>().join("\r\n")
    }
}

/// Pages that no drawing shows. Each of them has the form of one that is drawn.
pub const NOT_DRAWN: [&str; 6] = [
    "decided",   // as `changed-3`: the questions that she has answered
    "opening",   // as `waiting`: a large file is read, or Excel does not answer yet
    "comparing", // as `waiting`: Excel has saved, and there are many rows
    "undone",    // as `written`
    "forget",    // as `remove`
    "removed",   // as `remove`: the last step is left
];

/// The windows and their states that have a picture, in the order of the drawings (`look/01-first-en.png` …).
pub const NAMES: [&str; 27] = [
    "first",
    "home",
    "waiting",
    "changed-3",
    "changed-300",
    "unclear",
    "sorted",
    "columns",
    "back",
    "same",
    "written",
    "ask",
    "ask-alone",
    "alphabet",
    "again",
    "conflict",
    "undo",
    "close-early",
    "close-unwritten",
    "cannot-quote",
    "cannot-rows",
    "cannot-locked",
    "lost",
    "check-after",
    "damage",
    "pc",
    "remove",
];
