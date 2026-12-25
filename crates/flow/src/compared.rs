//! One save of the workbook, compared with the CSV on the disk by the real engine. From here the list and the questions get their [`Facts`].
//!
//! The way of a save: `Review::new` and `Review::result` read the workbook, [`Differences`] puts it beside the disk, `asking::asks` finds the questions, and
//! `listing::Listing` makes the window. When it is written, [`Compared::rows`] is kept beside the new CSV, for the next save.

use nomangle_core::{
    Change, Col, ColName, ColumnSummary, Line, Named, Names, Note, Outcome, Review, Since, listed,
    since, sums,
};

use crate::facts::{Facts, Known, OnDisk};
use crate::folder::Rows;
use crate::names::sha256;
use crate::order::RowOrder;

/// What the new CSV would change in the one on the disk. To find it, every row of both is read, so it is kept as long as its outcome.
pub struct Differences {
    since: Since,
    changed: Vec<(Named, Change)>,
    sums: Vec<ColumnSummary>,
}

impl Differences {
    /// `outcome`: of this review. `disk`: the CSV that was opened, or what we have written since then.
    pub fn new(review: &Review, outcome: &Outcome, disk: &OnDisk<'_>) -> Differences {
        let standing = disk.standing();
        let changed = listed(review, outcome, &standing);
        Differences {
            since: since(&standing, &review.standing(outcome), outcome.open > 0),
            sums: sums(&changed),
            changed,
        }
    }
}

pub struct Compared<'a> {
    review: &'a Review,
    outcome: &'a Outcome,
    disk: &'a OnDisk<'a>,
    names: Names<'a>,
    differences: &'a Differences,
}

impl<'a> Compared<'a> {
    /// All four belong together.
    pub fn new(
        review: &'a Review,
        outcome: &'a Outcome,
        disk: &'a OnDisk<'a>,
        differences: &'a Differences,
    ) -> Compared<'a> {
        Compared {
            review,
            outcome,
            disk,
            names: Names::new(review, outcome),
            differences,
        }
    }

    /// `file`: the name of the CSV.
    pub fn facts<'b>(&'b self, file: &'b str, order: RowOrder) -> Facts<'b> {
        // she knows "Example Pen, blue", and 0104 only when nothing else names the row
        let [key, called] = self.names.columns();
        Facts {
            file,
            shape: self.disk.shape(),
            known: self,
            name: called.or(key),
            disk: self.disk,
            outcome: self.outcome,
            since: &self.differences.since,
            changed: &self.differences.changed,
            sums: &self.differences.sums,
            order,
        }
    }

    /// Which rows and columns the new CSV has. `data`: its bytes. `opened`: the note of the CSV that was opened for the workbook.
    pub fn rows(&self, data: &[u8], opened: &Note) -> Rows {
        let lines = &self.outcome.lines;
        let sources: Vec<Option<usize>> = lines.iter().map(|line| line.source).collect();
        let longest = lines.iter().max_by_key(|line| line.origins.len());
        let columns = longest.map_or(vec![], |line| self.names_of(line));
        Rows::pack(&sha256(data), &opened.sha256, &sources, columns)
    }

    fn names_of(&self, line: &Line) -> Vec<ColName> {
        let new = self.new_columns();
        let name = |column: &Col| match column {
            Col::Old(column) => Some(ColName::Old(*column)),
            new_one => {
                let found = new.iter().find(|(column, _)| column == new_one);
                found.map(|(_, name)| name.clone())
            }
        };
        line.origins.iter().filter_map(name).collect()
    }
}

impl Known for Compared<'_> {
    fn title(&self, column: Col) -> String {
        self.review.title(column)
    }

    fn place(&self, column: Col) -> Option<usize> {
        self.review.place(column)
    }

    fn new_columns(&self) -> Vec<(Col, ColName)> {
        self.review.new_columns().collect()
    }

    fn row(&self, row: Option<usize>, old_row: Option<usize>, changed: Option<Col>) -> Named {
        self.names.of(row, old_row, changed)
    }
}
