//! Steps 1 to 6: which rows belong together. Every step only looks at the rows that are still free.

use std::cmp::Reverse;
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::ops::Range;

use super::lists::{EMPTY, Grid, Lists};
use super::{Pair, longest_rise};

/// So often the space between two known rows is searched again.
const DEEPEST: usize = 32;
/// More rows than this between two known ones, or with the same value, are not all compared.
const MANY: usize = 64;
/// How many rows with a common value are looked at, up and down from the place of the new row.
const NEAR: usize = 100;
/// So many old rows are offered to one new row.
const OFFERS: usize = 8;

/// A new row and the old row that it was.
type Match = (usize, usize);

pub(super) fn pairs(lists: &Lists) -> Vec<Option<Pair>> {
    let mut search = Search {
        lists,
        pairs: vec![None; lists.new.len()],
        used: vec![false; lists.old.len()],
    };
    search.same_rows();
    search.moved_rows();
    if let Some(name) = lists.name {
        search.by_name(name);
    }
    search.between_neighbours();
    search.most_equal_cells();
    if let Some(name) = lists.name {
        // the same name, though most of the row is new
        search.take_all(search.with_same_name(name), false);
    }
    search.empty_rows();
    if search.only_cells_moved() {
        search.take_all(search.free_new().zip(search.free_old()).collect(), false);
    }
    search.pairs
}

struct Search<'a> {
    lists: &'a Lists,
    pairs: Vec<Option<Pair>>,
    used: Vec<bool>,
}

impl<'a> Search<'a> {
    fn take(&mut self, new: usize, old: usize, sure: bool) {
        self.pairs[new] = Some(Pair { old, sure });
        self.used[old] = true;
    }

    fn take_all(&mut self, matches: Vec<Match>, sure: bool) {
        for (new, old) in matches {
            self.take(new, old, sure);
        }
    }

    fn are_free(&self, new: usize, old: usize) -> bool {
        self.pairs[new].is_none() && !self.used[old]
    }

    fn free_new(&self) -> impl Iterator<Item = usize> {
        (0..self.pairs.len()).filter(|&new| self.pairs[new].is_none())
    }

    fn free_old(&self) -> impl Iterator<Item = usize> {
        (0..self.used.len()).filter(|&old| !self.used[old])
    }

    /// The same row, from the top and from the bottom. Rows that stand only once on both sides are
    /// fixed points, and between two of them the same begins again. So a row meets the equal row of
    /// its own neighbourhood, and not one from far away.
    fn same_rows(&mut self) {
        let mut work = vec![(0..self.used.len(), 0..self.pairs.len(), 0)];
        while let Some((mut old, mut new, depth)) = work.pop() {
            while !old.is_empty() && !new.is_empty() && self.lists.equal(old.start, new.start) {
                self.take(new.start, old.start, true);
                (old.start, new.start) = (old.start + 1, new.start + 1);
            }
            while !old.is_empty() && !new.is_empty() && self.lists.equal(old.end - 1, new.end - 1) {
                (old.end, new.end) = (old.end - 1, new.end - 1);
                self.take(new.end, old.end, true);
            }
            if old.is_empty() || new.is_empty() || depth == DEEPEST {
                continue;
            }
            let fixed = self.fixed_points(old.clone(), new.clone());
            if fixed.is_empty() {
                continue;
            }
            for &(next_new, next_old) in fixed.iter().chain([&(new.end, old.end)]) {
                work.push((old.start..next_old, new.start..next_new, depth + 1));
                (old.start, new.start) = (next_old + 1, next_new + 1);
            }
            self.take_all(fixed, true);
        }
    }

    /// Of the rows that stand only once on both sides, as many as stand there in the same order.
    fn fixed_points(&self, old: Range<usize>, new: Range<usize>) -> Vec<Match> {
        let single = self.single_rows(old, new);
        let numbers: Vec<usize> = single.iter().map(|&(_, old)| old).collect();
        let rise = longest_rise(&numbers);
        rise.into_iter().map(|place| single[place]).collect()
    }

    fn single_rows(
        &self,
        old: impl Iterator<Item = usize>,
        new: impl Iterator<Item = usize>,
    ) -> Vec<Match> {
        let there = only_once(&self.lists.old, old);
        let here = only_once(&self.lists.new, new).into_iter();
        let mut single: Vec<Match> = here
            .filter_map(|(row, new)| Some((new, *there.get(&row)?)))
            .collect();
        single.sort_unstable();
        single
    }

