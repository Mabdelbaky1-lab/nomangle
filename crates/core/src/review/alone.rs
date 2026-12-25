//! One column was sorted, or its cells were pushed up or down, and the other columns stayed: the values are all there, but beside
//! other rows. Chapter 9.5 of `docs/core.md`.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::partners::{Before, Partners};
use super::rows::Row;
use super::slots::holds;
use crate::*;

/// Fewer cells of a column can be other ones by accident.
const FEWEST: usize = 3;
/// So many rows up or down are tried.
const FARTHEST: usize = 20;
/// So many deleted or inserted cells can explain a column that slid.
const MOST_STEPS: usize = 10;

/// A cell that is not only made to a number or to a text: it holds another value now.
struct Moved<'a> {
    /// Its place in the list of rows.
    row: usize,
    source: usize,
    value: Key<'a>,
}

struct Columns<'a> {
    review: &'a Review,
    before: &'a Before,
    partners: &'a Partners,
}

impl Review {
    pub(super) fn ask_about_lone_columns(
        &self,
        rows: &mut Vec<Row>,
        partners: &Partners,
        before: &Before,
    ) {
        let mut below = self.table.first()..self.old_count;
        let is_filled = |column: &&usize| {
            below
                .clone()
                .any(|old| self.put(old, **column) != Key::Empty)
        };
        if partners.alive.iter().filter(is_filled).take(2).count() < 2 {
            return; // a list with one column: a value is the whole row
        }
        let columns = Columns {
            review: self,
            before,
            partners,
        };
        let moved = columns.moved_cells(rows);
        // nothing was typed at all: every column still has exactly its old values
        let is_whole = moved.values().any(|cells| cells.len() >= FEWEST) && columns.are_whole();
        let mut lone = HashSet::new();
        for (column, cells) in &moved {
            let is_enough = cells.len() >= FEWEST || is_whole;
            if is_enough && (is_whole || columns.is_alone(*column, cells, rows)) {
                lone.insert(*column);
                for cell in cells {
                    if let Some(row) = rows.get_mut(cell.row) {
                        columns.doubt(row, *column);
                    }
                }
            }
        }
        if !lone.is_empty() {
            columns.look_at_rows_again(rows, &lone);
        }
    }
}

