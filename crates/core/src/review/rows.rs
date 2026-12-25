//! The rows of the sheet, and what is not clear about them. Chapter 10.1 of `docs/core.md`.

use std::cell::LazyCell;
use std::collections::HashSet;

use super::partners::Partners;
use super::slots::{Slot, holds, is_same_text};
use super::*;
use crate::xlsx::Area;

/// A row of the sheet, or an old one of which nothing is left there.
pub(super) struct Row {
    /// Its place in the sheet. An old row that has nothing there any more gets one below all others.
    pub(super) row: usize,
    pub(super) source: Option<usize>,
    /// Certainly this old row.
    pub(super) sure: bool,
    /// So many columns of the CSV belong to it.
    pub(super) width: usize,
    /// The cells that do not hold the value that we put there, with their columns in the CSV.
    pub(super) slots: Vec<(usize, Slot)>,
    /// What stands in columns that the CSV does not have, with their places in the sheet.
    pub(super) more: Vec<(usize, Slot)>,
    /// What is not clear about the whole row.
    pub(super) kind: Option<Kind>,
    /// Empty rows that stand together are one.
    pub(super) count: usize,
    /// It is empty only because its one value moved away: better as it was.
    pub(super) stays: bool,
}

impl Row {
    pub(super) fn new(row: usize, pair: Option<Pair>) -> Row {
        Row {
            row,
            source: pair.map(|pair| pair.old),
            sure: pair.is_some_and(|pair| pair.sure),
            width: 0,
            slots: Vec::new(),
            more: Vec::new(),
            kind: None,
            count: 1,
            stays: false,
        }
    }

    pub(super) fn slot(&self, column: usize) -> Option<&Slot> {
        find(&self.slots, column)
    }

    /// What stands in a new column.
    pub(super) fn more(&self, place: usize) -> Option<&Slot> {
        find(&self.more, place)
    }
}

fn find(slots: &[(usize, Slot)], at: usize) -> Option<&Slot> {
    let found = slots.binary_search_by_key(&at, |(at, _)| *at).ok()?;
    slots.get(found).map(|(_, slot)| slot)
}

/// A formula over several cells, `=SUM(G2:G15)` or `=SUBTOTAL(109,[price])`.
pub(super) fn is_wide(formula: &str) -> bool {
    formula.contains([':', '['])
}

impl Review {
    pub(super) fn rows_of(
        &self,
        partners: &Partners,
        limits: &Limits,
    ) -> Result<Vec<Row>, Refused> {
        let mut swallowed = self.swallowed(limits)?;
        let has_more = |row: &&SheetRow| {
            let mut places = row.cells.iter().map(|(place, _)| *place);
            places.any(|place| self.column_at(place).is_none())
        };
        let beside: HashSet<usize> = self
            .sheet
            .rows
            .iter()
            .filter(has_more)
            .map(|row| row.row)
            .collect();
        let mut below: Vec<usize> = beside
            .iter()
            .copied()
            .filter(|row| *row >= self.found)
            .collect();
        below.sort_unstable();

        let kinds = Kinds::of(self, partners);
        let mut rows: Vec<Row> = Vec::with_capacity(self.found);
        let mut is_behind_a_gap = false;
        for row in (0..self.found).chain(below) {
            let kind = kinds.kind(row, is_behind_a_gap);
            if kind == Some(Kind::BlankRow) {
                is_behind_a_gap |= kinds.last.is_none_or(|last| row > last);
                if let Some(above) = rows.last_mut()
                    && above.kind == kind
                    && above.row + above.count == row
                    && !beside.contains(&row)
                    && !beside.contains(&above.row)
                {
                    above.count += 1;
                    continue;
                }
            }
            swallowed.go_to(row);
            rows.push(self.row(row, kind, partners, &swallowed));
        }
        Ok(rows)
    }

    fn row(
        &self,
        number: usize,
        kind: Option<Kind>,
        partners: &Partners,
        swallowed: &Swallowed,
    ) -> Row {
        let mut row = Row::new(number, partners.pair(number));
        row.kind = kind;
        let source = row.source.and_then(|source| self.table.rows.get(source));
        let fields = source.map_or(0, |source| source.fields.len());
        let least = match row.source {
            Some(_) => fields,
            None => self.style.usual_width,
        };
        let filled = self.cells(number).map(|(column, _)| column + 1).max();
        row.width = filled.unwrap_or(0).max(least);
        let is_title = self.is_title_row(row.source);
        let lost = LazyCell::new(|| swallowed.places(number));
        for &column in &partners.alive {
            if column >= row.width {
                break;
            }
            let cell = self.cell(number, column);
            let put = row.source.map_or(Key::Empty, |old| self.put(old, column));
            if holds(cell, &put) {
                continue;
            }
            let was = row.source.map(|source| self.table.text_at(source, column));
            let mut slot = self.slot(cell, &self.facts[column], was.as_deref(), is_title);
            if let Decision::Write(text) = &slot.decision {
                // 13.50 typed as a text is still 13.50
                if column < fields && was.is_some_and(|was| is_same_text(text, &was)) {
                    continue;
                }
                let place = self.places.now.get(column).copied().flatten();
                if cell.is_none() && place.is_some_and(|place| lost.contains(&place)) {
                    slot.doubt(Kind::Merged);
                } else if is_title && self.sheet.table {
                    slot.doubt(Kind::Titles); // "Format as Table" fills empty titles and changes double ones
                }
            }
            self.doubt_old_result(&mut slot);
            row.slots.push((column, slot));
        }
        row
    }

    pub(super) fn is_title_row(&self, source: Option<usize>) -> bool {
        self.table.titles && source.is_some() && source == self.table.head
    }

