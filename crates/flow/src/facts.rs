//! One save of the workbook beside the CSV that stands on the disk. The list (`listing.rs`) and the questions (`asking.rs`) are made from this.
//!
//! The engine compares the workbook with the CSV that was *opened*. After the first writing another one stands on the disk, and what a person reads as "in the
//! file" is always that one. Chapter 10.8 of `docs/core.md`.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use nomangle_core::{
    Change, Col, ColName, ColumnSummary, Line, Named, Outcome, Since, Standing, Table,
};

use crate::numbers::Numbers;
use crate::order::RowOrder;
use crate::shape::Shape;

/// What only the engine can say about the workbook. In a test a small table answers.
pub trait Known {
    /// The title of a column, or its letter in Excel when the title does not say which one it is: `Review::title`.
    fn title(&self, column: Col) -> String;
    /// Where it stands in the sheet now, from 0. `None`: not there any more.
    fn place(&self, column: Col) -> Option<usize>;
    /// The columns that the opened CSV does not have, from left to right, each with the name that it keeps from save to save.
    fn new_columns(&self) -> Vec<(Col, ColName)>;
    /// What a person calls a row, when `changed` is the column that is told about: `Names::of`.
    fn row(&self, row: Option<usize>, old_row: Option<usize>, changed: Option<Col>) -> Named;
}

pub struct Facts<'a> {
    /// The name of the CSV.
    pub file: &'a str,
    pub shape: Shape,
    pub known: &'a dyn Known,
    /// The column that says what a row is, by its number in the opened CSV.
    pub name: Option<usize>,
    pub disk: &'a OnDisk<'a>,
    pub outcome: &'a Outcome,
    /// What the new CSV would change in the one on the disk.
    pub since: &'a Since,
    /// Every changed cell of `since`, with the name of its row and the reasons for a second look.
    pub changed: &'a [(Named, Change)],
    /// One sum for every column with changes, over all of them.
    pub sums: &'a [ColumnSummary],
    pub order: RowOrder,
}

/// What the person has changed, against the CSV on the disk. This is what the list shows, the headline says and the button counts.
pub struct Hers<'a> {
    pub cells: Vec<&'a (Named, Change)>,
    pub added: Vec<&'a Line>,
    /// Their rows on the disk.
    pub removed: Vec<usize>,
    pub columns_in: &'a [ColName],
    pub columns_out: &'a [ColName],
}

impl Hers<'_> {
    pub fn numbers(&self) -> Numbers {
        Numbers {
            cells: self.cells.len(),
            added: self.added.len(),
            removed: self.removed.len(),
            columns_in: self.columns_in.len(),
            columns_out: self.columns_out.len(),
        }
    }
}

impl<'a> Facts<'a> {
    /// While a question is open, its row stands in the new CSV as it was opened. What would go back by that alone is not her work: nothing is written then, the
    /// window asks for the answers first, and the list does not say that she did it.
    pub fn hers(&self) -> Hers<'a> {
        let goes_back = self.since.takes_back;
        let waiting = self.outcome.lines.iter().filter(|line| line.waits);
        let waiting: HashSet<usize> = waiting.filter_map(|line| line.source).collect();
        let is_hers = |old_row: &usize| !(goes_back && waiting.contains(old_row));
        let added = self.since.added.iter();
        let added = added.filter_map(|place| self.outcome.lines.get(*place));
        // a row or a column that was added in Excel and written before can be missing now only because it waits
        let was_there = |row: &usize| !goes_back || self.disk.source(*row).is_some();
        Hers {
            cells: self
                .changed
                .iter()
                .filter(|(_, change)| is_hers(&change.old_row))
                .collect(),
            added: added
                .filter(|line| line.source.as_ref().is_none_or(is_hers))
                .collect(),
            removed: self
                .since
                .removed
                .iter()
                .copied()
                .filter(was_there)
                .collect(),
            columns_in: &self.since.columns_in,
            columns_out: match goes_back {
                true => &[],
                false => &self.since.columns_out,
            },
        }
    }

    /// Has every difference between the disk and the new CSV its line in the list? Anything else is a mistake in this program, and then nothing may be
    /// written: nobody would have seen it.
    pub fn are_complete(&self) -> bool {
        let is_line = |place: &usize| *place < self.outcome.lines.len();
        let is_row = |row: &usize| *row < self.disk.sources.len();
        self.changed.len() == self.since.changed.len()
            && self.since.added.iter().all(is_line)
            && self.since.removed.iter().all(is_row)
    }

    /// What stands in this cell in the file now. `None`: the file does not have this row or this column.
    pub fn in_the_file(&self, old_row: Option<usize>, column: Col) -> Option<Cow<'a, str>> {
        let row = self.disk.row(old_row?)?;
        self.disk.text(row, &self.name_of(column)?)
    }

    /// What stands in this column of the file, below the titles. Nothing when the file does not have the column.
    pub fn column_in_the_file(&self, column: Col) -> impl Iterator<Item = Cow<'a, str>> + use<'a> {
        let disk = self.disk;
        let name = self.name_of(column).into_iter();
        name.flat_map(|name| disk.below(&name))
    }

    fn name_of(&self, column: Col) -> Option<ColName> {
        if let Col::Old(column) = column {
            return Some(ColName::Old(column));
        }
        let mut columns = self.known.new_columns().into_iter();
        columns
            .find(|(new, _)| *new == column)
            .map(|(_, name)| name)
    }

    /// Is the row in the file another one than the one that was opened? Only while a question about it is open: then it stands in the new CSV as it was opened,
    /// so everything that would change there is a difference.
    pub fn is_another_row_now(&self, old_row: usize) -> bool {
        let Some(row) = self.disk.row(old_row) else {
            return true;
        };
        let mut changed = self.since.changed.iter();
        changed.any(|(changed, ..)| *changed == old_row) || self.disk.has_more(row)
    }
}

