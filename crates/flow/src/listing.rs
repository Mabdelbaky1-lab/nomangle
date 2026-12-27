//! The list of changes: the window after every save. Chapter 11 of `docs/core.md`.
//!
//! It is made anew after each save, so it can never say something about an older one.

use std::cmp::Reverse;

use nomangle_core::{Col, ColumnSummary, Notice, Step};

use crate::asking::{self, Ask};
use crate::facts::Facts;
use crate::lines::{self, Entry, Group, entries};
use crate::numbers::Numbers;
use crate::order::{Moved, RowOrder};
use crate::page::{
    self, Button, Cell, Column, ColumnKind, List, Page, Row, RowKind, Text, Tone, id,
};
use crate::pages::{always, harmless};
use crate::texts::{Words, isolated, number, shown};

/// With more changes than this nobody reads every line: there is a sum for each column, and a box to search in.
const FEW: usize = 30;

/// The list after one save, in one language. It holds all its lines, so a search does not have to look at the file again.
pub struct Listing {
    w: Words,
    page: Page, // without its lines and without the box
    columns: Vec<Column>,
    /// Empty when there is only one group: that needs no heading.
    headings: Vec<(Group, String)>,
    entries: Vec<Entry>,
    shown: Shown,
    pub news: News,
    /// Nothing in it needs a person. Only then may it be written without a click, when the box is ticked and the CSV on the disk is ours.
    pub is_plain: bool,
}

/// What is new in one save. The headline, the main button and the question of a window that closes say the same.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct News {
    pub numbers: Numbers,
    /// What stands in another order than in the file.
    pub moved: Option<Moved>,
    /// So many questions are open.
    pub asks: usize,
    /// Every difference has its line, and nothing that is written already would go back by itself. Without that nothing is ever written.
    pub is_right: bool,
}

impl News {
    fn of(facts: &Facts<'_>, numbers: Numbers, asks: usize) -> News {
        News {
            numbers,
            moved: facts.moved(),
            asks,
            is_right: facts.outcome.csv.is_some()
                && facts.are_complete()
                && !facts.since.takes_back,
        }
    }

    /// Nothing is new but an order.
    pub fn only_moved(&self) -> Option<Moved> {
        let is_empty = self.numbers.all() == 0 && self.asks == 0;
        self.moved.filter(|_| is_empty)
    }

    pub fn can_be_written(&self) -> bool {
        self.is_right && (self.numbers.all() > 0 || self.only_moved().is_some())
    }

    /// The parts of the headline.
    pub fn parts(&self, w: Words) -> Vec<String> {
        let mut parts = self.numbers.parts(w);
        match self.only_moved() {
            Some(Moved::Rows) => parts.push(w.t("part.order", &[])),
            Some(Moved::Columns) => parts.push(w.t("part.order-columns", &[])),
            None if self.asks == 0 => {}
            None => parts.push(w.n("part.asks", self.asks)),
        }
        parts
    }

    /// The main button comes first. While a question is open it leads there: a person who sees "2 questions" looks for the answers among the buttons, and not
    /// in a sentence above the list. The button that writes says how much, and it is grey when nothing may be written. Without anything to write it is not there.
    pub fn buttons(&self, w: Words) -> Vec<Button> {
        let label = match self.only_moved() {
            Some(_) => w.t("changed.write.order", &[]),
            None => w.n("changed.write", self.numbers.all()),
        };
        let write = Button::new(id::MAIN, label).when(self.can_be_written());
        let answer = || Button::new(id::DECIDE, w.n("changed.answer", self.asks));
        let answer = (self.asks > 0).then(answer);
        let write = (self.asks == 0 || self.numbers.all() > 0).then_some(write);
        answer.into_iter().chain(write).collect()
    }
}

/// One line of the window.
enum Seen<'a> {
    Heading(&'a str),
    Entry(&'a Entry),
}

impl Seen<'_> {
    fn question(&self) -> Option<usize> {
        match self {
            Seen::Heading(_) => None,
            Seen::Entry(entry) => entry.ask,
        }
    }

    fn is_question(&self) -> bool {
        self.question().is_some()
    }
}

