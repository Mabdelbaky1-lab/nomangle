//! `CORE.md`, chapter 2. Bytes and letters

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alphabet {
    Utf8,
    Utf16Le,
    Utf16Be,
    Windows(u16),
} // 874, 1250..=1258
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Mark,
    Valid,
    Guess,
    Chosen,
    Note,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Letters {
    pub alphabet: Alphabet,
    pub mark: &'static [u8],
    pub how: How,
}

pub fn find_kind(data: &[u8]) -> Result<(), Refused> {
    todo!()
}
pub fn find_letters(data: &[u8], system: Option<Alphabet>) -> Result<Letters, Refused> {
    todo!()
}
pub fn decode(data: &[u8], alphabet: Alphabet) -> Result<String, usize> {
    todo!()
} // Err: place of the first bad byte
pub fn encode(text: &str, alphabet: Alphabet) -> Result<Vec<u8>, char> {
    todo!()
} // Err: the letter that is missing
