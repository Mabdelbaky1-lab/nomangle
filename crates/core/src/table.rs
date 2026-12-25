//! `CORE.md`, chapter 4. Number or text

use crate::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Put {
    Empty,
    Number(f64),
    Text(String),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    Plain,
    Mixed,
    Zeros,
    Long,
    Digits,
    Words,
    Empty,
    Spelling,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Form {
    pub number: bool,
    pub decimals: usize,
    pub why: Why,
    pub row: usize,
} // row: the first text that decided, or 0. `spelling`: the first of the numbers with a 0 at the end that have the most decimals
#[derive(Clone, PartialEq, Debug)]
pub struct Note {
    pub rules: u32,
    pub sha256: String,
    pub bytes: u64,
    pub letters: Alphabet,
    pub mark: Vec<u8>,
    pub separator: char,
    pub rows: usize,
    pub columns: usize,
    pub titles: bool,
    pub forms: Vec<Form>,
}
pub enum Open<'a> {
    First {
        system: Option<Alphabet>,
        letters: Option<Alphabet>,
        separator: Option<char>,
    },
    Again(&'a Note),
}
pub struct Table {
    pub data: Vec<u8>,
    pub sha256: String,
    pub letters: Letters,
    pub prefix: String,
    pub separator: char,
    pub text: String,
    pub rows: Vec<RawRow>,
    pub width: usize,
    pub titles: bool,
    pub head: Option<usize>,
    pub forms: Vec<Form>,
    pub put: Vec<Vec<Put>>,
}
impl Table {
    pub fn open(data: Vec<u8>, how: Open<'_>, limits: &Limits) -> Result<Table, Refused> {
        todo!()
    }
    pub fn note(&self) -> Note {
        todo!()
    }
    pub fn title(&self, column: usize) -> String {
        todo!()
    } // the title, or the letter of the column when it is empty, only white space, or stands there twice
}