impl Listing {
    /// `is_first`: this person has never seen such a list before.
    pub fn new(w: Words, facts: &Facts<'_>, asks: &[Ask<'_>], is_first: bool) -> Listing {
        let hers = facts.hers();
        let numbers = hers.numbers();
        let entries = entries(w, facts, &hers, asks);
        let shown = Shown {
            names: facts.name.is_some(),
            notes: entries.iter().any(|entry| !entry.cells[5].text.is_empty()),
        };
        let needs_a_look = entries.iter().any(|entry| entry.group == Group::First);
        let news = News::of(facts, numbers, asks.len());
        let first = entries.iter().filter(|entry| entry.group == Group::First);
        Listing {
            w,
            page: around(w, facts, news, shown, first.count(), is_first),
            columns: shown.columns(w, facts),
            headings: headings(w, &entries, asks.len(), numbers),
            entries,
            shown,
            news,
            is_plain: news.can_be_written()
                && news.moved.is_none()
                && asks.is_empty()
                && facts.outcome.warnings.is_empty()
                && !needs_a_look,
        }
    }

    /// `is_always`: the box "Always write this file without asking" is ticked. `search`: what stands in the search box.
    pub fn page(&self, is_always: bool, search: &str) -> Page {
        let seen = self.seen(search);
        let list = List {
            columns: self.columns.clone(),
            selected: seen.iter().position(Seen::is_question),
            search: (self.entries.len() > FEW).then(|| self.w.t("changed.find", &[])),
            searched: search.to_owned(),
            rows: seen.iter().map(|line| self.row(line)).collect(),
        };
        Page {
            list: (!self.entries.is_empty()).then_some(list),
            tick: Some(always(self.w, is_always)),
            ..self.page.clone()
        }
    }

    /// The question that Enter opens on this line, while the same text stands in the search box. As long as the person has selected
    /// no line, it is the one that the page selects: the first question.
    pub fn question(&self, search: &str, line: Option<usize>) -> Option<usize> {
        let seen = self.seen(search);
        let line = line.or_else(|| seen.iter().position(Seen::is_question))?;
        seen.get(line)?.question()
    }

    /// The whole list for the clipboard, also when only a part of it is found.
    pub fn copied(&self) -> String {
        let rows = self.seen("");
        page::copied(&self.columns, rows.iter().map(|line| self.row(line)))
    }

    /// The lines that hold this text, each group under its heading.
    fn seen(&self, search: &str) -> Vec<Seen<'_>> {
        let search = search.trim().to_lowercase();
        let has_it = |cell: &Cell| cell.all().to_lowercase().contains(&search);
        let (mut seen, mut group) = (Vec::new(), None);
        for entry in &self.entries {
            if !entry.cells.iter().any(has_it) {
                continue;
            }
            if group.replace(entry.group) != Some(entry.group) {
                let heading = self
                    .headings
                    .iter()
                    .find(|(group, _)| *group == entry.group);
                seen.extend(heading.map(|(_, heading)| Seen::Heading(heading)));
            }
            seen.push(Seen::Entry(entry));
        }
        seen
    }

    fn row(&self, line: &Seen<'_>) -> Row {
        match line {
            Seen::Heading(heading) => Row::new(RowKind::Group, vec![Cell::ours(*heading)]),
            Seen::Entry(entry) => {
                let cells = self.shown.only(entry.cells.clone());
                Row::new(entry.kind, cells.collect())
            }
        }
    }
}

/// How many lines belong under each heading. A search finds fewer, but the numbers stay.
fn headings(w: Words, entries: &[Entry], asks: usize, numbers: Numbers) -> Vec<(Group, String)> {
    let first = entries.iter().filter(|entry| entry.group == Group::First);
    let first = first.count();
    let groups = [
        (Group::Asks, "changed.group.asks", asks),
        (Group::First, "changed.group.first", first),
        (
            Group::Rest,
            "changed.group.rest",
            numbers.all().saturating_sub(first),
        ),
    ];
    let filled: Vec<_> = groups.into_iter().filter(|(_, _, n)| *n > 0).collect();
    if filled.len() < 2 {
        return vec![];
    }
    let filled = filled.into_iter();
    filled
        .map(|(group, key, n)| (group, w.t(key, &[("n", &number(n))])))
        .collect()
}

