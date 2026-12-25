//! What is refused. Chapter 14 of `docs/core.md`.
//!
//! A refusal has a code and facts. The sentences for a person stand in `texts.csv`. Lines, rows and columns count from 1.

use std::fmt;

use crate::Alphabet;

#[derive(Clone, PartialEq, Debug)]
pub enum Refused {
    // when a CSV is opened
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
    // when the workbook comes back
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

/// What a file with the name of a CSV really is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OtherFile {
    Packed,
    Pdf,
    Web,
}

impl Refused {
    /// Its name in `texts.csv` (behind `no.`), in the log and in `vectors/`.
    pub fn code(&self) -> &'static str {
        match self {
            Refused::Empty => "empty",
            Refused::TooBig => "too-big",
            Refused::NotCsv(_) => "not-csv",
            Refused::ZeroBytes => "zero-bytes",
            Refused::LettersBroken { .. } => "letters-broken",
            Refused::LettersMixed { .. } => "letters-mixed",
            Refused::LettersNotExact(_) => "letters-not-exact",
            Refused::OpenQuote { .. } => "open-quote",
            Refused::TooManyRows(_) => "too-many-rows",
            Refused::TooManyColumns(_) => "too-many-columns",
            Refused::TooManyCells(_) => "too-many-cells",
            Refused::TextTooLong { .. } => "text-too-long",
            Refused::NewerRules => "newer-rules",
            Refused::CsvChanged => "csv-changed",
            Refused::NotXlsx => "not-xlsx",
            Refused::NotComplete => "not-complete",
            Refused::Broken(_) => "broken",
            Refused::TooLarge(_) => "too-large",
            Refused::OtherFile => "other-file",
            Refused::SheetGone => "sheet-gone",
            Refused::SheetEmpty => "sheet-empty",
            Refused::SheetUnknown => "sheet-unknown",
            Refused::MarksBroken(_) => "marks-broken",
            Refused::ColumnDeleted(_) => "column-deleted",
            Refused::ColumnMoved => "column-moved",
            Refused::CheckFailed(_) => "check-failed",
        }
    }

    /// Excel may still be writing the workbook: read again a moment later, it can be right.
    pub fn try_again(&self) -> bool {
        matches!(self, Refused::NotComplete | Refused::Broken(_))
    }
}

/// A workbook in a form that Excel does not write. A person reports `what` to us: it names a place, and never a value.
pub(crate) fn broken(what: impl Into<String>) -> Refused {
    Refused::Broken(what.into())
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl std::error::Error for Refused {}
