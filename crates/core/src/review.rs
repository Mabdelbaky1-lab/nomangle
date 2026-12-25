//! `CORE.md`, chapter 10. The new CSV and its check

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    Old,
    New,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rest {
    Wait,
    Stay,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Reply {
    Choice(Choice),
    Text(String),
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Col {
    Old(usize),
    New(usize),
} // from 0: a column of the CSV, or the place of a new one in the sheet
#[derive(Clone, PartialEq, Debug)]
pub struct Answer {
    pub kind: Kind,
    pub column: Option<Col>,
    pub row: Option<usize>,
    pub reply: Reply,
} // row None: all rows of this question
pub enum Answers<'a> {
    Suggested,
    Given(&'a [Answer]),
}
pub struct Item {
    pub row: Option<usize>,
    pub old_row: Option<usize>,
    pub count: usize,
    pub old: Option<String>,
    pub now: String,
    pub options: Vec<(Choice, String)>,
    pub suggested: Option<Choice>,
    pub reply: Option<Reply>,
    pub text: Option<String>,
}
pub struct Question {
    pub kind: Kind,
    pub column: Option<Col>,
    pub items: Vec<Item>,
}
pub struct Change {
    pub row: usize,
    pub old_row: usize,
    pub column: Col,
    pub old: String,
    pub new: String,
    pub how: Source,
    pub look: Vec<LookAt>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    New,
    Formula,
    Answer(Choice),
    Text,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LookAt {
    Title,
    Empty,
    Twice,
    Zero,
    Sign,
    High(u64),
    Low(u64),
    /// Also a barcode in a column that has none: the scanner was read into the wrong cell (`SPEC.md` 4.1, rule 4).
    Length,
    Year,
    Space,
    Edge,
    Break,
    Hidden,
}
pub enum Waiting {
    Cell(Change),
    Added { row: usize, cells: Vec<String> },
    Removed { old_row: usize, cells: Vec<String> },
}
/// One row of the new CSV. `source`: its row in the opened CSV. `row`: its row in the sheet. `waits`: it stands there as it was opened, because a question about it is open.
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    pub source: Option<usize>,
    pub row: Option<usize>,
    pub texts: Vec<String>,
    pub origins: Vec<Col>,
    pub waits: bool,
}
pub struct Outcome {
    pub lines: Vec<Line>, // every row of the new CSV, in its order
    pub csv: Option<Vec<u8>>,
    pub open: usize,
    pub questions: Vec<Question>,
    pub changed: Vec<Change>,
    pub added: Vec<AddedRow>,
    pub removed: Vec<RemovedRow>,
    pub waiting: Vec<Waiting>,
    pub moved: usize,
    pub moved_by: Option<(usize, bool)>,
    pub columns_in: Vec<usize>,
    pub notes: Vec<Notice>,
    pub warnings: Vec<Notice>,
}
pub struct AddedRow {
    pub row: usize,
    pub cells: Vec<String>,
    pub count: usize,
    pub look: Vec<LookAt>,
}
pub struct RemovedRow {
    pub old_row: usize,
    pub cells: Vec<String>,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Notice {
    Formulas(usize),
    HiddenRows(usize),
    OtherSheets(usize),
    FirstQuotes(usize),
    FirstBreaks(usize),
    FirstLetters(usize),
    ManyRemoved(usize, usize),
    MostChanged(usize, usize),
    EqualRows(usize),
    CopyDiffers(String),
}
pub struct Review {/* the table, the sheet and all decisions */}
impl Review {
    pub fn new(
        workbook: &[u8],
        csv: Vec<u8>,
        note: Option<&Note>,
        allowed: Allowed,
        limits: &Limits,
    ) -> Result<Review, Refused> {
        todo!()
    }
    pub fn result(
        &self,
        answers: Answers<'_>,
        order: Order,
        rest: Rest,
    ) -> Result<Outcome, Refused> {
        todo!()
    } // fast: called again after every answer
    pub fn standing(&self, outcome: &Outcome) -> Vec<Standing> {
        todo!()
    } // the new rows, to be compared with the disk: PLAN.md 1.3
    pub fn opened(&self) -> Vec<Standing> {
        todo!()
    } // the opened CSV in the same form
    pub fn title(&self, column: Col) -> String {
        todo!()
    } // for the window and the list, 11.2
}
