//! The save after a writing. Chapter 10.8 of `docs/core.md`.
//!
//! The engine always compares the workbook with the CSV that was *opened*: only that one tells which value we put into which
//! cell. But once something is written, another CSV stands on the disk. What the person sees, and whether anything may be
//! written at all, is measured against that one.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::*;

/// A column that is the same one in every version of the file: an old one by its place, a new one by its title.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum ColName {
    Old(usize),
    New(String),
}

impl ColName {
    /// The names of all new columns of a sheet, from left to right. The second one with the same title is known by title and number,
    /// or a change in one of the two would be written, and the list would say nothing about it.
    pub fn new_ones<'a>(titles: impl IntoIterator<Item = &'a str>) -> Vec<ColName> {
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        let mut name = |title: &'a str| {
            let count = seen.entry(title).or_default();
            *count += 1;
            match *count {
                1 => title.to_owned(),
                more => format!("{title}\0{more}"), // no cell holds a U+0000
            }
        };
        titles
            .into_iter()
            .map(|title| ColName::New(name(title)))
            .collect()
    }

    /// The title of a new column as a person knows it. An old one has its title in the table.
    pub fn title(&self) -> Option<&str> {
        match self {
            ColName::Old(_) => None,
            ColName::New(name) => name.split('\0').next(),
        }
    }

    fn is_new(&self) -> bool {
        matches!(self, ColName::New(_))
    }
}

/// A CSV that we wrote or would write. The rows are looked at where they lie: two copies of a million rows would need two
/// gigabytes.
pub enum Standing<'a> {
    /// The CSV on the disk, or the one that was opened.
    File {
        table: &'a Table,
        /// For every row its row in the opened CSV, or `None` when it was added in Excel.
        sources: Vec<Option<usize>>,
        /// One name for each field of the longest row, from left to right.
        columns: Vec<ColName>,
    },
    /// The new CSV, as the engine has it.
    New {
        lines: &'a [Line],
        columns: HashMap<Col, ColName>,
    },
}

/// Reads a CSV that we wrote with the letters and the separator of the opened one, to which the note belongs.
pub fn open_written(data: Vec<u8>, note: &Note, limits: &Limits) -> Result<Table, Refused> {
    let sha256 = fingerprint(&data);
    let note = Note {
        sha256,
        ..note.clone()
    };
    Table::open(data, Open::Again(&note), limits)
}

/// What stands in a row. Empty fields are left out: a field that is empty and one that is not there say the same.
type Cells<'a> = BTreeMap<&'a ColName, Cow<'a, str>>;

impl Standing<'_> {
    fn count(&self) -> usize {
        match self {
            Standing::File { table, .. } => table.rows.len(),
            Standing::New { lines, .. } => lines.len(),
        }
    }

    fn source(&self, row: usize) -> Option<usize> {
        match self {
            Standing::File { sources, .. } => sources.get(row).copied().flatten(),
            Standing::New { lines, .. } => lines.get(row)?.source,
        }
    }

    /// It was added in Excel, and this row of the file on the disk is the same one.
    fn on_disk(&self, row: usize) -> Option<usize> {
        match self {
            Standing::File { .. } => None,
            Standing::New { lines, .. } => lines.get(row)?.on_disk,
        }
    }

    /// It stands there as it was opened, because a question about it is open.
    fn waits(&self, row: usize) -> bool {
        match self {
            Standing::File { .. } => false,
            Standing::New { lines, .. } => lines.get(row).is_some_and(|line| line.waits),
        }
    }

    fn cells(&self, row: usize) -> Cells<'_> {
        let mut cells: Cells = match self {
            Standing::File { table, columns, .. } => columns.iter().zip(table.texts(row)).collect(),
            Standing::New { lines, columns } => {
                let line = lines.get(row).into_iter();
                let fields = line.flat_map(|line| line.origins.iter().zip(&line.texts));
                let named = fields.filter_map(|(column, text)| columns.get(column).zip(Some(text)));
                named.map(|(name, text)| (name, text.into())).collect()
            }
        };
        cells.retain(|_, text| !text.is_empty());
        cells
    }

    /// The rows that came out of the opened CSV, by their number there.
    fn by_source(&self) -> BTreeMap<usize, usize> {
        let rows = 0..self.count();
        rows.filter_map(|row| Some((self.source(row)?, row)))
            .collect()
    }

    /// The rows that were added in Excel, from top to bottom: their numbers, the old row above each, and what stands in it.
    pub(crate) fn added_rows(&self) -> Vec<(usize, Option<usize>, BTreeMap<ColName, String>)> {
        let mut above = None;
        let row = |row| {
            above = self.source(row).or(above);
            let cells = || {
                let cells = self.cells(row).into_iter();
                cells.map(|(name, text)| (name.clone(), text.into_owned()))
            };
            let is_added = self.source(row).is_none();
            is_added.then(|| (row, above, cells().collect()))
        };
        (0..self.count()).filter_map(row).collect()
    }

    /// The new columns in which something stands.
    fn new_columns(&self) -> BTreeSet<ColName> {
        let has_new_ones = match self {
            Standing::File { columns, .. } => columns.iter().any(ColName::is_new),
            Standing::New { columns, .. } => columns.values().any(ColName::is_new),
        };
        let rows = 0..if has_new_ones { self.count() } else { 0 };
        let mut names = BTreeSet::new();
        for row in rows {
            names.extend(self.cells(row).into_keys().filter(|name| name.is_new()));
        }
        names.into_iter().cloned().collect()
    }
}