/// Everything around the list.
///
/// `first`: so many lines stand under "Look at these first".
fn around(
    w: Words,
    facts: &Facts<'_>,
    news: News,
    shown: Shown,
    first: usize,
    is_first: bool,
) -> Page {
    let numbers = news.numbers;
    let is_long = numbers.cells > FEW;
    let parts = news.parts(w);

    let mut lines = vec![first_line(w, facts, news.asks)];
    lines.extend(order_line(w, facts));
    lines.extend(facts.outcome.warnings.iter().map(|one| notice(w, one)));
    lines.extend(sums(w, facts, is_long));

    let mut small = vec![w.s("changed.form", &[("form", &facts.shape.said(w))])];
    small.extend(facts.outcome.notes.iter().map(|one| notice(w, one)));
    small.extend(is_first.then(|| w.s("note.look", &[])));
    let answered = asking::decided(facts.outcome).len();
    if answered > 0 {
        let n = number(answered);
        small.push(w.link("changed.decided", &[("n", &n)], id::ANSWERS));
    }
    if news.only_moved().is_none() {
        // stands at the other end of the line
        small.push(Text::all_link(w.t("b.copy", &[]), id::COPY));
    }
    let mut buttons = news.buttons(w);
    let main = buttons.first().map(|button| button.id);
    buttons.push(harmless(w, "b.later"));
    // whoever hears the window presses Enter, and does not see that something stands on top
    let look = (first > 0).then(|| w.t("changed.first.aloud", &[("n", &number(first))]));
    let aloud: Vec<String> = parts.iter().cloned().chain(look).collect();
    Page {
        name: match () {
            () if facts.since.takes_back => "back",
            () if news.asks > 0 => "unclear",
            () if is_long => "changed-300",
            () if news.moved.is_some() || facts.outcome.moved > 0 => "sorted",
            () if numbers.columns_in + numbers.columns_out > 0 => "columns",
            () => "changed-3",
        },
        width: if shown.notes || is_long { 760 } else { 660 },
        title: w.titled(facts.file),
        headline: w.head(facts.file, &parts),
        aloud: Some(w.head_aloud(&aloud)),
        lines,
        small,
        buttons,
        main,
        close: id::HARMLESS,
        ..Page::default()
    }
}

fn first_line(w: Words, facts: &Facts<'_>, asks: usize) -> Text {
    if facts.since.takes_back {
        w.s("changed.back", &[])
    } else if asks == 0 {
        w.s("changed.body", &[])
    } else {
        w.s("changed.asks", &[])
    }
}

/// Sorting in Excel does not touch the file, unless the person says so here. `None`: nothing has moved.
pub fn order_line(w: Words, facts: &Facts<'_>) -> Option<Text> {
    let has_moved = facts.outcome.moved > 0;
    match (facts.order, facts.outcome.moved_by) {
        // the file has the new order already, and Undo is the way back
        (RowOrder::InTheFile, _) => facts
            .moves_rows()
            .then(|| w.without_link("changed.sorted.new", &[])),
        _ if !has_moved => None,
        (RowOrder::Chosen, _) => Some(w.link("changed.sorted.new", &[], id::ORDER)),
        (RowOrder::Old, Some((column, _))) => {
            let col = shown(&facts.known.title(Col::Old(column)));
            Some(w.link("changed.sorted", &[("col", &col)], id::ORDER))
        }
        (RowOrder::Old, None) => Some(w.link("changed.moved", &[], id::ORDER)),
    }
}

/// What else a person should know. The ones that need a person stand above the list, the others below it.
fn notice(w: Words, notice: &Notice) -> Text {
    let key = format!("note.{}", notice.code());
    match notice {
        Notice::Formulas(n)
        | Notice::HiddenRows(n)
        | Notice::OtherSheets(n)
        | Notice::FirstQuotes(n)
        | Notice::FirstBreaks(n)
        | Notice::FirstLetters(n) => w.s(&key, &[("n", &number(*n))]),
        Notice::EqualRows(n) => warning(w.s(&key, &[("n", &number(*n))])),
        Notice::ManyRemoved(n, total) | Notice::MostChanged(n, total) => {
            warning(w.s(&key, &[("n", &number(*n)), ("total", &number(*total))]))
        }
        Notice::CopyDiffers(name) => warning(w.s(&key, &[("name", &shown(name))])),
    }
}

fn warning(line: Text) -> Text {
    line.toned(Tone::Warning)
}

// ---- one line for a whole column ----

/// The three columns with the most changes. A few changes in a column are read faster one by one, and while something would go back by itself, the sums count
/// what is not hers.
fn sums(w: Words, facts: &Facts<'_>, is_long: bool) -> Vec<Text> {
    const A_FEW: usize = 3;
    if !is_long || facts.since.takes_back {
        return vec![];
    }
    let sums = facts.sums.iter().filter(|sum| sum.count > A_FEW);
    let mut sums: Vec<&ColumnSummary> = sums.collect();
    sums.sort_by_key(|sum| Reverse(sum.count));
    let lines = sums.into_iter().take(3).map(|sum| {
        let col = shown(&facts.known.title(sum.column));
        let parts = parts_of(w, sum).join(&w.t("form.join", &[]));
        let values = [("col", &*col), ("parts", &*parts)];
        w.s("changed.sum", &values).toned(Tone::Strong)
    });
    lines.collect()
}