impl<'a> Columns<'a> {
    fn put(&self, row: usize, column: usize) -> Key<'a> {
        self.review.put(row, column)
    }

    /// The value that the cell had before a whole column was made to numbers or to texts.
    fn value(&self, row: usize, column: usize) -> Key<'a> {
        let cell = self.review.cell(row, column);
        self.before.key(self.review, column, cell)
    }

    fn moved_cells(&self, rows: &[Row]) -> BTreeMap<usize, Vec<Moved<'a>>> {
        let mut moved = BTreeMap::new();
        for (at, row) in rows.iter().enumerate() {
            let Some(source) = self.known(row) else {
                continue;
            };
            for (column, _) in &row.slots {
                let value = self.value(row.row, *column);
                if value != self.put(source, *column) {
                    let cells: &mut Vec<Moved> = moved.entry(*column).or_default();
                    cells.push(Moved {
                        row: at,
                        source,
                        value,
                    });
                }
            }
        }
        moved
    }

    /// The old row, when nothing is strange about this one. The titles are no part of the list.
    fn known(&self, row: &Row) -> Option<usize> {
        let source = row.source.filter(|_| row.kind.is_none());
        source.filter(|source| Some(*source) != self.review.table.head)
    }

    /// Does every column have the same values as before, wherever they stand now?
    fn are_whole(&self) -> bool {
        let (old, new) = (self.review.old_count, self.review.found);
        if new > old {
            return false;
        }
        let paired: HashSet<usize> = self
            .partners
            .pairs
            .iter()
            .flatten()
            .map(|p| p.old)
            .collect();
        self.partners.alive.iter().all(|column| {
            let mut count: HashMap<Key, i64> = HashMap::new();
            let put = |old: usize| self.put(old, *column);
            for old in (0..old).filter(|old| !paired.contains(old)) {
                *count.entry(put(old)).or_insert(0) += 1;
            }
            for new in 0..new {
                let old = self.partners.pair(new).map(|pair| put(pair.old));
                if let Some(old) = &old
                    && holds(self.review.cell(new, *column), old)
                {
                    continue;
                }
                if let Some(old) = old {
                    *count.entry(old).or_insert(0) += 1;
                }
                *count.entry(self.value(new, *column)).or_insert(0) -= 1;
            }
            *count.entry(Key::Empty).or_insert(0) -= (old - new) as i64;
            count.values().all(|count| *count == 0)
        })
    }

    fn is_alone(&self, column: usize, cells: &[Moved], rows: &[Row]) -> bool {
        let old: Vec<Key> = (0..self.review.old_count)
            .map(|row| self.put(row, column))
            .collect();
        is_pushed(cells, &old, self.review.table.head)
            || has_the_same_values(cells, &old)
            || self.slid_in_few_steps(column, cells.len(), rows)
    }

    /// Do at most ten deleted or inserted cells explain more than twice as many changed ones? A typed value costs two of them.
    fn slid_in_few_steps(&self, column: usize, changed: usize, rows: &[Row]) -> bool {
        let mut known: Vec<(usize, usize)> = rows
            .iter()
            .filter_map(|row| Some((self.known(row)?, row.row)))
            .collect();
        known.sort_unstable();
        let last = known.iter().map(|(_, row)| *row).max();
        let is_below = |row: &&Row| last.is_none_or(|last| row.row > last);
        let below = rows.iter().filter(is_below).map(|row| row.row);
        // what was pushed out of the list
        let mut below: Vec<Key> = below
            .filter(|row| *row < self.review.found)
            .map(|row| self.value(row, column))
            .collect();
        below.truncate(filled_length(&below));
        let old: Vec<Key> = known
            .iter()
            .map(|(old, _)| self.put(*old, column))
            .collect();
        let mut now: Vec<Key> = known
            .iter()
            .map(|(_, row)| self.value(*row, column))
            .collect();
        let few = |now: &[Key], more: usize| {
            let most = (changed + more).saturating_sub(1) / 2;
            let old = &old[..filled_length(&old)];
            steps(old, now, most.min(MOST_STEPS)).is_some()
        };
        if few(&now[..filled_length(&now)], 0) {
            return true;
        }
        let more = below.len();
        now.extend(below);
        more > 0 && few(&now, more)
    }

    /// All else in the row is as it was: this is the row, though its number is another one.
    fn doubt(&self, row: &mut Row, column: usize) {
        if let Ok(at) = row
            .slots
            .binary_search_by_key(&column, |(column, _)| *column)
            && let Some((_, slot)) = row.slots.get_mut(at)
        {
            slot.doubt(Kind::Alone);
        }
        let Some(source) = row.source.filter(|_| !row.sure) else {
            return;
        };
        let alive = self.partners.alive.iter();
        let same = alive.filter(|column| **column < row.width && row.slot(**column).is_none());
        let has_field = |column: &&usize| match self.review.table.field(source, **column) {
            Some(field) => !field.is_empty(),
            None => !self.review.field_of("", Some(**column), None).is_empty(),
        };
        let filled = self.review.table.texts(source);
        row.sure =
            same.filter(has_field).count() * 2 >= filled.filter(|text| !text.is_empty()).count();
    }

    /// What was pushed below the table is no new row, and a row that lost nothing else is no deleted one.
    fn look_at_rows_again(&self, rows: &mut Vec<Row>, lone: &HashSet<usize>) {
        let had_only_these = |old: usize| {
            let alive = self.partners.alive.iter();
            let mut filled = alive.filter(|column| self.put(old, **column) != Key::Empty);
            filled.all(|column| lone.contains(column))
        };
        for row in rows.iter_mut() {
            let mut cells = self.review.cells(row.row);
            match (row.source, row.kind) {
                (None, None) if cells.all(|(column, _)| lone.contains(&column)) => {
                    row.kind = Some(Kind::LooseRow);
                }
                (Some(old), Some(Kind::EmptiedRow)) => row.stays = had_only_these(old),
                _ => {}
            }
        }
        // the same at the end of the list, where nothing stands any more
        let behind = rows
            .iter()
            .map(|row| row.row + row.count)
            .max()
            .unwrap_or(0);
        let next = rows
            .iter()
            .filter_map(|row| row.source)
            .max()
            .map_or(0, |old| old + 1);
        let is_filled = |old: &usize| self.review.table.texts(*old).any(|text| !text.is_empty());
        let emptied =
            (next..self.review.old_count).filter(|old| is_filled(old) && had_only_these(*old));
        for (place, old) in (behind.max(self.review.found)..).zip(emptied) {
            let mut row = Row::new(place, Some(Pair { old, sure: true }));
            row.kind = Some(Kind::EmptiedRow);
            row.stays = true;
            rows.push(row);
        }
    }
}

/// Four of five cells hold what stood the same number of rows above or below.
fn is_pushed(cells: &[Moved], old: &[Key], head: Option<usize>) -> bool {
    let needed = (cells.len() * 4).max(11).div_ceil(5);
    let stood = |cell: &Moved, from: Option<usize>| {
        let from = from.filter(|from| Some(*from) != head);
        cell.value != Key::Empty && from.and_then(|from| old.get(from)) == Some(&cell.value)
    };
    let fits = |from: &dyn Fn(usize) -> Option<usize>| {
        let (mut found, mut left) = (0, cells.len());
        for cell in cells {
            if found + left < needed {
                return false;
            }
            left -= 1;
            found += usize::from(stood(cell, from(cell.source)));
        }
        found >= needed
    };
    (1..=FARTHEST).any(|far| {
        fits(&|source| source.checked_sub(far)) || fits(&|source| source.checked_add(far))
    })
}

/// Pushed at more than one place: other distances, but still the same values, and many different ones.
fn has_the_same_values(cells: &[Moved], old: &[Key]) -> bool {
    let mut before: HashMap<&Key, usize> = HashMap::new();
    let mut now: HashMap<&Key, usize> = HashMap::new();
    for cell in cells {
        *before
            .entry(old.get(cell.source).unwrap_or(&Key::Empty))
            .or_insert(0) += 1;
        *now.entry(&cell.value).or_insert(0) += 1;
    }
    if before == now {
        return true;
    }
    now.remove(&Key::Empty);
    let total: usize = now.values().sum();
    let both = now
        .iter()
        .map(|(key, count)| before.get(key).map_or(0, |other| *other.min(count)));
    both.sum::<usize>() * 5 >= (total * 4).max(11) && now.len() * 2 >= total
}

/// Without the empty ones at the end.
fn filled_length(keys: &[Key]) -> usize {
    let last = keys.iter().rposition(|key| *key != Key::Empty);
    last.map_or(0, |last| last + 1)
}
