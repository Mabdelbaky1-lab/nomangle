//! `CORE.md`, chapter 12. What Excel alone would do

use crate::*;

pub struct Region {
    pub decimal: char,
    pub list: char,
    pub order: DayOrder,
    pub sign: char,
    pub letters: Alphabet,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DayOrder {
    DayMonth,
    MonthDay,
    YearMonth,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Harm {
    Zeros,
    Plus,
    Long,
    Date,
    Power,
    Trail,
    Formula,
    Spaces,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileHarm {
    Letters,
    Separator,
    Quotes,
    Lines,
}
pub struct HarmAt {
    pub row: usize,
    pub column: usize,
    pub before: String,
    pub after: Option<String>,
} // None: we do not say what
pub struct Damage {
    pub cells: std::collections::BTreeMap<Harm, (usize, Vec<HarmAt>)>,
    pub file: Vec<FileHarm>,
}

pub fn alone(text: &str, region: &Region) -> Option<(Harm, Option<String>)> {
    todo!()
}
pub fn damage(table: &Table, region: &Region) -> Damage {
    todo!()
}