    fn moved_rows(&mut self) {
        self.take_all(self.single_rows(self.free_old(), self.free_new()), true);

        // A block that was moved keeps its rows together, the empty ones too
        for new in 1..self.pairs.len() {
            if let Some(above) = self.pairs[new - 1] {
                self.take_if_equal(new, above.old + 1);
            }
        }
        for new in (1..self.pairs.len()).rev() {
            if let Some(old) = self.pairs[new].and_then(|below| below.old.checked_sub(1)) {
                self.take_if_equal(new - 1, old);
            }
        }

        // What is left, anywhere, in its order. An empty row says nothing about its place
        let (old, new) = (&self.lists.old, &self.lists.new);
        let filled = self.free_old().filter(|&row| old.filled[row] > 0);
        let equal = one_by_one(
            filled.map(|row| (old.whole[row], row)),
            self.free_new().map(|row| (new.whole[row], row)),
        );
        self.take_all(equal, true);
    }

    fn take_if_equal(&mut self, new: usize, old: usize) {
        if old < self.used.len() && self.are_free(new, old) && self.lists.equal(old, new) {
            self.take(new, old, true);
        }
    }

    /// The same name and at least half of the row, then all of the row but the name. When there are
    /// more of the second kind, or as many that stand nearer to their old place, the names were
    /// sorted alone or typed anew, and these come first.
    fn by_name(&mut self, name: usize) {
        let value = |matches: &[Match]| {
            let ways = matches.iter().map(|(new, old)| new.abs_diff(*old));
            (matches.len(), Reverse(ways.sum::<usize>()))
        };
        let renamed = self.all_but_name(name);
        if value(&renamed) > value(&self.half_with_same_name(name)) {
            self.take_all(renamed, false);
        }
        self.take_all(self.half_with_same_name(name), true);
        self.take_all(self.all_but_name(name), false);
    }

    fn half_with_same_name(&self, name: usize) -> Vec<Match> {
        let mut matches = self.with_same_name(name);
        matches.retain(|&(new, old)| self.lists.half(old, new));
        matches
    }

    /// Only a name that stands once in the sheet: of two rows with one number, nobody knows which
    /// one is the copy.
    fn with_same_name(&self, name: usize) -> Vec<Match> {
        let old = |row: usize| self.lists.old.row(row)[name];
        let new = |row: usize| self.lists.new.row(row)[name];
        let mut once: HashMap<u32, bool> = HashMap::new();
        for row in 0..self.pairs.len() {
            once.entry(new(row))
                .and_modify(|once| *once = false)
                .or_insert(true);
        }
        let there: HashMap<u32, usize> = self
            .free_old()
            .filter(|&row| row >= self.lists.first && old(row) != EMPTY)
            .map(|row| (old(row), row))
            .collect();
        self.free_new()
            .filter(|&row| once.get(&new(row)) == Some(&true))
            .filter_map(|row| Some((row, *there.get(&new(row))?)))
            .collect()
    }

    fn all_but_name(&self, name: usize) -> Vec<Match> {
        let (old, new) = (&self.lists.old, &self.lists.new);
        let rest = |row: &'a [u32]| (&row[..name], &row[name + 1..]);
        let is_filled = |&row: &usize| {
            let named = new.row(row)[name] != EMPTY;
            new.filled[row] > usize::from(named)
        };
        let below_titles = self.free_old().filter(|&row| row >= self.lists.first);
        one_by_one(
            below_titles.map(|row| (rest(old.row(row)), row)),
            self.free_new()
                .filter(is_filled)
                .map(|row| (rest(new.row(row)), row)),
        )
    }

    /// Changed rows between two known neighbours. When as many old ones are there, and all of them
    /// are free, the first belongs to the first, and so on.
    fn between_neighbours(&mut self) {
        let count = self.pairs.len();
        let mut end = 0;
        while let Some(start) = (end..count).find(|&new| self.pairs[new].is_none()) {
            let next = (start..count).find(|&new| self.pairs[new].is_some());
            end = next.unwrap_or(count);
            let above = start.checked_sub(1).and_then(|new| self.pairs[new]);
            let below = next.and_then(|new| self.pairs[new]);
            let gap = above.map_or(0, |pair| pair.old + 1)
                ..below.map_or(self.used.len(), |pair| pair.old);
            if gap.len() == end - start && !self.used[gap.clone()].contains(&true) {
                for (new, old) in (start..end).zip(gap.clone()) {
                    self.take_between(new, old, gap.clone());
                }
            }
        }
    }

