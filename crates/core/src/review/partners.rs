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

    pub(super) fn key(&self, review: &Review, column: usize, cell: Option<&Cell>) -> Key {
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
    /// The old rows as we put them into the workbook: a value for each of the columns above, up to the last filled one.
    pub(super) old: Vec<Vec<Key>>,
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
        let old = |row: usize| {
            let fields = review.table.rows.get(row).map_or(0, |row| row.fields.len());
            let columns = alive.iter().take_while(|column| **column < fields);
            cut(columns.map(|column| review.table.put(row, *column).into()))
        };
        let old: Vec<Vec<Key>> = (0..review.old_count).map(old).collect();
        let new = |row| {
            let columns = alive.iter().take(review.length(row, &alive));
            cut(columns.map(|column| before.key(review, *column, review.cell(row, *column))))
        };
        let new: Vec<Vec<Key>> = (0..review.found).map(new).collect();

        // the search needs a place for every row in every column, and one very long row counts for all
        let widest = old.iter().chain(&new).map(Vec::len).max().unwrap_or(0);
        if (old.len() + new.len()).saturating_mul(widest) > limits.cells.saturating_mul(10) {
            return Err(Refused::TooLarge("rows of very different lengths".into()));
        }
        let mut partners = Partners {
            pairs: match_rows(&old, &new, review.table.head),
            alive,
            old,
            shifted: HashSet::new(),
        };
        drop(new);
        partners.find_shifted(review);
        Ok(partners)
    }

    pub(super) fn pair(&self, row: usize) -> Option<Pair> {
        self.pairs.get(row).copied().flatten()
    }

    /// The value that we put into the column at this place of `alive`.
    pub(super) fn put(&self, old: usize, at: usize) -> &Key {
        let row = self.old.get(old);
        row.and_then(|row| row.get(at)).unwrap_or(&Key::Empty)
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
                None => next..self.old.len().min(next + MOST_TRIED),
            };
            let is_free = |old: &usize| !taken.contains(old) && Some(*old) != review.table.head;
            let longest = tried
                .clone()
                .filter_map(|old| self.old.get(old))
                .map(Vec::len)
                .max();
            let length = review.length(row, &self.alive).max(longest.unwrap_or(0)) + FARTHEST;
            let cells = self
                .alive
                .iter()
                .take(length)
                .map(|column| review.cell(row, *column));
            let now: Vec<Key> = cells.map(Key::from).collect();
            let found = tried
                .filter(|old| paired.is_some() || is_free(old))
                .filter_map(|old| Some((old, moved_by(self.old.get(old)?, &now))))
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
        let longest = self.old.get(old).map_or(0, Vec::len);
        let length = review.length(row, &self.alive).max(longest);
        let cells = self.alive.iter().take(length).enumerate();
        let changed =
            cells.filter(|(at, column)| !holds(review.cell(row, **column), self.put(old, *at)));
        changed.take(3).count() == 3
    }
}

/// Without the empty values at the end.
fn cut(keys: impl Iterator<Item = Key>) -> Vec<Key> {
    let mut keys: Vec<Key> = keys.collect();
    let last = keys.iter().rposition(|key| *key != Key::Empty);
    keys.truncate(last.map_or(0, |last| last + 1));
    keys
}

impl Review {
    /// So many of these columns has the row in the sheet, up to its last filled cell.
    fn length(&self, row: usize, columns: &[usize]) -> usize {
        let last = self.cells(row).map(|(column, _)| column).max();
        last.map_or(0, |last| columns.partition_point(|column| *column <= last))
    }

    /// The old row had a field too many or too few, and the cells moved so far that this is mended now.
    fn repairs(&self, old: usize, far: i32) -> bool {
        let fields = self.table.rows.get(old).map_or(0, |row| row.fields.len());
        let more = fields as i64 - self.style.usual_width as i64;
        let far = i64::from(far);
        0 < far && far <= more || more <= far && far < 0
    }
}
