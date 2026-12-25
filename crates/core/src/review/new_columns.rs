//! Columns that the CSV does not have. An empty one is no question. A filled one is: every line would get one more field.

use std::collections::BTreeMap;

use super::partners::Partners;
use super::rows::Row;
use crate::*;

pub(crate) struct NewColumn {
    /// In the sheet.
    pub(crate) place: usize,
    pub(crate) title: String,
    /// Its filled cells.
    pub(super) count: usize,
    /// It stands beside the rows of the CSV, and not somewhere further to the right.
    pub(super) can_go_in: bool,
}

impl Review {
    /// Their cells go to their rows.
    pub(super) fn find_new_columns(&self, rows: &mut [Row], partners: &Partners) -> Vec<NewColumn> {
        let mut columns: BTreeMap<usize, Vec<(usize, &Cell)>> = BTreeMap::new();
        for row in &self.sheet.rows {
            for (place, cell) in &row.cells {
                if self.column_at(*place).is_none() {
                    columns.entry(*place).or_default().push((row.row, cell));
                }
            }
        }
        let head = partners.head(self);
        // the first empty column to the right of the CSV. Nothing behind it belongs to the list
        let gap = (self.columns.len()..).find(|place| !columns.contains_key(place));
        let mut found: Vec<NewColumn> = Vec::with_capacity(columns.len());
        for (place, cells) in &columns {
            let is_next = gap.is_none_or(|gap| *place < gap);
            let has_neighbours = cells.iter().any(|(row, _)| !self.is_blank(*row));
            let is_title = |row: usize| Some(row) == head;
            let title = cells.iter().find(|(row, _)| is_title(*row));
            found.push(NewColumn {
                place: *place,
                title: self.shown(title.map(|(_, cell)| *cell)).into_owned(),
                count: cells.len(),
                can_go_in: has_neighbours && is_next,
            });
            let below: Vec<&Cell> = cells
                .iter()
                .filter(|(row, _)| !is_title(*row))
                .map(|(_, cell)| *cell)
                .collect();
            let facts = Facts::new_column(&below);
            for (number, cell) in cells {
                let mut slot = self.slot(Some(*cell), &facts, None, is_title(*number));
                self.doubt_old_result(&mut slot);
                if let Ok(at) = rows.binary_search_by_key(number, |row| row.row)
                    && let Some(row) = rows.get_mut(at)
                {
                    row.more.push((*place, slot));
                }
            }
        }
        found
    }
}
