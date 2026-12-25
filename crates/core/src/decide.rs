//! `CORE.md`, chapter 9. What a changed cell becomes

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Kind {
    // in the order in which the window shows them
    Head,
    Alone,
    Column,
    Error,
    NoResult,
    Stale,
    Long,
    Twin,
    Zeros,
    Plus,
    Apostrophe,
    Date,
    MaybeDate,
    Percent,
    Truth,
    Form,
    Decimals,
    Comma,
    Spelling,
    Digits,
    Far,
    Word,
    Hidden,
    Equals,
    Letters,
    Merged,
    Titles,
    ShiftedRow,
    EmptiedRow,
    BlankRow,
    TotalRow,
    LooseRow,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Choice {
    Keep,
    New,
    Form,
    Empty,
    Out,
    In,
    Top,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Decision {
    Write(String),
    Ask {
        kind: Kind,
        new: Option<String>,
        form: Option<String>,
        lead: Choice,
    },
} // lead: Keep, New or Form

pub struct Facts {/* 9.1 */}
impl Facts {
    pub fn of(table: &Table, column: usize) -> Facts {
        todo!()
    }
    pub fn new_column(cells: &[&Cell]) -> Facts {
        todo!()
    }
}
pub fn decide(cell: &Cell, facts: &Facts, old: Option<&str>, title: bool, shift: f64) -> Decision {
    todo!()
} // old: None in a new row
pub fn options_of(
    decision: &Decision,
    old: Option<&str>,
    sure: bool,
) -> (Vec<(Choice, String)>, bool) {
    todo!()
} // bool: the first one is suggested
pub fn steps(old: &[Key], now: &[Key], most: usize) -> Option<usize> {
    todo!()
} // None: more than `most`
pub fn moved_by(old: &[Key], now: &[Key]) -> i32 {
    todo!()
} // 10.1, 0: nothing moved
