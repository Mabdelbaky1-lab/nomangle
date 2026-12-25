//! `CORE.md`, chapter 8. Which row is which

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Pair {
    pub old: usize,
    pub sure: bool,
}
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Empty,
    Number(u64),
    Text(String),
    Bool(bool),
    Error(Option<String>),
} // a cell as something that can be hashed
pub fn key_column(rows: &[Vec<Key>]) -> Option<usize> {
    todo!()
}
pub fn longest_rise(numbers: &[usize]) -> Vec<usize> {
    todo!()
} // the places of its longest rising part. Of equally long ones the one with the smallest last number, then the smallest number before it, and so on
pub fn match_rows(old: &[Vec<Key>], new: &[Vec<Key>], head: Option<usize>) -> Vec<Option<Pair>> {
    todo!()
}
