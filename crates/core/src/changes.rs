//! The list of changes. Chapter 11 of `docs/core.md`.
//!
//! Facts and no sentences: the window, the command line and the saved report make their own words of them.

mod names;
mod shown;
mod sums;

pub use names::{Named, Names, name_column};
pub use shown::{is_hidden, short, short_pair, visible};

use std::collections::{BTreeMap, HashMap};

use crate::*;

/// Up to here every changed cell has a line of its own, from here on every column has a sum.
const FEW: usize = 30;

/// What more than half of the changed numbers have in common, and how many cells that are.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    Percent(String, usize),
    Amount(String, usize),
}

#[derive(Clone, PartialEq, Debug)]
pub struct ColumnSummary {
    pub column: Col,
    pub count: usize,
    pub look: Vec<(LookAt, usize)>,
    /// How many cells were empty, and how many are now.
    pub filled: usize,
    pub emptied: usize,
    /// How many numbers are higher, and how many lower.
    pub up: usize,
    pub down: usize,
    pub step: Option<Step>,
    /// Old, new and how often, when the column has three different changes or fewer.
    pub same: Vec<(String, String, usize)>,
    /// The words that were replaced, what stands there now, and how often.
    pub part: Option<(String, String, usize)>,
    pub examples: Vec<(Named, Change)>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Listed {
    Each(Vec<(Named, Change)>),
    Columns(Vec<ColumnSummary>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Counts {
    pub cells: usize,
    pub added: usize,
    pub removed: usize,
    pub moved: usize,
    pub columns: usize,
    pub unclear: usize,
    pub waiting: usize,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Groups {
    pub counts: Counts,
    pub key: Option<usize>,
    pub called: Option<usize>,
    /// What a person would not expect. The questions and what waits for them stand in the `Outcome`.
    pub first: Listed,
    pub rest: Listed,
}

/// The list with 5 and with 5,000 changes: what the new CSV would change in the one on the `disk`.
pub fn groups(review: &Review, outcome: &Outcome, disk: &Standing) -> Groups {
    let since = since(disk, &review.standing(outcome), outcome.open > 0);
    let names = Names::new(review, outcome);
    let counts = Counts {
        cells: since.changed.len(),
        added: since.added.len(),
        removed: since.removed.len(),
        moved: outcome.moved,
        columns: since.columns_in.len(),
        unclear: outcome.open,
        waiting: outcome.waiting.len(),
    };
    let cells = named_changes(review, outcome, &names, since.changed);
    let has_many = cells.len() > FEW;
    let list = |cells: Vec<(Named, Change)>| {
        if has_many {
            Listed::Columns(sums(&cells))
        } else {
            Listed::Each(cells)
        }
    };
    let (first, rest) = cells
        .into_iter()
        .partition(|(_, change)| !change.look.is_empty());
    let [key, called] = names.columns();
    Groups {
        counts,
        key,
        called,
        first: list(first),
        rest: list(rest),
    }
}

/// Every changed cell between the CSV on the `disk` and the new one, in the order of the sheet, with the name of its row and
/// the reasons for a second look.
pub fn listed(review: &Review, outcome: &Outcome, disk: &Standing) -> Vec<(Named, Change)> {
    let since = since(disk, &review.standing(outcome), outcome.open > 0);
    named_changes(review, outcome, &Names::new(review, outcome), since.changed)
}

/// `changed`: old row, column, text on the disk, new text. The reasons are counted with the text on the disk, because that is
/// the one that goes.
fn named_changes(
    review: &Review,
    outcome: &Outcome,
    names: &Names,
    changed: Vec<(usize, ColName, String, String)>,
) -> Vec<(Named, Change)> {
    let reasons = Reasons::new(review, &outcome.lines);
    let lines = outcome.lines.iter();
    let rows: HashMap<usize, usize> = lines
        .filter_map(|line| Some((line.source?, line.row?)))
        .collect();
    let how = outcome
        .changed
        .iter()
        .map(|change| ((change.old_row, change.column), change.how));
    let how: HashMap<(usize, Col), Source> = how.collect();
    let new_columns = review.new_columns().map(|(column, name)| (name, column));
    let new_columns: HashMap<ColName, Col> = new_columns.collect();
    let named = |(old_row, column, old, new): (usize, ColName, String, String)| {
        let column = match column {
            ColName::Old(column) => Col::Old(column),
            // `standing` has its names from the same columns, so each one is found
            name => *new_columns.get(&name)?,
        };
        let row = rows.get(&old_row).copied();
        let change = Change {
            // a row that waits can be one that is not in the sheet any more
            row: row.unwrap_or(old_row),
            old_row,
            column,
            // a value that went back to the one that was opened is none of the changes that the review knows
            how: how.get(&(old_row, column)).copied().unwrap_or(Source::New),
            look: reasons.of(row, old_row, column, &old, &new),
            old,
            new,
        };
        Some((names.of(row, Some(old_row), Some(column)), change))
    };
    let mut cells: Vec<(Named, Change)> = changed.into_iter().filter_map(named).collect();
    cells.sort_by_key(|(_, change)| (change.row, change.column));
    cells
}

/// One sum for every column with a change, from left to right. `cells`: as `listed` gives them.
pub fn sums(cells: &[(Named, Change)]) -> Vec<ColumnSummary> {
    let mut columns: BTreeMap<Col, Vec<&(Named, Change)>> = BTreeMap::new();
    for cell in cells {
        columns.entry(cell.1.column).or_default().push(cell);
    }
    let columns = columns.into_iter();
    columns
        .map(|(column, cells)| sums::sum_of(column, &cells))
        .collect()
}