    fn take_between(&mut self, new: usize, old: usize, mut gap: Range<usize>) {
        let lists = self.lists;
        if lists.hardly_filled(old, new) {
            self.take(new, old, true);
        } else if lists.half(old, new) {
            let equal = lists.equal_cells(old, new);
            let only_one_changed = equal >= 2 && equal + 1 >= lists.old.filled[old];
            let same_name = |name| lists.old.row(old)[name] == lists.new.row(new)[name];
            let sure = (only_one_changed || lists.name.is_none_or(same_name))
                && gap.len() <= MANY
                && gap.all(|other| other == old || lists.equal_cells(other, new) < equal);
            self.take(new, old, sure);
        }
    }

    /// The old row with the most equal cells, at least half of them. All offers are compared, so
    /// that the best one wins.
    fn most_equal_cells(&mut self) {
        let (old, new) = (&self.lists.old, &self.lists.new);
        let rows: Vec<usize> = self.free_new().filter(|&row| new.filled[row] > 0).collect();
        let free: Vec<usize> = self.free_old().collect();
        if rows.is_empty() || free.is_empty() {
            return;
        }
        let columns: Vec<Holders> = (0..old.width)
            .map(|column| Holders::new(old, column, &free))
            .collect();
        let mut shared = vec![0; old.len()];
        let mut offers = Vec::new();
        for row in rows {
            offers.extend(self.offers(row, &columns, &mut shared));
        }
        offers.sort_unstable();
        for Offer { new, old, sure, .. } in offers {
            if self.are_free(new, old) {
                self.take(new, old, sure);
            }
        }
    }

    /// The best old rows for this new one. Rare values lead to them. When there is no rare one, only
    /// the old rows near this place count. `shared` is for counting, and full of zeros before and after.
    fn offers(&self, new: usize, columns: &[Holders], shared: &mut [usize]) -> Vec<Offer> {
        let row = self.lists.new.row(new);
        let holders = |column: &usize| columns[*column].of(row[*column]);
        let filled = (0..columns.len()).filter(|&column| row[column] != EMPTY);
        let (rare, frequent): (Vec<usize>, Vec<usize>) =
            filled.partition(|column| holders(column).len() <= MANY);

        let mut candidates = Vec::new();
        for &old in rare.iter().flat_map(holders) {
            if shared[old] == 0 {
                candidates.push(old);
            }
            shared[old] += 1;
        }
        if candidates.is_empty() {
            let shortest = frequent.iter().map(holders).min_by_key(|rows| rows.len());
            candidates.extend(near(new, shortest.unwrap_or_default()));
        }
        let offer = |old: usize| {
            let equal = std::mem::take(&mut shared[old]);
            Some(Offer {
                equal: Reverse(self.half_equal(equal, &frequent, old, new)?),
                way: old.abs_diff(new),
                new,
                old,
                sure: false,
            })
        };
        self.best(candidates.into_iter().filter_map(offer).collect())
    }

    /// How many cells are equal, when they are half of the new row: these `equal` ones, and those in
    /// the other `columns`. In a wide sheet too few columns are left after a short look at most rows.
    fn half_equal(
        &self,
        mut equal: usize,
        columns: &[usize],
        old: usize,
        new: usize,
    ) -> Option<usize> {
        let half = self.lists.new.filled[new].div_ceil(2);
        let (old, new) = (self.lists.old.row(old), self.lists.new.row(new));
        for (done, &column) in columns.iter().enumerate() {
            if equal + columns.len() - done < half {
                return None;
            }
            equal += usize::from(old[column] == new[column]);
        }
        (equal >= half).then_some(equal)
    }

    fn best(&self, mut offers: Vec<Offer>) -> Vec<Offer> {
        if offers.len() > OFFERS {
            offers.select_nth_unstable(OFFERS);
            offers.truncate(OFFERS);
        }
        offers.sort_unstable();
        let second = offers.get(1).map(|offer| offer.equal);
        if let Some(first) = offers.first_mut() {
            let clearly = second.is_none_or(|second| first.equal < second);
            first.sure = clearly && self.lists.name.is_none();
        }
        offers.retain(|offer| self.lists.half(offer.old, offer.new));
        offers
    }

