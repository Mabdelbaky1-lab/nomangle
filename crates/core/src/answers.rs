//! Answers are remembered. Chapter 10 of `docs/core.md`.
//!
//! A person answers, works on in Excel and saves again. Nothing is asked twice, and nothing old is used by mistake: an answer
//! is kept with what it is about, and not with a place in the sheet.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::*;

/// What a question is about, in words that are still true when rows and new columns stand elsewhere.
#[derive(Clone, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Who {
    /// A new column: its title.
    Column(String),
    /// The row with the titles, and what happened to it.
    Titles(String),
    /// An old row, and what the question showed.
    Old(usize, String),
    /// A new row: everything that stands in it, formulas as formulas. Only the cell of the question has its result too: with another one it is another question.
    New(Vec<(usize, String)>),
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Remembered {
    pub kind: Kind,
    /// A new column is known by its title.
    pub column: Option<ColName>,
    pub who: Who,
    pub reply: Reply,
    /// What the answer has written.
    pub text: String,
}

pub fn remember(outcome: &Outcome, review: &Review) -> Vec<Remembered> {
    let mut answers = Vec::new();
    for question in &outcome.questions {
        for item in &question.items {
            if let (Some(reply), Some(text)) = (&item.reply, &item.text) {
                answers.push(Remembered {
                    kind: question.kind,
                    column: column_of(review, question),
                    who: who(review, question, item),
                    reply: reply.clone(),
                    text: text.clone(),
                });
            }
        }
    }
    answers
}

/// The answers that still count: for the same question about the same content, and only when they write the same text as
/// before. Everything else is asked again.
pub fn answers_again(review: &Review, memory: &[Remembered], order: Order) -> Vec<Answer> {
    let mut known: HashMap<_, Vec<&Remembered>> = HashMap::new();
    for answer in memory {
        let about = (answer.kind, answer.column.clone(), answer.who.clone());
        known.entry(about).or_default().push(answer);
    }
    let mut answers: Vec<Answer> = Vec::new();
    // a column that goes in brings new questions
    while let Ok(outcome) = review.result(Answers::Given(&answers), order, Rest::Wait) {
        let mut more = Vec::new();
        for question in &outcome.questions {
            let column = column_of(review, question);
            if is_double(review, column.as_ref()) {
                continue;
            }
            for item in question.items.iter().filter(|item| item.reply.is_none()) {
                let about = (question.kind, column.clone(), who(review, question, item));
                let before = known.get(&about).and_then(|before| the_only(before));
                if let Some(before) = before.filter(|before| still_says(before, item)) {
                    more.push(Answer {
                        kind: question.kind,
                        column: question.column,
                        row: item.row,
                        reply: before.reply.clone(),
                    });
                }
            }
        }
        let given: HashSet<_> = answers
            .iter()
            .map(|answer| (answer.kind, answer.column, answer.row))
            .collect();
        more.retain(|answer| !given.contains(&(answer.kind, answer.column, answer.row)));
        if more.is_empty() {
            break;
        }
        answers.extend(more);
    }
    answers
}

/// Two answers about the same content that say two things say nothing: nobody knows which of the equal rows each one was for.
fn the_only<'a>(answers: &[&'a Remembered]) -> Option<&'a Remembered> {
    let (first, others) = answers.split_first()?;
    let is_same = |other: &&Remembered| (&other.reply, &other.text) == (&first.reply, &first.text);
    others.iter().all(is_same).then_some(*first)
}

/// Would the answer write the same text as before?
fn still_says(before: &Remembered, item: &Item) -> bool {
    match before.reply {
        Reply::Text(_) => true,
        Reply::Choice(choice) => item
            .options
            .iter()
            .any(|(option, text)| *option == choice && *text == before.text),
    }
}

/// Two new columns with one title: which one was it?
fn is_double(review: &Review, column: Option<&ColName>) -> bool {
    let title = column.and_then(ColName::title);
    title.is_some_and(|title| {
        let same = review.extra.iter().filter(|column| column.title == title);
        same.count() > 1
    })
}

fn column_of(review: &Review, question: &Question) -> Option<ColName> {
    Some(match question.column? {
        Col::Old(column) => ColName::Old(column),
        Col::New(place) => ColName::New(title_of(review, place)),
    })
}

fn title_of(review: &Review, place: usize) -> String {
    let mut columns = review.extra.iter();
    let column = columns.find(|column| column.place == place);
    column.map_or(String::new(), |column| column.title.clone())
}

fn who(review: &Review, question: &Question, item: &Item) -> Who {
    match (question.kind, question.column, item.old_row, item.row) {
        (Kind::Column, Some(Col::New(place)), ..) => Who::Column(title_of(review, place)),
        (Kind::Head, ..) => Who::Titles(item.now.clone()),
        (_, _, Some(row), _) => Who::Old(row, item.now.clone()),
        (_, column, None, row) => {
            let asked = column.map(|column| review.number_of(column));
            Who::New(row.map_or(Vec::new(), |row| review.content(row, asked)))
        }
    }
}