/// What a new CSV would change in the one that stands on the disk.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Since {
    /// Old row, column, text on the disk, new text.
    pub changed: Vec<(usize, ColName, String, String)>,
    /// Rows of the new CSV that the disk does not have.
    pub added: Vec<usize>,
    /// Rows of the disk that the new CSV does not have.
    pub removed: Vec<usize>,
    pub columns_in: Vec<ColName>,
    pub columns_out: Vec<ColName>,
    /// The rows that both files have follow each other in another order.
    pub moves_rows: bool,
    /// Something that is on the disk already would go back to the opened state, only because a question is open. Then nothing
    /// may be written.
    pub takes_back: bool,
}

impl Since {
    /// Nothing changed, came or went. When the bytes are other ones all the same, only the order of the rows is new, or a question is open
    /// about every value of a new column.
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty()
            && self.added.is_empty()
            && self.removed.is_empty()
            && self.columns_in.is_empty()
            && self.columns_out.is_empty()
    }
}

/// `disk`: the CSV on the disk now. `new`: the one that we would write. `open`: is a question open?
pub fn since(disk: &Standing, new: &Standing, open: bool) -> Since {
    let (was, now) = (disk.by_source(), new.by_source());
    let (columns_was, columns_now) = (disk.new_columns(), new.new_columns());
    let mut out = Since {
        columns_in: columns_now.difference(&columns_was).cloned().collect(),
        columns_out: columns_was.difference(&columns_now).cloned().collect(),
        ..Since::default()
    };

    let mut pairs: Vec<(usize, usize)> = vec![]; // the same row in both
    for (source, &before) in &was {
        let Some(&after) = now.get(source) else {
            out.removed.push(before);
            continue;
        };
        pairs.push((before, after));
        for (name, old, text) in different_cells(&disk.cells(before), &new.cells(after)) {
            out.takes_back |= new.waits(after);
            // A column that comes or goes is one line for the person, not one for each cell
            if !out.columns_in.contains(name) && !out.columns_out.contains(name) {
                let cell = (*source, name.clone(), old.to_owned(), text.to_owned());
                out.changed.push(cell);
            }
        }
    }
    for (source, &row) in &now {
        if !was.contains_key(source) {
            out.added.push(row);
            out.takes_back |= new.waits(row);
        }
    }

    // Rows from Excel have no number, only their contents. Which one of equal rows it is, says the engine
    let from_excel = |standing: &Standing| {
        let rows = 0..standing.count();
        let rows = rows.filter(|row| standing.source(*row).is_none());
        rows.collect::<Vec<usize>>()
    };
    let mut free: BTreeMap<Cells, Vec<usize>> = BTreeMap::new();
    for row in from_excel(disk).into_iter().rev() {
        free.entry(disk.cells(row)).or_default().push(row);
    }
    let mut others = vec![];
    for row in from_excel(new) {
        let equal = free.get_mut(&new.cells(row)).zip(new.on_disk(row));
        let same = equal.and_then(|(equal, before)| {
            let at = equal.iter().rposition(|row| *row == before)?;
            Some(equal.remove(at))
        });
        match same {
            Some(before) => pairs.push((before, row)),
            None => others.push(row),
        }
    }
    for row in others {
        match free.get_mut(&new.cells(row)).and_then(Vec::pop) {
            Some(before) => pairs.push((before, row)),
            None => out.added.push(row),
        }
    }
    pairs.sort_unstable();
    out.moves_rows = !pairs.iter().map(|(_, after)| after).is_sorted();
    let gone: Vec<usize> = free.into_values().flatten().collect();
    out.takes_back = open && (out.takes_back || !gone.is_empty() || !out.columns_out.is_empty());
    out.removed.extend(gone);
    out.added.sort_unstable();
    out.removed.sort_unstable();
    out
}

/// Column, old text, new text.
fn different_cells<'a>(old: &'a Cells, new: &'a Cells) -> Vec<(&'a ColName, &'a str, &'a str)> {
    if old == new {
        return vec![];
    }
    let names: BTreeSet<&ColName> = old.keys().chain(new.keys()).copied().collect();
    let text = |cells: &'a Cells, name| cells.get(name).map_or("", |text| &**text);
    let cells = names
        .into_iter()
        .map(|name| (name, text(old, name), text(new, name)));
    cells.filter(|(_, old, new)| old != new).collect()
}

impl Review {
    /// The new CSV, to be compared with the one on the disk.
    pub fn standing<'a>(&self, outcome: &'a Outcome) -> Standing<'a> {
        Standing::New {
            lines: &outcome.lines,
            columns: self.names_of_columns(),
        }
    }

    pub(crate) fn names_of_columns(&self) -> HashMap<Col, ColName> {
        let old = (0..self.table.width).map(|column| (Col::Old(column), ColName::Old(column)));
        old.chain(self.new_columns()).collect()
    }

    /// The opened CSV: it stands on the disk until something is written.
    pub fn opened(&self) -> Standing<'_> {
        Standing::File {
            table: &self.table,
            sources: (0..self.table.rows.len()).map(Some).collect(),
            columns: (0..self.table.width).map(ColName::Old).collect(),
        }
    }

    /// Where this column stands in the sheet now, or `None` when it was deleted.
    pub fn place(&self, column: Col) -> Option<usize> {
        match column {
            Col::Old(column) => self.places.now.get(column).copied().flatten(),
            Col::New(place) => Some(place),
        }
    }

    /// Every column that the CSV does not have, from left to right.
    pub fn new_columns(&self) -> impl Iterator<Item = (Col, ColName)> {
        let titles = self.extra.iter().map(|column| column.title.as_str());
        let places = self.extra.iter().map(|column| Col::New(column.place));
        places.zip(ColName::new_ones(titles))
    }
}
