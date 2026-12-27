//! Where every row stands in the new file. Chapters 10.2 and 10.8 of `docs/core.md`.
//!
//! The file keeps its order, whatever was sorted or moved in Excel. That is easy for a row that it has already. A row that comes from Excel has no number, and at the end
//! of the file it could stand under another invoice or another product. So it stays with the row above it, as long as that one says anything.

use std::collections::{BTreeMap, HashMap};

use super::lines::Draft;
use super::*;

/// The place of a row in the file, from top to bottom.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Place {
    /// The old row above it, or the row itself. `None`: there is no old row above it.
    old: Option<usize>,
    kind: PlaceKind,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum PlaceKind {
    /// The old row itself, or the top of the file.
    Row,
    /// Added in Excel and written before, with its number on the disk.
    Written(usize),
    /// Behind everything that the file has.
    End,
}

impl Place {
    /// The row on the disk, when it was added in Excel and written before.
    pub(super) fn on_disk(self) -> Option<usize> {
        match self.kind {
            PlaceKind::Written(row) => Some(row),
            PlaceKind::Row | PlaceKind::End => None,
        }
    }
}

const TOP: Place = Place {
    old: None,
    kind: PlaceKind::Row,
};

/// What stands in a row that was added in Excel.
pub(super) type AddedCells = BTreeMap<ColName, String>;

/// The rows that were added in Excel and written before, by their contents, from top to bottom.
pub(super) type Written = HashMap<AddedCells, Vec<Place>>;

impl Review {
    /// The CSV that stands on the disk now: it keeps its order, also that of the rows that were added in Excel. Without this call it is the opened one.
    pub fn keep_order_of(&mut self, disk: &Standing<'_>) {
        self.written.clear();
        for (number, old, cells) in disk.added_rows() {
            let place = Place {
                old,
                kind: PlaceKind::Written(number),
            };
            self.written.entry(cells).or_default().push(place);
        }
    }

    /// For every row its place in the file, or `None` when the file does not have it yet.
    ///
    /// Of equal rows that were added in Excel first those that stand below the same old row as in the file, then the others in their order.
    pub(super) fn places_of(
        &self,
        drafts: &[Draft<'_>],
        columns: &[(usize, Col)],
    ) -> Vec<Option<Place>> {
        let mut places: Vec<Option<Place>> = drafts
            .iter()
            .map(|draft| {
                let old = draft.source?;
                Some(Place {
                    old: Some(old),
                    kind: PlaceKind::Row,
                })
            })
            .collect();
        if self.written.is_empty() {
            return places;
        }
        let names = self.names_of_columns();
        let cells = |draft: &Draft<'_>| -> AddedCells {
            let texts = columns.iter().zip(self.texts_of(draft));
            let filled = texts.filter(|(_, text)| !text.is_empty());
            let cells =
                filled.filter_map(|((_, column), text)| Some((names.get(column)?.clone(), text)));
            cells.collect()
        };
        let mut written = self.written.clone();
        let (mut above, mut others) = (None, vec![]);
        for (at, draft) in drafts.iter().enumerate() {
            if draft.source.is_some() {
                above = draft.source;
                continue;
            }
            let cells = cells(draft);
            let Some(equal) = written.get_mut(&cells) else {
                continue;
            };
            match equal.iter().position(|place| place.old == above) {
                Some(same) => places[at] = Some(equal.remove(same)),
                None => others.push((at, cells)),
            }
        }
        for (at, cells) in others {
            let equal = written.get_mut(&cells).filter(|equal| !equal.is_empty());
            places[at] = equal.map(|equal| equal.remove(0));
        }
        places
    }

    /// So many rows of the file stand somewhere else in the sheet, and so many of its rows are there at all.
    pub(super) fn count_moved(&self, places: &[Option<Place>]) -> (usize, usize) {
        let is_shown = |place: &&Place| place.old.is_none_or(|old| old < self.old_count);
        let now: Vec<&Place> = places.iter().flatten().filter(is_shown).collect();
        let mut file = now.clone();
        file.sort_unstable();
        let number = |place: &&Place| file.binary_search(place).unwrap_or_default();
        let numbers: Vec<usize> = now.iter().map(number).collect();
        (now.len() - longest_rise(&numbers).len(), now.len())
    }
}