fn parts_of(w: Words, sum: &ColumnSummary) -> Vec<String> {
    let value = |text: &str| match text {
        "" => w.t("changed.empty", &[]),
        text => shown(text),
    };
    let became = |key: &str, (old, new, n): &(String, String, usize)| {
        let values = [
            ("old", &*value(old)),
            ("new", &*value(new)),
            ("n", &*number(*n)),
        ];
        w.t(key, &values)
    };
    // three different changes or fewer: this says everything
    if !sum.same.is_empty() {
        let same = sum.same.iter();
        return same.map(|same| became("changed.sum.same", same)).collect();
    }
    let counted = |key: &str, n: usize| (n > 0).then(|| w.t(key, &[("n", &number(n))]));
    let step = sum.step.as_ref().map(|step| step_line(w, step, sum.count));
    let part = sum
        .part
        .as_ref()
        .map(|part| became("changed.sum.part", part));
    let parts = [
        counted("changed.sum.up", sum.up),
        counted("changed.sum.down", sum.down),
        step,
        part,
        counted("changed.sum.filled", sum.filled),
        counted("changed.sum.emptied", sum.emptied),
    ];
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    match parts.is_empty() {
        true => counted("changed.sum.n", sum.count).into_iter().collect(),
        false => parts,
    }
}

/// `+5%` or `-0.50`. "All" is said only when it is true for every changed cell.
fn step_line(w: Words, step: &Step, count: usize) -> String {
    let (size, unit, n) = match step {
        Step::Percent(size, n) => (size, "%", *n),
        Step::Amount(size, n) => (size, "", *n),
    };
    let sign = if size.starts_with('-') { "" } else { "+" };
    let step = isolated(&format!("{sign}{size}{unit}"));
    let key = match n == count {
        true => "changed.sum.all",
        false => "changed.sum.most",
    };
    w.t(key, &[("step", &step)])
}

// ---- what she has answered ----

/// The questions with an answer, each with what the CSV has, what Excel shows, and what she has said. `selected`: a line.
pub fn decided(w: Words, facts: &Facts<'_>, answered: &[Ask<'_>], selected: Option<usize>) -> Page {
    let rows = lines::decided(w, facts, answered);
    let shown = Shown {
        names: facts.name.is_some(),
        notes: true,
    };
    let mut columns = shown.columns(w, facts);
    let titles = [w.t("decided.excel", &[]), w.t("decided.answer", &[])];
    for (column, title) in columns.iter_mut().rev().zip(titles.into_iter().rev()) {
        column.title = title;
    }
    let rows = rows
        .into_iter()
        .map(|cells| Row::new(RowKind::Plain, shown.only(cells).collect()));
    Page {
        name: "decided",
        width: 760,
        title: w.titled(facts.file),
        headline: w.t("decided.head", &[("file", &isolated(facts.file))]),
        lines: vec![w.s("decided.body", &[])],
        list: Some(List {
            columns,
            rows: rows.collect(),
            selected: Some(selected.unwrap_or(0)),
            ..List::default()
        }),
        buttons: vec![
            Button::new(id::MAIN, w.t("decided.again", &[])),
            harmless(w, "b.close"),
        ],
        main: Some(id::MAIN),
        close: id::HARMLESS,
        ..Page::default()
    }
}

// ---- the columns of the list ----

/// Some files have no column that names its rows, and some lists have no notes. Then these two columns are left out.
#[derive(Clone, Copy)]
struct Shown {
    names: bool,
    notes: bool,
}

impl Shown {
    fn columns(self, w: Words, facts: &Facts<'_>) -> Vec<Column> {
        let shares: &[u16] = match (self.names, self.notes) {
            (true, true) => &[7, 32, 12, 13, 13, 23],
            (true, false) => &[8, 37, 17, 19, 19],
            (false, true) => &[8, 20, 22, 22, 28],
            (false, false) => &[10, 28, 31, 31],
        };
        let name = facts.name.map(|name| facts.known.title(Col::Old(name)));
        let titles = [
            (w.t("changed.row", &[]), ColumnKind::Number),
            (name.unwrap_or_default(), ColumnKind::Plain),
            (w.t("changed.col", &[]), ColumnKind::Plain),
            (w.t("changed.old", &[]), ColumnKind::Plain),
            (w.t("changed.new", &[]), ColumnKind::New),
            (w.t("changed.note", &[]), ColumnKind::Plain),
        ];
        let columns = self.only(titles).zip(shares);
        columns
            .map(|((title, kind), share)| Column::new(title, *share, kind))
            .collect()
    }

    fn only<T>(self, [row, name, column, old, new, note]: [T; 6]) -> impl Iterator<Item = T> {
        let name = self.names.then_some(name);
        let note = self.notes.then_some(note);
        let middle = name.into_iter().chain([column, old, new]);
        [row].into_iter().chain(middle).chain(note)
    }
}
