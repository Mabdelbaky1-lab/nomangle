//! Which row of the sheet is which row of the CSV, before anything is decided about its cells.

use std::collections::{HashMap, HashSet};

use super::slots::holds;
use crate::amounts::loose_numbers;
use crate::number::Fifteen;
use crate::*;

/// So many free rows behind the last known one are tried for a row in which already the first cell moved.
const MOST_TRIED: usize = 20;

/// Cells move by at most so many columns when some of a row are deleted or inserted.
const FARTHEST: usize = 3;

/// The values of the workbook as they were before a whole column was made to numbers or to texts. Only to find the rows:
/// a number among texts counts as the only text that is this number, a text among numbers as its number.
pub(super) struct Before {
    /// For the columns of texts in which numbers stand now: every number that a text could be, and the row of this text.
    /// `None`: two different texts.
    texts: HashMap<usize, HashMap<Fifteen, Option<usize>>>,
}

impl Before {
    pub(super) fn of(review: &Review) -> Before {
        let mut texts = HashMap::new();
        for (column, cell) in (0..review.found).flat_map(|row| review.cells(row)) {
            let is_number = matches!(cell.value, Value::Number(_));
            if is_number && !review.is_number_column(column) && !texts.contains_key(&column) {
                texts.insert(column, numbers_in(&review.table, column));
            }
        }
        Before { texts }
    }

    pub(super) fn key<'a>(
        &self,
        review: &'a Review,
        column: usize,
        cell: Option<&'a Cell>,
    ) -> Key<'a> {
        let was = match cell.map(|cell| &cell.value) {
            Some(Value::Text(text)) if review.is_number_column(column) => {
                as_number(text).map(|(value, _)| Key::number(value))
            }
            Some(Value::Number(value)) => {
                let texts = self.texts.get(&column);
                let row = texts.and_then(|texts| texts.get(&Fifteen::of(*value)));
                let row = row.copied().flatten();
                row.map(|row| review.table.put(row, column).into())
            }
            _ => None,
        };
        was.unwrap_or_else(|| cell.into())
    }
}

fn numbers_in(table: &Table, column: usize) -> HashMap<Fifteen, Option<usize>> {
    let mut found: HashMap<Fifteen, Option<usize>> = HashMap::new();
    for row in table.first()..table.rows.len() {
        for number in loose_numbers(&table.text_at(row, column)) {
            let known = found.entry(number).or_insert(Some(row));
            if known.is_some_and(|known| table.put(known, column) != table.put(row, column)) {
                *known = None;
            }
        }
    }
    found
}

pub(super) struct Partners {
    /// The columns of the CSV that are still there.
    pub(super) alive: Vec<usize>,
    /// For every row of the sheet the old row that it was.
    pub(super) pairs: Vec<Option<Pair>>,
    /// Rows in which a cell was deleted or inserted, and all cells behind it moved with it.
    pub(super) shifted: HashSet<usize>,
}

impl Partners {
    pub(super) fn of(
        review: &Review,
        before: &Before,
        limits: &Limits,
    ) -> Result<Partners, Refused> {
        let alive: Vec<usize> = review.alive().collect();
        let old = Old::of(review, &alive);
        let new = New::of(review, before, &alive);
        // the search needs a place for every row in every column, and one very long row counts for all
        let widest = old.width().max(new.width());
        if (old.height() + new.height()).saturating_mul(widest) > limits.cells.saturating_mul(10) {
            return Err(Refused::TooLarge("rows of very different lengths".into()));
        }
        let mut partners = Partners {
            pairs: match_rows(&old, &new, review.table.head),
            alive,
            shifted: HashSet::new(),
        };
        partners.find_shifted(review);
        Ok(partners)
    }

    pub(super) fn pair(&self, row: usize) -> Option<Pair> {
        self.pairs.get(row).copied().flatten()
    }

