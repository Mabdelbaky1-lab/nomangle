//! Steps 7 and 8: were rows moved, or were only cells typed?

use std::collections::{HashMap, HashSet};
use std::ops::{Add, Range};

use super::lists::{Lists, Price};
use super::{Key, Pair, longest_rise, sorted_by};

/// The most fields that `cheapest_steps` fills.
const FIELDS: usize = 4_000_000;
/// How far a row may stand from the straight line between the two lists.
const SIDE: usize = 64;

/// Some rows seem to stand in another order. Were they moved? Or were cells typed, so that a row
/// looks like another one now? Then a change would go to a wrong place of the file.
pub(super) fn moved_or_typed(
    lists: &Lists,
    old_rows: &[Vec<Key>],
    mut pairs: Vec<Option<Pair>>,
) -> Vec<Option<Pair>> {
    let numbers: Vec<usize> = pairs.iter().flatten().map(|pair| pair.old).collect();
    let moved = numbers.len() - longest_rise(&numbers).len();
    if moved == 0 {
        return pairs;
    }
    let below_titles = numbers.into_iter().filter(|old| *old >= lists.first);
    let below_titles: Vec<usize> = below_titles.collect();
    let sorted = lists.name.is_none() && moved >= 4 && sorted_by(old_rows, &below_titles).is_some();
    if sorted {
        keep_order_of_equal_rows(lists, &mut pairs);
    }

    // What a way without a moved row may cost more: two cells for each of the first three moved rows.
    // More of them only count as typed when something was typed at all
    let more = |cells: usize| 2 * moved.min(3) + moved.saturating_sub(3).min(cells);
    let so_far = lists.price(&pairs);
    let limit_in_one_step =
        (so_far.cells > 0 && !sorted).then(|| so_far.in_one_step + more(so_far.in_one_step));
    let was_one_column = |price: &Price| {
        price.one_column && limit_in_one_step.is_some_and(|limit| price.in_one_step <= limit)
    };
    let place = lists.every_row_in_its_place();
    if was_one_column(&lists.price(&place)) {
        return place;
    }

    drop_single_guess(&mut pairs);
    let mut limit = lists.price(&pairs).cells;
    if lists.name.is_none() && !sorted {
        limit += more(so_far.cells);
    }
    let bound = limit_in_one_step.map_or(limit, |one_step| limit.max(one_step) + lists.new.len());
    let Some(way) = cheapest_in_order(lists, bound) else {
        return pairs;
    };
    let price = lists.price(&way);
    if (price.cells <= limit || was_one_column(&price)) && !moves_a_row(lists, &way) {
        way
    } else {
        pairs
    }
}

/// Sorting in Excel keeps equal rows in their order. `sure` stays with the row of the sheet.
fn keep_order_of_equal_rows(lists: &Lists, pairs: &mut [Option<Pair>]) {
    let mut partner = vec![None; lists.old.len()];
    for (new, pair) in pairs.iter().enumerate() {
        if let Some(pair) = pair {
            partner[pair.old] = Some(new);
        }
    }
    let mut equal: HashMap<u32, Vec<usize>> = HashMap::new();
    for (old, &whole) in lists.old.whole.iter().enumerate() {
        equal.entry(whole).or_default().push(old);
    }
    for rows in equal.into_values() {
        // When one of them is gone, nobody knows which one
        let partners: Option<Vec<usize>> = rows.iter().map(|&old| partner[old]).collect();
        let Some(mut partners) = partners else {
            continue;
        };
        partners.sort_unstable();
        for (new, old) in partners.into_iter().zip(rows) {
            if let Some(pair) = &mut pairs[new] {
                pair.old = old;
            }
        }
    }
}

/// One guess alone does not move a row: this row went, and another one came at another place.
fn drop_single_guess(pairs: &mut [Option<Pair>]) {
    let is_guess = |new: &usize| pairs[*new].is_some_and(|pair| !pair.sure);
    let mut guesses = (0..pairs.len()).filter(is_guess);
    let (Some(guess), None) = (guesses.next(), guesses.next()) else {
        return;
    };
    let others = pairs.iter().flatten().filter(|pair| pair.sure);
    if others.map(|pair| pair.old).is_sorted() {
        pairs[guess] = None;
    }
}

/// Does a whole row go here and come there? Then it was moved. One filled cell alone says nothing.
fn moves_a_row(lists: &Lists, way: &[Option<Pair>]) -> bool {
    let stays: HashSet<usize> = way.iter().flatten().map(|pair| pair.old).collect();
    let went: HashSet<u32> = (0..lists.old.len())
        .filter(|old| !stays.contains(old) && lists.old.filled[*old] > 1)
        .map(|old| lists.old.whole[old])
        .collect();
    let mut came = way.iter().zip(&lists.new.whole);
    came.any(|(pair, row)| pair.is_none() && went.contains(row))
}

