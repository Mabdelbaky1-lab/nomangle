//! Columns that the CSV does not have. An empty one is no question. A filled one is: every line would get one more field.

use std::collections::BTreeMap;

use super::partners::Partners;
use super::slots::Slot;
use crate::*;

pub(crate) struct NewColumn {
    /// In the sheet.
    pub(crate) place: usize,
    pub(crate) title: String,
    /// Its filled cells.
    pub(super) count: usize,
    /// It stands beside the rows of the CSV, and not somewhere further to the right.
    pub(super) can_go_in: bool,
    facts: Facts,
}

/// The filled cells of a column.
#[derive(Default)]
struct Filled<'a> {
    title: Option<&'a Cell>,
    others: Vec<&'a Cell>,
    /// One of them stands in a row of the CSV.
    has_neighbour: bool,
}

impl Review {
    /// From left to right.
    pub(super) fn find_new_columns(&self, partners: &Partners) -> Vec<NewColumn> {
        let head = partners.head(self);
        let mut columns: BTreeMap<usize, Filled<'_>> = BTreeMap::new();
        for row in &self.sheet.rows {
            let has_neighbour = !self.is_blank(row.row);
            for (place, cell) in &row.cells {
                if self.column_at(*place).is_some() {
                    continue;
                }
                let filled = columns.entry(*place).or_default();
                filled.has_neighbour |= has_neighbour;
                if Some(row.row) == head {
                    filled.title = Some(cell);
                } else {
                    filled.others.push(cell);
                }
            }
        }
        // the first empty column to the right of the CSV. Nothing behind it belongs to the list
        let gap = (self.columns.len()..).find(|place| !columns.contains_key(place));
        let new_column = |(place, filled): (usize, Filled<'_>)| NewColumn {
            place,
            title: self.shown(filled.title).into_owned(),
            count: filled.others.len() + usize::from(filled.title.is_some()),
            can_go_in: filled.has_neighbour && gap.is_none_or(|gap| place < gap),
            facts: Facts::new_column(&filled.others),
        };
        columns.into_iter().map(new_column).collect()
    }

    /// What becomes of a cell when its column goes in. Most columns stay out, and there can be millions of cells: so this is
    /// not decided before.
    pub(super) fn slot_beside(&self, column: &NewColumn, cell: &Cell, is_title: bool) -> Slot {
        let mut slot = self.slot(Some(cell), &column.facts, None, is_title);
        self.doubt_old_result(&mut slot);
        slot
    }
}
