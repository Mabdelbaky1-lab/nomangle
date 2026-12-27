//! The lines of the list, before any of them is searched for or copied. Chapter 11 of `docs/core.md`.
//!
//! Nothing is left out: a change that the list does not show would be written, and nobody would know.

use std::borrow::Cow;
use std::collections::{BTreeSet, HashMap, HashSet};

use nomangle_core::{AddedRow, Change, Col, ColName, Line, LookAt, Named, Waiting};

use crate::asking::{self, About, Ask};
use crate::facts::{Facts, Hers};
use crate::order::RowOrder;
use crate::page::{Cell, RowKind};
use crate::texts::Words;

/// The headings, in their order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    Asks,
    First,
    Rest,
}

/// One line. Its cells: the number of the row, its name, the column, what is in the file, what is new, and a note.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub group: Group,
    pub kind: RowKind,
    pub cells: [Cell; 6],
    /// The question that it opens, by its place in the list of questions.
    pub ask: Option<usize>,
}

/// All lines in the order in which they stand there: by group, and in a group as in the sheet.
pub fn entries(w: Words, facts: &Facts<'_>, hers: &Hers<'_>, asks: &[Ask<'_>]) -> Vec<Entry> {
    let lines = Lines::new(w, facts);
    // of one row: its cells first, and then what is said about the whole row
    let mut clear: Vec<(Place, Entry)> = hers.cells.iter().map(|cell| lines.cell(cell)).collect();
    clear.extend(hers.added.iter().map(|line| lines.added(line)));
    clear.extend(hers.removed.iter().map(|row| lines.removed(*row)));
    clear.sort_by_key(|(place, _)| *place);
    let columns_in = hers.columns_in.iter().map(|name| lines.column_in(name));
    let columns_out = hers.columns_out.iter().map(|name| lines.column_out(name));

    let mut all = lines.questions(asks);
    all.extend(columns_in.chain(columns_out));
    all.extend(clear.into_iter().map(|(_, entry)| entry));
    all.sort_by_key(|entry| entry.group);
    all
}

/// The questions that were answered: the row, its name, the column, what is in the file, what Excel shows, and what she has said.
pub fn decided(w: Words, facts: &Facts<'_>, answered: &[Ask<'_>]) -> Vec<[Cell; 6]> {
    let lines = Lines::new(w, facts);
    let line = |ask: &Ask<'_>| {
        let [row, name, column, old, new, _] = lines.question(0, ask).cells;
        let said = Cell::shown(&asking::answered(w, facts, ask));
        [row, name, column, old, new, said]
    };
    answered.iter().map(line).collect()
}

/// Where a line stands in its group: by the number of its row.
type Place = usize;

struct Lines<'b> {
    w: Words,
    facts: &'b Facts<'b>,
    /// The cells of the opened CSV that are different now. Every other change goes back to it.
    changed: HashSet<(usize, Col)>,
    changed_rows: HashSet<usize>,
    /// The new rows with their reasons for a second look, by their numbers in the sheet.
    new_rows: HashMap<usize, &'b AddedRow>,
    /// New rows that go to the end of the file, although another row stands above them in the sheet: by their numbers there.
    at_the_end: HashSet<usize>,
}

/// The rows that were added in Excel and written before: what stands in them, and how many are the same.
type Written<'b> = HashMap<Vec<Cow<'b, str>>, usize>;

/// Something that waits, with its row in the sheet.
type Waits = (Option<usize>, [Cell; 6]);