/// The CSV on the disk. Its rows and columns are known by those of the CSV that was opened for the workbook.
pub struct OnDisk<'a> {
    table: &'a Table,
    sources: &'a [Option<usize>],
    columns: &'a [ColName],
    rows: HashMap<usize, usize>,
}

impl<'a> OnDisk<'a> {
    /// `sources`: for each row its row in the opened CSV, or `None` for one that was added in Excel. `columns`: a name for each field of the longest row.
    pub fn new(
        table: &'a Table,
        sources: &'a [Option<usize>],
        columns: &'a [ColName],
    ) -> OnDisk<'a> {
        let rows = sources.iter().enumerate();
        let rows = rows.filter_map(|(row, source)| Some(((*source)?, row)));
        OnDisk {
            table,
            sources,
            columns,
            rows: rows.collect(),
        }
    }

    /// The same for the engine.
    pub fn standing(&self) -> Standing<'a> {
        Standing::File {
            table: self.table,
            sources: self.sources.to_vec(),
            columns: self.columns.to_vec(),
        }
    }

    pub fn shape(&self) -> Shape {
        Shape::of(self.table)
    }

    pub fn sources(&self) -> &'a [Option<usize>] {
        self.sources
    }

    pub fn columns(&self) -> &'a [ColName] {
        self.columns
    }

    /// Where a row of the opened CSV stands.
    pub fn row(&self, old_row: usize) -> Option<usize> {
        self.rows.get(&old_row).copied()
    }

    pub fn source(&self, row: usize) -> Option<usize> {
        self.sources.get(row).copied().flatten()
    }

    /// The row of the opened CSV that has the titles.
    pub fn titles(&self) -> Option<usize> {
        self.source(self.table.head.filter(|_| self.table.titles)?)
    }

    pub fn texts(&self, row: usize) -> impl Iterator<Item = Cow<'a, str>> + use<'a> {
        self.table.texts(row)
    }

    /// The whole row, with the separator between its fields: as a question shows it.
    pub fn line(&self, row: usize) -> String {
        let texts: Vec<_> = self.texts(row).collect();
        texts.join(&self.table.separator.to_string())
    }

    pub fn separator(&self) -> char {
        self.table.separator
    }

    /// Nothing when the row ends before this column, `None` when no row has it.
    pub fn text(&self, row: usize, column: &ColName) -> Option<Cow<'a, str>> {
        let place = self.columns.iter().position(|name| name == column)?;
        Some(self.table.text_at(row, place))
    }

    /// Every text of a column below the titles.
    pub fn below(&self, column: &ColName) -> impl Iterator<Item = Cow<'a, str>> + use<'a> {
        let place = self.columns.iter().position(|name| name == column);
        let table = self.table;
        place.into_iter().flat_map(move |place| table.below(place))
    }

    /// Something stands in a column that was added in Excel.
    fn has_more(&self, row: usize) -> bool {
        let mut fields = self.columns.iter().zip(self.texts(row));
        fields.any(|(column, text)| matches!(column, ColName::New(_)) && !text.is_empty())
    }
}
