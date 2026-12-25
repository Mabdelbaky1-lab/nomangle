//! The workbook: written by us with seven parts, read by us without guessing.

mod elements;
pub mod looks;
mod parts;
pub mod read;
mod sheet;
pub mod write;
pub mod xml;

/// A sheet of Excel has so many rows and columns.
pub(crate) const MAX_ROWS: usize = 1_048_576;
pub(crate) const MAX_COLUMNS: usize = 16_384;

/// 0 is A, 26 is AA.
pub fn column_letters(column: usize) -> String {
    let mut letters = String::new();
    let mut rest = column + 1;
    while rest > 0 {
        rest -= 1;
        letters.insert(0, char::from(b'A' + (rest % 26) as u8));
        rest /= 26;
    }
    letters
}

/// A is 0, AA is 26. At most three letters, so `ZZZ` is a column that no sheet has.
pub(crate) fn column_number(letters: &str) -> Option<usize> {
    let is_column =
        matches!(letters.len(), 1..=3) && letters.bytes().all(|l| l.is_ascii_uppercase());
    let add = |number: usize, letter: u8| number * 26 + usize::from(letter - b'A') + 1;
    is_column.then(|| letters.bytes().fold(0, add) - 1)
}

/// `C2` is row 1 and column 2, both counted from 0.
pub(crate) fn place_of(text: &str) -> Option<(usize, usize)> {
    let digits = text.find(|sign: char| !sign.is_ascii_uppercase())?;
    let (letters, row) = text.split_at(digits);
    Some((row_number(row)?, column_number(letters)?))
}

/// `2` is row 1. Seven digits are enough for every row.
pub(crate) fn row_number(text: &str) -> Option<usize> {
    let is_row = text.len() <= 7 && !text.starts_with('0');
    whole_number(text).filter(|_| is_row)?.checked_sub(1)
}

/// Digits and nothing else. Nine are enough for everything that is counted in a workbook.
pub(crate) fn whole_number(text: &str) -> Option<usize> {
    let is_number = matches!(text.len(), 1..=9) && text.bytes().all(|digit| digit.is_ascii_digit());
    text.parse().ok().filter(|_| is_number)
}

/// The cells from one corner to the other, both included.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Area {
    pub top: usize,
    pub left: usize,
    pub bottom: usize,
    pub right: usize,
}

/// `A1:C3`
pub(crate) fn area_of(text: &str) -> Option<Area> {
    let (first, last) = text.split_once(':')?;
    let ((top, left), (bottom, right)) = (place_of(first)?, place_of(last)?);
    Some(Area {
        top,
        left,
        bottom,
        right,
    })
}
