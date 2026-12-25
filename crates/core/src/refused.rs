//! `CORE.md`, chapter 14. What is refused

use crate::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Refused {
    Empty,
    TooBig,
    NotCsv(OtherFile),
    ZeroBytes,
    LettersBroken { letters: Alphabet, line: usize },
    LettersMixed { line: usize },
    LettersNotExact(Alphabet),
    OpenQuote { line: usize },
    TooManyRows(usize),
    TooManyColumns(usize),
    TooManyCells(usize),
    TextTooLong { row: usize, column: usize },
    NewerRules,
    CsvChanged,
    NotXlsx,
    NotComplete,
    Broken(String),
    TooLarge(String),
    OtherFile,
    SheetGone,
    SheetEmpty,
    SheetUnknown,
    MarksBroken(String),
    ColumnDeleted(Vec<String>),
    ColumnMoved,
    CheckFailed(String),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OtherFile {
    Packed,
    Pdf,
    Web,
}
impl Refused {
    pub fn code(&self) -> &'static str {
        todo!()
    }
    pub fn try_again(&self) -> bool {
        todo!()
    }
} // try_again: NotComplete and Broken