    /// The values are the same, but they stand below other titles now. When the first cell moved too, nothing stands where it
    /// stood, and the old row is found here.
    fn find_shifted(&mut self, review: &Review) {
        let mut taken: HashSet<usize> = self.pairs.iter().flatten().map(|pair| pair.old).collect();
        let mut last = None;
        for row in 0..self.pairs.len() {
            let paired = self.pair(row).map(|pair| pair.old);
            last = paired.or(last);
            let is_title = paired.is_some() && paired == review.table.head;
            if is_title || review.is_blank(row) {
                continue;
            }
            let next = last.map_or(0, |last| last + 1);
            let tried = match paired {
                Some(old) if self.has_changed(review, row, old) => old..old + 1,
                Some(_) => continue,
                None => next..review.old_count.min(next + MOST_TRIED),
            };
            let is_free = |old: &usize| !taken.contains(old) && Some(*old) != review.table.head;
            let lengths = tried.clone().map(|old| review.old_length(old, &self.alive));
            let length = review
                .length(row, &self.alive)
                .max(lengths.max().unwrap_or(0));
            let columns = || self.alive.iter().take(length + FARTHEST);
            let now: Vec<Key> = columns()
                .map(|column| review.cell(row, *column).into())
                .collect();
            let far = |old: usize| {
                let put: Vec<Key> = columns().map(|column| review.put(old, *column)).collect();
                moved_by(&put, &now)
            };
            let found = tried
                .filter(|old| paired.is_some() || is_free(old))
                .map(|old| (old, far(old)))
                .find(|(_, far)| *far != 0);
            if let Some((old, far)) = found
                && let Some(pair) = self.pairs.get_mut(row)
            {
                *pair = Some(Pair { old, sure: true });
                taken.insert(old);
                if !review.repairs(old, far) {
                    self.shifted.insert(row);
                }
            }
        }
    }

    /// Cells moved only where at least three hold something else now. Most rows are as they were.
    fn has_changed(&self, review: &Review, row: usize, old: usize) -> bool {
        let length = review
            .length(row, &self.alive)
            .max(review.old_length(old, &self.alive));
        let columns = self.alive.iter().take(length);
        let changed =
            columns.filter(|column| !holds(review.cell(row, **column), &review.put(old, **column)));
        changed.take(3).count() == 3
    }
}

/// The rows of the CSV with the values that we put into the workbook, in the columns that are still there.
pub(super) struct Old<'a> {
    review: &'a Review,
    alive: &'a [usize],
    width: usize,
}

impl<'a> Old<'a> {
    pub(super) fn of(review: &'a Review, alive: &'a [usize]) -> Old<'a> {
        let widths = (0..review.old_count).map(|row| review.old_length(row, alive));
        Old {
            review,
            alive,
            width: widths.max().unwrap_or(0),
        }
    }
}

impl List for Old<'_> {
    fn height(&self) -> usize {
        self.review.old_count
    }

    fn width(&self) -> usize {
        self.width
    }

    fn key(&self, row: usize, column: usize) -> Key<'_> {
        let column = self.alive.get(column);
        column.map_or(Key::Empty, |column| self.review.put(row, *column))
    }
}

/// The rows of the sheet in the same columns.
struct New<'a> {
    review: &'a Review,
    before: &'a Before,
    alive: &'a [usize],
    width: usize,
}

impl<'a> New<'a> {
    fn of(review: &'a Review, before: &'a Before, alive: &'a [usize]) -> New<'a> {
        let widths = (0..review.found).map(|row| review.length(row, alive));
        New {
            review,
            before,
            alive,
            width: widths.max().unwrap_or(0),
        }
    }
}

impl List for New<'_> {
    fn height(&self) -> usize {
        self.review.found
    }

    fn width(&self) -> usize {
        self.width
    }

    fn key(&self, row: usize, column: usize) -> Key<'_> {
        let column = self.alive.get(column);
        let key = |column: &usize| {
            let cell = self.review.cell(row, *column);
            self.before.key(self.review, *column, cell)
        };
        column.map_or(Key::Empty, key)
    }
}

impl Review {
    /// The value that we put into the workbook.
    pub(super) fn put(&self, row: usize, column: usize) -> Key<'_> {
        self.table.put(row, column).into()
    }

    /// So many of these columns has the row in the sheet, up to its last filled cell.
    fn length(&self, row: usize, columns: &[usize]) -> usize {
        let last = self.cells(row).map(|(column, _)| column).max();
        last.map_or(0, |last| columns.partition_point(|column| *column <= last))
    }

    /// So many of them has the row in the CSV.
    pub(super) fn old_length(&self, row: usize, columns: &[usize]) -> usize {
        let fields = self.table.rows.get(row).map_or(0, |row| row.fields.len());
        columns.partition_point(|column| *column < fields)
    }

    /// The old row had a field too many or too few, and the cells moved so far that this is mended now.
    fn repairs(&self, old: usize, far: i32) -> bool {
        let fields = self.table.rows.get(old).map_or(0, |row| row.fields.len());
        let more = fields as i64 - self.style.usual_width as i64;
        let far = i64::from(far);
        0 < far && far <= more || more <= far && far < 0
    }
}