/// The cheapest way from the old rows to the new ones when no row was moved. `None`: it costs more
/// than `most`, or there are too many ways.
fn cheapest_in_order(lists: &Lists, most: usize) -> Option<Vec<Option<Pair>>> {
    let (old, new) = (lists.old.len(), lists.new.len());
    let shorter = old.min(new);
    let top = (0..shorter).take_while(|&row| lists.equal(row, row));
    let top = top.count();
    let low = (1..=shorter - top).take_while(|&row| lists.equal(old - row, new - row));
    let low = low.count();
    let steps = cheapest_steps(lists, top..old - low, top..new - low, most)?;

    let mut pairs = Vec::with_capacity(new);
    let mut next = 0;
    let equal = |count| std::iter::repeat_n(Step::Pair, count);
    for step in equal(top).chain(steps).chain(equal(low)) {
        match step {
            Step::Pair => pairs.push(Some(Pair {
                old: next,
                sure: true,
            })),
            Step::Goes => {}
            Step::Comes => pairs.push(None),
        }
        next += usize::from(step != Step::Comes);
    }
    Some(pairs)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Pair,
    Goes,
    Comes,
}

/// What a way costs. Of two equally cheap ways the one with fewer different cells is the better one.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Cost {
    price: usize,
    different: usize,
}

impl Cost {
    const NOTHING: Cost = Cost::row(0);
    /// There is no such way. Half of the highest number, so that adding to it is no mistake.
    const NO_WAY: Cost = Cost::row(usize::MAX / 2);

    const fn row(price: usize) -> Cost {
        Cost {
            price,
            different: 0,
        }
    }
}

impl Add for Cost {
    type Output = Cost;
    fn add(self, other: Cost) -> Cost {
        Cost {
            price: self.price + other.price,
            different: self.different + other.different,
        }
    }
}

/// Fills a strip along the straight line between the two lists, from the last rows to the first ones.
/// A field stands for an old and a new row: what does the way from here to the end cost?
fn cheapest_steps(
    lists: &Lists,
    old: Range<usize>,
    new: Range<usize>,
    most: usize,
) -> Option<Vec<Step>> {
    let side = most.min(SIDE);
    // In its line a field moves by one with every old row: old row + place = new row + left
    let left = old.len().saturating_sub(new.len()) + side;
    let width = left + new.len().saturating_sub(old.len()) + side + 1;
    if old.len() * width > FIELDS {
        return None;
    }
    let mut steps = vec![Step::Pair; (old.len() + 1) * width];
    // Of the line of the next old row, and to the right of the place already of this one
    let mut costs = vec![Cost::NO_WAY; width + 1];
    for (row, steps) in steps.chunks_exact_mut(width).enumerate().rev() {
        for place in (0..width).rev() {
            let column = (row + place).checked_sub(left);
            let Some(column) = column.filter(|column| *column <= new.len()) else {
                costs[place] = Cost::NO_WAY;
                continue;
            };
            let (o, n) = (old.start + row, new.start + column);
            let mut best = (Cost::NO_WAY, Step::Pair);
            if o == old.end && n == new.end {
                best.0 = Cost::NOTHING;
            }
            if o < old.end
                && n < new.end
                && let Some(pair) = cost_of_pair(lists, o, n)
            {
                best.0 = pair + costs[place];
            }
            if o < old.end && place > 0 {
                let goes = Cost::row(lists.old.weight(o)) + costs[place - 1];
                if goes < best.0 {
                    best = (goes, Step::Goes);
                }
            }
            if n < new.end {
                let comes = Cost::row(lists.new.weight(n)) + costs[place + 1];
                if comes < best.0 {
                    best = (comes, Step::Comes);
                }
            }
            (costs[place], steps[place]) = best;
        }
        // A row that went and one that came for it are counted one after the other here
        let cheapest = costs.iter().map(|cost| cost.price).min();
        if cheapest.is_none_or(|price| price > 2 * most) {
            return None;
        }
    }

    let (mut row, mut column, mut way) = (0, 0, Vec::new());
    while row < old.len() || column < new.len() {
        let step = steps[row * width + column + left - row];
        row += usize::from(step != Step::Comes);
        column += usize::from(step != Step::Goes);
        way.push(step);
    }
    Some(way)
}

/// `None`: these two are not the same row, or it is cheaper when one goes and the other one comes.
fn cost_of_pair(lists: &Lists, old: usize, new: usize) -> Option<Cost> {
    if lists.equal(old, new) {
        return Some(Cost::NOTHING);
    }
    let different = lists.different_cells(old, new);
    let alone = lists.old.weight(old) + lists.new.weight(new);
    let can_be_one = different < alone && (lists.fits(old, new) || lists.same_name(old, new));
    can_be_one.then_some(Cost {
        price: different,
        different,
    })
}
