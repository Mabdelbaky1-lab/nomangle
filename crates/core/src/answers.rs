//! Answers are remembered. Chapter 10 of `docs/core.md`.

use crate::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Who {
    Column(String),
    Titles(String),
    Old(usize, String),
    New(Vec<(usize, String)>),
}
pub struct Remembered {
    pub kind: Kind,
    pub column: Option<ColName>,
    pub who: Who,
    pub reply: Reply,
    pub text: String,
}
pub fn remember(outcome: &Outcome, review: &Review) -> Vec<Remembered> {
    todo!()
}
pub fn answers_again(review: &Review, memory: &[Remembered], order: Order) -> Vec<Answer> {
    todo!()
}
