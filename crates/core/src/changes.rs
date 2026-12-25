//! The list of changes. Chapter 11 of `docs/core.md`.
//!
//! Facts and no sentences: the window, the command line and the saved report make their own words of them.

mod names;
mod shown;
mod sums;

pub use names::{Named, name_column};
pub use shown::{is_hidden, short, short_pair, visible};

use crate::*;

/// Up to here every changed cell has a line of its own, from here on every column has a sum.
const FEW: usize = 30;

/// What more than half of the changed numbers have in common, and how many cells that are.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    Percent(String, usize),
    Amount(String, usize),
}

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

pub struct Groups {
    pub counts: Counts,
    pub key: Option<usize>,
    pub called: Option<usize>,
    /// What a person would not expect. The questions and what waits for them stand in the `Outcome`.
    pub first: Listed,
    pub rest: Listed,
}

pub fn groups(review: &Review, outcome: &Outcome, disk: &[Standing]) -> Groups {
    todo!()
}