impl<'b> Lines<'b> {
    fn new(w: Words, facts: &'b Facts<'b>) -> Lines<'b> {
        let changed = &facts.outcome.changed;
        let added = facts.outcome.added.iter();
        Lines {
            w,
            facts,
            changed: changed
                .iter()
                .map(|change| (change.old_row, change.column))
                .collect(),
            changed_rows: changed.iter().map(|change| change.old_row).collect(),
            new_rows: added.map(|row| (row.row, row)).collect(),
            at_the_end: at_the_end(facts),
        }
    }

    // ---- what is clear ----

    fn cell(&self, (named, change): &(Named, Change)) -> (Place, Entry) {
        let is_old = matches!(change.column, Col::Old(_));
        let goes_back = is_old && !self.changed.contains(&(change.old_row, change.column));
        let (group, kind, note) = match goes_back {
            true => (Group::Rest, RowKind::Plain, self.ours("changed.restored")),
            false => self.reasons(&change.look),
        };
        let column = Cell::shown(&self.facts.known.title(change.column));
        let [old, new] = self.pair(Some(&change.old), &change.new);
        let cells = [number(change.row), self.name(named), column, old, new, note];
        (change.row, entry(group, kind, cells))
    }

    /// A row that the file does not have: a new one, or an old one that is back.
    fn added(&self, line: &Line) -> (Place, Entry) {
        let row = line.row.and_then(|row| self.new_rows.get(&row));
        let (group, kind, mut note) = match row {
            Some(row) => self.reasons_of_a_row(row),
            None => self.reasons(&[]),
        };
        if line
            .source
            .is_some_and(|row| !self.changed_rows.contains(&row))
        {
            note = self.ours("changed.restored");
        }
        if line.row.is_some_and(|row| self.at_the_end.contains(&row)) {
            let parts = [note.text, self.w.t("changed.newrow.end", &[])].into_iter();
            let parts: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
            note = Cell::ours(self.w.joined_by("form.join", &parts));
        }
        let (place, number) = numbered(line.row.or(line.source));
        let named = self.facts.known.row(line.row, line.source, None);
        let cells = [
            number,
            self.name(&named),
            self.ours("changed.newrow"),
            none(),
            self.values(&named, line.texts.iter().map(|text| text.into())),
            note,
        ];
        (place, entry(group, kind, cells))
    }

    /// `row`: on the disk.
    fn removed(&self, row: usize) -> (Place, Entry) {
        let named = self.name_on_the_disk(row);
        let (place, number) = numbered(self.facts.disk.source(row));
        let cells = [
            number,
            self.name(&named),
            self.ours("changed.gonerow"),
            self.values(&named, self.facts.disk.texts(row)),
            none(),
            nothing(),
        ];
        (place, entry(Group::Rest, RowKind::Plain, cells))
    }

    /// One line for the whole column, with its first values.
    fn column_in(&self, name: &ColName) -> Entry {
        let mut columns = self.facts.known.new_columns().into_iter();
        let column = columns.find(|(_, known)| known == name);
        let title = column
            .as_ref()
            .map(|(column, _)| self.facts.known.title(*column));
        let titles = self.facts.disk.titles();
        let lines = self.facts.outcome.lines.iter();
        let below = lines.filter(|line| line.source.is_none() || line.source != titles);
        let texts = below.filter_map(|line| {
            let mut origins = line.origins.iter();
            let place = origins.position(|origin| Some(origin) == column.as_ref().map(|c| &c.0))?;
            line.texts.get(place).map(Cow::from)
        });
        let new = self.several(texts);
        self.column(title.as_deref(), [none(), new], "changed.newcol")
    }

    fn column_out(&self, name: &ColName) -> Entry {
        let old = self.several(self.facts.disk.below(name));
        self.column(name.title(), [old, none()], "changed.gonecol")
    }

    fn column(&self, title: Option<&str>, [old, new]: [Cell; 2], note: &str) -> Entry {
        let title = match title {
            None | Some("") => self.ours("changed.empty"),
            Some(title) => Cell::shown(title),
        };
        let cells = [nothing(), nothing(), title, old, new, self.ours(note)];
        entry(Group::Rest, RowKind::Summary, cells)
    }

    /// Why a line deserves a second look, and in which group it stands for that.
    fn reasons(&self, look: &[LookAt]) -> (Group, RowKind, Cell) {
        self.said(look.iter().map(|look| self.reason(*look)).collect())
    }

    /// A new row has many values. Which one of them is it?
    fn reasons_of_a_row(&self, row: &AddedRow) -> (Group, RowKind, Cell) {
        let is_about_a_column = |look: &&LookAt| row.strange.iter().any(|(_, one)| one == *look);
        let whole = row.look.iter().filter(|look| !is_about_a_column(look));
        let whole = whole.map(|look| self.reason(*look));
        let single = row.strange.iter().map(|(column, look)| {
            let title = self.facts.known.title(*column);
            let values = [("col", &*title), ("parts", &*self.reason(*look))];
            self.w.t("changed.sum", &values)
        });
        self.said(whole.chain(single).collect())
    }

    fn said(&self, reasons: Vec<String>) -> (Group, RowKind, Cell) {
        if reasons.is_empty() {
            return (Group::Rest, RowKind::Plain, nothing());
        }
        let note = self.w.joined_by("form.join", &reasons);
        (Group::First, RowKind::Look, Cell::ours(note))
    }

    fn reason(&self, look: LookAt) -> String {
        let key = format!("why.{}", look.code());
        match look {
            LookAt::High(times) => self.w.n(&key, usize::try_from(times).unwrap_or(usize::MAX)),
            LookAt::Low(times) => self.w.t(&key, &[("n", &times.to_string())]),
            _ => self.w.t(&key, &[]),
        }
    }

    // ---- what waits for an answer ----

    /// Every question, and directly below it what its row lets wait. What waits for no single row stands at the end.
    fn questions(&self, asks: &[Ask<'_>]) -> Vec<Entry> {
        let mut by_row: HashMap<usize, usize> = HashMap::new();
        for (at, ask) in asks.iter().enumerate() {
            for row in ask.items().filter_map(|item| item.row) {
                by_row.entry(row).or_insert(at);
            }
        }
        let mut written = self.written();
        let waiting = self.facts.outcome.waiting.iter();
        let waiting = waiting.flat_map(|waiting| self.waiting(waiting, &mut written));
        let waiting = waiting.map(|(row, cells)| Entry {
            ask: row.and_then(|row| by_row.get(&row)).copied(),
            ..entry(Group::Asks, RowKind::Plain, cells)
        });
        let (mut below, last): (Vec<Entry>, Vec<Entry>) =
            waiting.partition(|entry| entry.ask.is_some());
        below.sort_by_key(|entry| entry.ask);
        let mut below = below.into_iter().peekable();

        let mut all = Vec::with_capacity(asks.len());
        for (at, ask) in asks.iter().enumerate() {
            all.push(self.question(at, ask));
            while let Some(entry) = below.next_if(|entry| entry.ask == Some(at)) {
                all.push(entry);
            }
        }
        all.extend(last);
        all
    }

    fn question(&self, at: usize, ask: &Ask<'_>) -> Entry {
        let item = ask.first;
        let column = ask.question.column;
        let title = column.map(|column| Cell::shown(&self.facts.known.title(column)));
        let [column, old, new] = match ask.about {
            About::Cell => {
                let old = column.and_then(|column| self.facts.in_the_file(item.old_row, column));
                let [old, new] = self.pair(old.as_deref(), &item.now);
                [title.unwrap_or_else(nothing), old, new]
            }
            About::Row => self.whole_row(ask),
            About::Whole => {
                let [old, new] = self.whole_column(ask);
                [title.unwrap_or_else(nothing), old, new]
            }
        };
        let row = item.row.filter(|_| ask.about != About::Whole);
        let named = row.map(|_| {
            self.facts
                .known
                .row(item.row, item.old_row, ask.question.column)
        });
        let cells = [
            row.map_or_else(nothing, number),
            named.map_or_else(nothing, |named| self.name(&named)),
            column,
            old,
            new,
            Cell::ours(asking::note(self.w, self.facts, ask)),
        ];
        Entry {
            ask: Some(at),
            ..entry(Group::Asks, RowKind::Unclear, cells)
        }
    }

    fn whole_row(&self, ask: &Ask<'_>) -> [Cell; 3] {
        let row = ask.first.old_row;
        let old = row.and_then(|row| self.facts.disk.row(row));
        let old = old.map(|row| self.facts.disk.line(row));
        let new = match ask.is_about_an_empty_row() {
            true => "".into(),
            false => ask.shown_now(self.w, self.facts),
        };
        let what = match row {
            None => self.ours("changed.newrow"),
            Some(_) => nothing(),
        };
        let [old, new] = self.pair(old.as_deref(), &new);
        [what, old, new]
    }

    /// The old and the new values of a column that moved alone. A column that is new has none yet: they are not in the CSV.
    fn whole_column(&self, ask: &Ask<'_>) -> [Cell; 2] {
        let has_moved = ask.first.old_row.is_some() && ask.question.column.is_some();
        if !has_moved {
            return [none(), nothing()];
        }
        let old = ask.items().filter_map(|item| {
            let column = ask.question.column?;
            self.facts.in_the_file(item.old_row, column)
        });
        let new = ask.items().map(|item| Cow::from(&item.now));
        [self.several(old), self.several(new)]
    }

    fn written(&self) -> Written<'b> {
        let disk = self.facts.disk;
        let rows = disk.sources().iter().enumerate();
        let mut written = Written::new();
        for (row, _) in rows.filter(|(_, source)| source.is_none()) {
            *written.entry(filled(disk.texts(row))).or_default() += 1;
        }
        written
    }

    /// What is clear and has to wait all the same. Nothing for what the file has already.
    fn waiting(&self, waiting: &'b Waiting, written: &mut Written<'b>) -> Vec<Waits> {
        match waiting {
            Waiting::Cell(change) => self.waiting_cell(change).into_iter().collect(),
            Waiting::Added(row) => self.waiting_rows(row, written),
            Waiting::Removed { old_row, .. } => {
                self.waiting_removal(*old_row).into_iter().collect()
            }
        }
    }

    fn waiting_cell(&self, change: &Change) -> Option<Waits> {
        let old = self.facts.in_the_file(Some(change.old_row), change.column);
        if old.as_deref().unwrap_or_default() == change.new {
            return None;
        }
        let (row, column) = (Some(change.row), Some(change.column));
        let named = self.facts.known.row(row, Some(change.old_row), column);
        let [old, new] = self.pair(old.as_deref(), &change.new);
        let cells = [
            number(change.row),
            self.name(&named),
            Cell::shown(&self.facts.known.title(change.column)),
            old,
            new,
            self.ours("changed.waits"),
        ];
        Some((row, cells))
    }

    /// One line for each row, also when several empty ones stand together. A row of the file stands for one of them only.
    fn waiting_rows(&self, added: &'b AddedRow, written: &mut Written<'b>) -> Vec<Waits> {
        let texts = || added.cells.iter().map(Cow::from);
        let mut is_written = || match written.get_mut(&filled(texts())) {
            Some(count) if *count > 0 => {
                *count -= 1;
                true
            }
            _ => false,
        };
        let rows = (0..added.count).map(|below| added.row + below);
        let rows = rows.filter(|_| !is_written());
        let line = |row| {
            let named = self.facts.known.row(Some(row), None, None);
            let cells = [
                number(row),
                self.name(&named),
                self.ours("changed.newrow"),
                none(),
                self.values(&named, texts()),
                self.ours("changed.waits"),
            ];
            (Some(row), cells)
        };
        rows.map(line).collect()
    }

    fn waiting_removal(&self, old_row: usize) -> Option<Waits> {
        let row = self.facts.disk.row(old_row)?;
        let named = self.facts.known.row(None, Some(old_row), None);
        let cells = [
            number(old_row),
            self.name(&named),
            self.ours("changed.gonerow"),
            self.values(&named, self.facts.disk.texts(row)),
            none(),
            self.ours("changed.waits"),
        ];
        Some((None, cells))
    }

    // ---- cells ----

    fn ours(&self, key: &str) -> Cell {
        Cell::ours(self.w.t(key, &[]))
    }

    fn name(&self, named: &Named) -> Cell {
        match shown_name(named) {
            Some(name) => Cell::shown(name),
            None => nothing(),
        }
    }

    /// As a row is called in the file now, or as it was called in the opened CSV when nothing stands there any more.
    fn name_on_the_disk(&self, row: usize) -> Named {
        let disk = self.facts.disk;
        let source = disk.source(row);
        if source.is_some() && source == disk.titles() {
            return Named::default();
        }
        let column = self.facts.name.map(ColName::Old);
        let name = column.and_then(|column| disk.text(row, &column));
        match name.filter(|name| !name.is_empty()) {
            Some(name) => Named {
                name: Some(name.into_owned()),
                called: None,
            },
            None => self.facts.known.row(None, source, None),
        }
    }

    /// `old`: what is in the file, `None` when the file does not have this cell.
    fn pair(&self, old: Option<&str>, new: &str) -> [Cell; 2] {
        let [short_old, short_new] = Cell::pair(old.unwrap_or_default(), new);
        let old = match old {
            None => none(),
            Some("") => self.ours("changed.empty"),
            Some(_) => short_old,
        };
        let new = match new {
            "" => self.ours("changed.empty"),
            _ => short_new,
        };
        [old, new]
    }

    /// What stands in a row, without its empty cells and without the name that the line says already.
    fn values<'t>(&self, named: &Named, texts: impl Iterator<Item = Cow<'t, str>>) -> Cell {
        let mut filled = filled(texts);
        let said = |text: &Cow<'t, str>| Some(&**text) == shown_name(named);
        if let Some(place) = filled.iter().position(said) {
            filled.remove(place);
        }
        match filled.is_empty() {
            true if shown_name(named).is_none() => self.ours("changed.empty"),
            true => nothing(),
            false => Cell::shown(&filled.join(&self.w.t("form.join", &[]))),
        }
    }

    /// The first different values of a column: enough to know it again.
    fn several<'t>(&self, texts: impl Iterator<Item = Cow<'t, str>>) -> Cell {
        /// So many letters are enough even for the hint that shows the whole cell.
        const ENOUGH: usize = 200;
        let join = self.w.t("form.join", &[]);
        let (mut seen, mut shown) = (HashSet::new(), String::new());
        for text in texts.filter(|text| !text.is_empty()) {
            if seen.contains(&*text) {
                continue;
            }
            if !shown.is_empty() {
                shown += &join;
            }
            if shown.chars().count() > ENOUGH {
                shown += "...";
                break;
            }
            shown += &text;
            seen.insert(text.into_owned());
        }
        match shown.is_empty() {
            true => self.ours("changed.empty"),
            false => Cell::shown(&shown),
        }
    }
}

