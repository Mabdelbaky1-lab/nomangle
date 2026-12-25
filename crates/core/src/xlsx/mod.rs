//! The workbook: written by us with seven parts, read by us without guessing.

pub mod looks;
pub mod read;
pub mod write;
pub mod xml;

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
