//! Which row of the sheet is which row of the CSV. Chapter 8 of `docs/core.md`.
//!
//! A row has no mark, so every row of the sheet gets the old row that it probably was. One thought
//! decides every doubt: a wrong "nothing was moved" is harmless, because then the file follows the
//! sheet. A wrong "rows were moved" puts a change at a place that nobody touched.

mod lists;
mod order;
mod search;

use std::borrow::Cow;
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pair {
    pub old: usize,
    pub sure: bool,
}

/// A cell as something that can be hashed. A number by its bits: there is no NaN here, and no -0.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key<'a> {
    Empty,
    Number(u64),
    Text(Cow<'a, str>),
    Bool(bool),
    Error(Option<Cow<'a, str>>),
    /// A date in the strict form of the workbook.
    Day(Cow<'a, str>),
}

/// The rows of a table. A value is made when somebody asks for it: two lists of a million rows with
/// all their values would need a gigabyte.
pub trait List {
    /// How many rows there are.
    fn height(&self) -> usize;
    /// No row has a value behind this column.
    fn width(&self) -> usize;
    fn key(&self, row: usize, column: usize) -> Key<'_>;
}

impl List for Vec<Vec<Key<'_>>> {
    fn height(&self) -> usize {
        self.len()
    }

    fn width(&self) -> usize {
        self.iter().map(Vec::len).max().unwrap_or(0)
    }

    fn key(&self, row: usize, column: usize) -> Key<'_> {
        match self.get(row).and_then(|row| row.get(column)) {
            Some(Key::Text(text)) => Key::Text((&**text).into()),
            key => key.cloned().unwrap_or(Key::Empty),
        }
    }
}

/// For every new row the old row that it was. `head`: the old row with the titles.
///
/// This decides which old bytes can be used again, how a change is told, and where a row goes when
/// rows were moved. What is written always comes from the workbook. `sure` decides whether the old
/// text may be offered as an answer.
pub fn match_rows(old: &impl List, new: &impl List, head: Option<usize>) -> Vec<Option<Pair>> {
    let first = head.map_or(0, |head| head + 1);
    let lists = lists::Lists::new(old, new, first);
    let found = search::pairs(&lists);
    let pairs = order::moved_or_typed(&lists, old, found);

    // Or does every row stand where it stood, and only cells were moved? A column that slid down by
    // one row looks like many new rows
    let place = lists.every_row_in_its_place();
    if lists.price(&place).cells < lists.price(&pairs).cells {
        place
    } else {
        pairs
    }
}

/// The first column that names every row from `first` on, with texts or whole numbers: an order
/// number, a product code. Empty rows do not count.
pub fn key_column(list: &impl List, first: usize) -> Option<usize> {
    let width = list.width();
    let is_filled = |row: &usize| (0..width).any(|at| list.key(*row, at) != Key::Empty);
    let rows: Vec<usize> = (first..list.height()).filter(is_filled).collect();
    let can_name = |key: &Key| match key {
        Key::Empty => false,
        Key::Number(bits) => f64::from_bits(*bits).fract() == 0.0,
        _ => true,
    };
    let names_all = |column: &usize| {
        let mut seen = HashSet::new();
        let mut cells = rows.iter().map(|row| list.key(*row, *column));
        cells.all(|key| can_name(&key) && seen.insert(key))
    };
    (0..width).find(names_all).filter(|_| rows.len() > 1)
}

/// The places of the longest rising part: the rows that kept their order. Of equally long ones the
/// one with the smallest last number, then the smallest number before it, and so on.
pub fn longest_rise(numbers: &[usize]) -> Vec<usize> {
    let mut ends: Vec<usize> = Vec::new(); // where the part with 1, 2, 3 numbers ends lowest
    let mut before: Vec<Option<usize>> = Vec::with_capacity(numbers.len());
    for (place, &number) in numbers.iter().enumerate() {
        let shorter = ends.partition_point(|&end| numbers[end] < number);
        before.push(shorter.checked_sub(1).map(|last| ends[last]));
        match ends.get_mut(shorter) {
            Some(end) => *end = place,
            None => ends.push(place),
        }
    }
    let last = ends.last().copied();
    let mut rise: Vec<usize> = std::iter::successors(last, |&place| before[place]).collect();
    rise.reverse();
    rise
}

/// Did somebody sort the rows? `order`: the numbers of the old rows as they stand now. The answer is
/// the first column in which they are in order now and were not before, and whether its highest value
/// stands first.
pub fn sorted_by(old: &impl List, order: &[usize]) -> Option<(usize, bool)> {
    let mut before = order.to_vec();
    before.sort_unstable();
    let sorted = |rows: &[usize], column: usize| {
        Sorted::of(rows.iter().map(|row| Rank::of(old.key(*row, column))))
    };
    (0..old.width()).find_map(|column| {
        let now = sorted(order, column);
        if !now.up && !now.down {
            return None;
        }
        let before = sorted(&before, column);
        if now.up && !before.up {
            Some((column, false))
        } else {
            (now.down && !before.down).then_some((column, true))
        }
    })
}

/// The place of a value in a sorted column of Excel.
#[derive(PartialEq, PartialOrd)]
enum Rank {
    Number(f64),
    Text(String),
    Other,
    Empty,
}

impl Rank {
    fn of(key: Key) -> Rank {
        match key {
            Key::Empty => Rank::Empty,
            Key::Number(bits) => Rank::Number(f64::from_bits(bits)),
            Key::Text(text) => Rank::Text(text.to_lowercase()),
            // the old rows come out of a CSV, and there none of these exists
            Key::Bool(_) | Key::Error(_) | Key::Day(_) => Rank::Other,
        }
    }
}

/// Which way a column is sorted. Both ways, when all its values are equal.
struct Sorted {
    up: bool,
    down: bool,
}

impl Sorted {
    fn of(ranks: impl Iterator<Item = Rank>) -> Sorted {
        let (mut up, mut down) = (true, true);
        let mut ranks = ranks.peekable();
        while let Some(above) = ranks.next()
            && let Some(rank) = ranks.peek()
            && (up || down)
        {
            // Excel puts what is empty below everything, whichever way it sorts
            let empty = *rank == Rank::Empty;
            up &= empty || above <= *rank;
            down &= empty || above >= *rank;
        }
        Sorted { up, down }
    }
}