/// Every row of the file stays where it stands in the file, and a new one goes directly behind the row below which it stands in the sheet.
///
/// In a sheet that was sorted, or in which more than half of the rows moved, that row can be any other one. Then it counts only when both have the same value in the
/// column of the sorting, or when the row below the new one still follows it in the file. Else the new row goes to the end.
///
/// `sorted_by`: the column of the sorting. `is_mixed`: more than half of the rows moved.
pub(super) fn in_old_order<'a>(
    review: &Review,
    drafts: Vec<Draft<'a>>,
    places: Vec<Option<Place>>,
    columns: &[(usize, Col)],
    sorted_by: Option<usize>,
    is_mixed: bool,
) -> Vec<Draft<'a>> {
    let end = Place {
        old: review.old_count.checked_sub(1),
        kind: PlaceKind::End,
    };
    let mut file: Vec<Place> = places.iter().flatten().copied().collect();
    file.sort_unstable();
    let mut below = vec![None; places.len()];
    for at in (1..places.len()).rev() {
        below[at - 1] = places[at].or(below[at]);
    }
    let field =
        sorted_by.and_then(|column| columns.iter().position(|(_, at)| *at == Col::Old(column)));
    let value = |draft: &Draft<'_>| value_of(review.texts_of(draft).get(field?)?);
    let is_together = |above: Place, below: Option<Place>| {
        let next = file.get(file.partition_point(|place| *place <= above));
        below.is_some() && below.as_ref() == next
    };

    let mut at = TOP;
    let mut sorted: Vec<(Place, Draft<'a>)> = Vec::with_capacity(drafts.len());
    for ((draft, place), below) in drafts.into_iter().zip(&places).zip(below) {
        let is_like_the_one_above = || {
            let above = sorted.last().and_then(|(_, above)| value(above));
            above.is_some() && above == value(&draft)
        };
        at = match place {
            Some(place) => *place,
            // titles that were sorted away stand on top of the file, and nothing comes above them
            None if at == TOP && review.head == Head::Moved => end,
            None if !(sorted_by.is_some() || is_mixed) => at,
            None if is_together(at, below) || is_like_the_one_above() => at,
            None => end,
        };
        sorted.push((at, draft));
    }
    sorted.sort_by_key(|(place, _)| *place); // rows with one place stay as they stand in the sheet
    sorted.into_iter().map(|(_, draft)| draft).collect()
}

/// A value as a sorted column of Excel sees it. `None`: an empty cell belongs to nothing.
fn value_of(text: &str) -> Option<Key<'static>> {
    match as_number(text) {
        _ if text.is_empty() => None,
        Some((value, _)) => Some(Key::number(value)),
        None => Some(Key::Text(text.to_lowercase().into())),
    }
}

/// The new rows as they stand in the file. Empty rows that stand together are one entry.
pub(super) fn added_in_order(added: Vec<AddedRow>, drafts: &[Draft<'_>]) -> Vec<AddedRow> {
    let by_row: BTreeMap<usize, AddedRow> = added.into_iter().map(|row| (row.row, row)).collect();
    let mut sorted: Vec<AddedRow> = Vec::with_capacity(by_row.len());
    let mut before = None;
    for draft in drafts {
        let entry = match (draft.source, draft.row) {
            (None, Some(row)) => by_row.range(..=row).next_back().zip(Some(row)),
            _ => None,
        };
        let Some(((first, entry), row)) = entry else {
            before = None;
            continue;
        };
        match sorted.last_mut() {
            Some(last) if before == Some(*first) && last.row + last.count == row => last.count += 1,
            _ => sorted.push(AddedRow {
                row,
                count: 1,
                ..entry.clone()
            }),
        }
        before = Some(*first);
    }
    sorted
}
