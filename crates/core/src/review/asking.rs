//! The questions, and the answers that a person has given so far.

use std::collections::{BTreeMap, HashMap};

use crate::*;

pub(super) struct Asking<'a> {
    review: &'a Review,
    given: HashMap<(Kind, Option<Col>, Option<usize>), &'a Reply>,
    /// Every question gets the answer that we suggest.
    is_suggested: bool,
    pub(super) open: usize,
    /// Of all questions.
    pub(super) count: usize,
    /// In the order in which the window shows them.
    asked: BTreeMap<(Kind, Option<Col>), Vec<Item>>,
}

/// A question that is to be answered now.
pub(super) struct Ask {
    pub(super) kind: Kind,
    pub(super) column: Option<Col>,
    pub(super) row: Option<usize>,
    pub(super) old_row: Option<usize>,
    pub(super) count: usize,
    pub(super) old: Option<String>,
    pub(super) now: String,
    pub(super) options: Vec<(Choice, String)>,
    /// The first of the answers is the one that we suggest.
    pub(super) is_first_suggested: bool,
}

impl<'a> Asking<'a> {
    pub(super) fn new(review: &'a Review, answers: Answers<'a>) -> Asking<'a> {
        let given = match answers {
            Answers::Suggested => &[][..],
            Answers::Given(given) => given,
        };
        let about = |answer: &'a Answer| ((answer.kind, answer.column, answer.row), &answer.reply);
        Asking {
            review,
            given: given.iter().map(about).collect(),
            is_suggested: matches!(answers, Answers::Suggested),
            open: 0,
            count: 0,
            asked: BTreeMap::new(),
        }
    }

    /// The answer and what it writes. `None`: nobody has decided.
    pub(super) fn ask(&mut self, ask: Ask) -> Option<(Reply, String)> {
        let suggested = ask.options.first().filter(|_| ask.is_first_suggested);
        let mut answer = [ask.row, None]
            .into_iter()
            .find_map(|row| self.answer(&ask, *self.given.get(&(ask.kind, ask.column, row))?));
        if answer.is_none() && self.is_suggested {
            answer = suggested.map(|(choice, text)| (Reply::Choice(*choice), text.clone()));
        }
        self.open += usize::from(answer.is_none());
        self.count += 1;
        let suggested = suggested.map(|(choice, _)| *choice);
        let item = Item {
            row: ask.row,
            old_row: ask.old_row,
            count: ask.count,
            old: ask.old,
            now: ask.now,
            options: ask.options,
            suggested,
            reply: answer.as_ref().map(|(reply, _)| reply.clone()),
            text: answer.as_ref().map(|(_, text)| text.clone()),
        };
        let items = self.asked.entry((ask.kind, ask.column)).or_default();
        items.push(item);
        answer
    }

    /// Only what was offered counts, or an own text for a cell.
    fn answer(&self, ask: &Ask, reply: &Reply) -> Option<(Reply, String)> {
        match reply {
            Reply::Choice(choice) => {
                let mut options = ask.options.iter();
                let (_, text) = options.find(|(offered, _)| offered == choice)?;
                Some((reply.clone(), text.clone()))
            }
            Reply::Text(text) => {
                let can_write = is_about_a_cell(ask.kind) && self.review.fits(text);
                can_write.then(|| (reply.clone(), text.clone()))
            }
        }
    }

    pub(super) fn questions(self) -> Vec<Question> {
        let question = |((kind, column), items)| Question {
            kind,
            column,
            items,
        };
        self.asked.into_iter().map(question).collect()
    }

    /// The old rows of all items without an answer.
    pub(super) fn open_rows(&self) -> impl Iterator<Item = usize> {
        let items = self.asked.values().flatten();
        items
            .filter(|item| item.reply.is_none())
            .filter_map(|item| item.old_row)
    }
}

fn is_about_a_cell(kind: Kind) -> bool {
    !matches!(
        kind,
        Kind::Head
            | Kind::Column
            | Kind::ShiftedRow
            | Kind::EmptiedRow
            | Kind::BlankRow
            | Kind::TotalRow
            | Kind::LooseRow
    )
}