    /// Where are the titles?
    pub(super) fn head_of(&self, rows: &[Row], partners: &Partners) -> Head {
        let has_text = |source: &usize| self.table.texts(*source).any(|text| !text.is_empty());
        let first = rows.iter().filter_map(|row| row.source).find(has_text);
        if !self.table.titles || self.old_count == 0 || first == self.table.head {
            Head::Fine
        } else if partners.head(self).is_some() {
            Head::Moved
        } else {
            Head::Gone
        }
    }
}

impl Partners {
    /// The row of the sheet with the titles.
    pub(super) fn head(&self, review: &Review) -> Option<usize> {
        let is_title = |pair: &Option<Pair>| review.is_title_row(pair.map(|pair| pair.old));
        self.pairs.iter().position(is_title)
    }
}

/// Everything that decides whether a row is clear.
struct Kinds<'a> {
    review: &'a Review,
    partners: &'a Partners,
    /// The last row of the sheet that is an old one.
    last: Option<usize>,
    /// The row with the titles.
    head: Option<usize>,
    /// Every row of the list has at least so many filled cells.
    least: usize,
}

impl<'a> Kinds<'a> {
    fn of(review: &'a Review, partners: &'a Partners) -> Kinds<'a> {
        let is_filled = |row: usize, column: usize| !review.table.text_at(row, column).is_empty();
        let count = |row| {
            let columns = partners
                .alive
                .iter()
                .take(review.old_length(row, &partners.alive));
            columns.filter(|column| is_filled(row, **column)).count()
        };
        let filled = (review.table.first()..review.old_count).map(count);
        Kinds {
            review,
            partners,
            last: partners.pairs.iter().rposition(Option::is_some),
            head: partners.head(review),
            least: filled.filter(|count| *count > 0).min().unwrap_or(0),
        }
    }

    /// `is_behind_a_gap`: an empty row stands between the last old row and this one.
    fn kind(&self, row: usize, is_behind_a_gap: bool) -> Option<Kind> {
        let is_blank = self.review.is_blank(row);
        if let Some(pair) = self.partners.pair(row) {
            let length = self.review.old_length(pair.old, &self.partners.alive);
            let mut columns = self.partners.alive.iter().take(length);
            let was_filled = |column| self.review.put(pair.old, column) != Key::Empty;
            return if is_blank && columns.any(|column| was_filled(*column)) {
                Some(Kind::EmptiedRow)
            } else {
                let is_shifted = self.partners.shifted.contains(&row);
                is_shifted.then_some(Kind::ShiftedRow)
            };
        }
        let is_above = self.head.is_some_and(|head| row < head);
        if is_blank {
            Some(Kind::BlankRow)
        } else if self.has_total(row) {
            Some(Kind::TotalRow)
        } else if is_behind_a_gap || is_above || self.is_titles(row) || self.is_nearly_empty(row) {
            Some(Kind::LooseRow)
        } else {
            None
        }
    }

    /// `=SUM(G2:G15)`, or `=UNIQUE(C2:C15)`, which fills more than one row.
    fn has_total(&self, row: usize) -> bool {
        let mut cells = self.review.cells(row);
        cells.any(|(_, cell)| {
            let formula = cell
                .formula
                .as_ref()
                .filter(|formula| is_wide(&formula.text));
            formula.is_some_and(|formula| self.partners.pair(formula.row).is_none())
        })
    }

    /// The titles once more: another list was pasted with them.
    fn is_titles(&self, row: usize) -> bool {
        let Some(head) = self.review.table.head.filter(|_| self.head.is_some()) else {
            return false;
        };
        let mut columns = self.partners.alive.iter();
        columns.all(|column| {
            holds(
                self.review.cell(row, *column),
                &self.review.put(head, *column),
            )
        })
    }

    /// A remark, a total, or a formula that was dragged too far.
    fn is_nearly_empty(&self, row: usize) -> bool {
        let filled = self.review.cells(row).count();
        filled <= 2 && filled * 3 <= self.least
    }
}

/// The cells that merged areas have swallowed. The rows are asked for from above to below.
struct Swallowed {
    /// Those that begin further down. The next one stands at the end.
    areas: Vec<Area>,
    /// Those that have something in this row.
    here: Vec<Area>,
}

impl Swallowed {
    fn go_to(&mut self, row: usize) {
        while let Some(area) = self.areas.pop_if(|area| area.top <= row) {
            self.here.push(area);
        }
        self.here.retain(|area| area.bottom >= row);
    }

    /// Their places in this row. The first cell of an area keeps its value.
    fn places(&self, row: usize) -> HashSet<usize> {
        let places = |area: &Area| {
            let first = (area.top, area.left);
            (area.left..=area.right).filter(move |place| (row, *place) != first)
        };
        self.here.iter().flat_map(places).collect()
    }
}

impl Review {
    /// Only what stands in the rows and columns of the CSV.
    fn swallowed(&self, limits: &Limits) -> Result<Swallowed, Refused> {
        let right = self.columns.len().saturating_sub(1);
        let cut = |area: &Area| Area {
            bottom: area.bottom.min(self.found),
            right: area.right.min(right),
            ..*area
        };
        let mut areas: Vec<Area> = self.sheet.merged.iter().map(cut).collect();
        areas.retain(|area| area.top <= area.bottom && area.left <= area.right);
        let size = |area: &Area| (area.bottom - area.top + 1) * (area.right - area.left + 1);
        if areas.iter().map(size).sum::<usize>() > limits.cells {
            return Err(Refused::TooLarge("the merged cells".into()));
        }
        areas.sort_by_key(|area| std::cmp::Reverse(area.top));
        Ok(Swallowed {
            areas,
            here: Vec::new(),
        })
    }
}