/// The file keeps its old order, and in a sheet that was sorted the row above a new one can be any other. Then the engine puts the new one at the end of the file
/// (chapter 10.2), and nobody would look for it there.
fn at_the_end(facts: &Facts<'_>) -> HashSet<usize> {
    let lines = &facts.outcome.lines;
    if facts.order != RowOrder::Old || facts.outcome.moved == 0 {
        return HashSet::new();
    }
    let in_the_sheet: BTreeSet<usize> = lines.iter().filter_map(|line| line.row).collect();
    let above = |row: usize| in_the_sheet.range(..row).next_back().copied();
    let is_new: HashSet<usize> = facts.since.added.iter().copied().collect();
    let last_old = lines
        .iter()
        .rposition(|line| line.source.is_some() && line.row.is_some());
    let behind = last_old.map_or(0, |last| last + 1)..lines.len();
    let stands_elsewhere = |at: &usize| {
        let before = at.checked_sub(1).and_then(|before| lines.get(before)?.row);
        let row = lines.get(*at).and_then(|line| line.row);
        is_new.contains(at) && row.is_some_and(|row| above(row) != before)
    };
    let first = behind.clone().find(stands_elsewhere).unwrap_or(behind.end);
    let rows = (first..behind.end).filter(|at| is_new.contains(at));
    rows.filter_map(|at| lines.get(at)?.row).collect()
}

fn entry(group: Group, kind: RowKind, cells: [Cell; 6]) -> Entry {
    Entry {
        group,
        kind,
        cells,
        ask: None,
    }
}

/// A row without its empty cells.
fn filled<'t>(texts: impl Iterator<Item = Cow<'t, str>>) -> Vec<Cow<'t, str>> {
    texts.filter(|text| !text.is_empty()).collect()
}

/// The number that Excel shows at the side.
fn number(row: usize) -> Cell {
    Cell::value((row + 1).to_string())
}

/// The same for a row that is perhaps not in the sheet any more: without a number its line stands last.
fn numbered(row: Option<usize>) -> (Place, Cell) {
    (row.unwrap_or(usize::MAX), row.map_or_else(nothing, number))
}

/// There is no such cell on this side.
fn none() -> Cell {
    Cell::ours("–")
}

fn nothing() -> Cell {
    Cell::value("")
}

fn shown_name(named: &Named) -> Option<&str> {
    named.called.as_deref().or(named.name.as_deref())
}