    /// An empty row belongs to the first free empty old row between its neighbours. It never makes a
    /// move alone: one from elsewhere is taken only when other rows were moved.
    fn empty_rows(&mut self) {
        let (old, new) = (&self.lists.old, &self.lists.new);
        let known = self.pairs.iter().enumerate();
        let known: Vec<Match> = known
            .filter_map(|(new, pair)| Some((new, pair.as_ref()?.old)))
            .collect();
        let numbers: Vec<usize> = known.iter().map(|&(_, old)| old).collect();
        let in_order = longest_rise(&numbers).into_iter();
        let in_order: Vec<Match> = in_order.map(|place| known[place]).collect();

        let blank: Vec<usize> = self
            .free_new()
            .filter(|&row| new.filled[row] == 0)
            .collect();
        let empty: Vec<usize> = self
            .free_old()
            .filter(|&row| old.filled[row] == 0)
            .collect();
        let mut empty = empty.into_iter().peekable();
        let (mut passed, mut left) = (Vec::new(), Vec::new());
        for row in blank {
            let next = in_order.partition_point(|&(new, _)| new < row);
            let above = next.checked_sub(1).map(|last| in_order[last].1);
            let below = in_order.get(next).map(|&(_, old)| old);
            while let Some(old) = empty.next_if(|old| above.is_some_and(|above| *old < above)) {
                passed.push(old);
            }
            match empty.next_if(|old| below.is_none_or(|below| *old < below)) {
                Some(old) => self.take(row, old, true),
                None => left.push(row),
            }
        }
        if in_order.len() < known.len() {
            let elsewhere = passed.into_iter().chain(empty);
            self.take_all(left.into_iter().zip(elsewhere).collect(), true);
        }
    }

    /// Every column still has exactly its old values, only elsewhere. So nothing was typed, but parts
    /// of the rows were moved, and what is left belongs together.
    fn only_cells_moved(&self) -> bool {
        let sorted = |grid: &Grid, column: usize| {
            let cells = (0..grid.len()).map(|row| grid.row(row)[column]);
            let mut cells: Vec<u32> = cells.collect();
            cells.sort_unstable();
            cells
        };
        let (old, new) = (&self.lists.old, &self.lists.new);
        old.len() == new.len()
            && self.used.contains(&false)
            && (0..old.width).all(|column| sorted(old, column) == sorted(new, column))
    }
}

/// One old row for one new row. The best offer is the smallest one.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Offer {
    equal: Reverse<usize>,
    way: usize,
    new: usize,
    old: usize,
    sure: bool,
}

/// The free old rows by their value in one column, the upper ones first.
struct Holders {
    /// `rows[start[value]..start[value + 1]]` hold this value.
    start: Vec<usize>,
    rows: Vec<usize>,
}

impl Holders {
    fn new(old: &Grid, column: usize, free: &[usize]) -> Holders {
        let value = |row: usize| old.row(row)[column] as usize;
        let highest = free.iter().map(|&row| value(row)).max().unwrap_or(0);
        let mut start = vec![0; highest + 2];
        for &row in free {
            start[value(row) + 1] += 1;
        }
        for value in 1..start.len() {
            start[value] += start[value - 1];
        }
        let (mut next, mut rows) = (start.clone(), vec![0; free.len()]);
        for &row in free {
            let place = &mut next[value(row)];
            rows[*place] = row;
            *place += 1;
        }
        Holders { start, rows }
    }

    fn of(&self, value: u32) -> &[usize] {
        let value = value as usize;
        match (self.start.get(value), self.start.get(value + 1)) {
            (Some(&start), Some(&end)) => &self.rows[start..end],
            _ => &[],
        }
    }
}

/// Up and down from this place, `NEAR` of these rows.
fn near(place: usize, rows: &[usize]) -> &[usize] {
    let next = rows.partition_point(|&row| row < place);
    &rows[next.saturating_sub(NEAR)..rows.len().min(next + NEAR)]
}

/// The filled rows that stand only once among these, by their contents.
fn only_once(grid: &Grid, rows: impl Iterator<Item = usize>) -> HashMap<u32, usize> {
    let mut places: HashMap<u32, Option<usize>> = HashMap::new();
    for row in rows.filter(|&row| grid.filled[row] > 0) {
        places
            .entry(grid.whole[row])
            .and_modify(|place| *place = None)
            .or_insert(Some(row));
    }
    let places = places.into_iter();
    places
        .filter_map(|(row, place)| Some((row, place?)))
        .collect()
}

/// Every new row gets the first old row with the same key that is still there.
fn one_by_one<K: Eq + Hash>(
    old: impl Iterator<Item = (K, usize)>,
    new: impl Iterator<Item = (K, usize)>,
) -> Vec<Match> {
    let mut there: HashMap<K, VecDeque<usize>> = HashMap::new();
    for (key, row) in old {
        there.entry(key).or_default().push_back(row);
    }
    new.filter_map(|(key, row)| Some((row, there.get_mut(&key)?.pop_front()?)))
        .collect()
}
