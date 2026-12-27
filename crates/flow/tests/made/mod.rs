//! One save of a workbook, made up by hand: a CSV on the disk, and what the engine says about the sheet beside it.
//!
//! Nothing in here knows a rule: each test writes down the facts that it is about, and only what fits together by itself is filled in (a changed cell stands in
//! the new CSV too). That the engine really says such things is proven with the real one, in `drawn.rs`.
//!
//! **Rows are the numbers that Excel shows**, from 1. Columns are `Col`, from 0.
#![allow(dead_code)] // every test file uses other parts of it

use std::sync::Arc;

use nomangle_core::*;
use nomangle_flow::facts::{Facts, Known, OnDisk};
use nomangle_flow::order::RowOrder;
use nomangle_flow::shape::Shape;

/// Every kind of question.
pub const KINDS: [Kind; 32] = [
    Kind::Head,
    Kind::Alone,
    Kind::Column,
    Kind::Error,
    Kind::NoResult,
    Kind::Stale,
    Kind::Long,
    Kind::Twin,
    Kind::Zeros,
    Kind::Plus,
    Kind::Apostrophe,
    Kind::Date,
    Kind::MaybeDate,
    Kind::Percent,
    Kind::Truth,
    Kind::Form,
    Kind::Decimals,
    Kind::Comma,
    Kind::Spelling,
    Kind::Digits,
    Kind::Far,
    Kind::Word,
    Kind::Hidden,
    Kind::Equals,
    Kind::Letters,
    Kind::Merged,
    Kind::Titles,
    Kind::ShiftedRow,
    Kind::EmptiedRow,
    Kind::BlankRow,
    Kind::TotalRow,
    Kind::LooseRow,
];

pub struct Made {
    pub file: String,
    pub disk: Table,
    /// The rows and columns of the CSV on the disk, by those of the opened one.
    pub sources: Vec<Option<usize>>,
    pub columns: Vec<ColName>,
    /// The columns that were added in Excel: their place in the sheet, and their title.
    pub added_columns: Vec<(usize, String)>,
    /// The column with the names of the rows.
    pub name: Option<usize>,
    /// When these are numbers: the column with the names that people use.
    pub called: Option<usize>,
    pub outcome: Outcome,
    pub since: Since,
    pub changed: Vec<(Named, Change)>,
    pub sums: Vec<ColumnSummary>,
    pub order: RowOrder,
}

impl Made {
    /// The CSV as it was opened, and nothing is changed in the workbook.
    pub fn new(file: &str, csv: &str) -> Made {
        let how = Open::First {
            system: None,
            letters: Some(Alphabet::Utf8),
            separator: Some(','),
        };
        let disk = Table::open(csv.as_bytes().to_vec(), how, &Limits::default()).unwrap();
        let line = |row: usize| Line {
            source: Some(row),
            on_disk: None,
            row: Some(row),
            texts: disk.texts(row).map(|text| text.into_owned()).collect(),
            origins: (0..disk.rows[row].fields.len()).map(Col::Old).collect(),
            waits: false,
        };
        let rows = disk.rows.len();
        Made {
            file: file.into(),
            sources: (0..rows).map(Some).collect(),
            columns: (0..disk.width).map(ColName::Old).collect(),
            added_columns: vec![],
            name: None,
            called: None,
            outcome: Outcome {
                lines: (0..rows).map(line).collect(),
                csv: Some(vec![]),
                open: 0,
                questions: vec![],
                changed: vec![],
                added: vec![],
                removed: vec![],
                waiting: vec![],
                moved: 0,
                moved_by: None,
                columns_in: vec![],
                notes: vec![],
                warnings: vec![],
            },
            since: Since::default(),
            changed: vec![],
            sums: vec![],
            order: RowOrder::Old,
            disk,
        }
    }

    pub fn look<T>(&self, look: impl FnOnce(&Facts<'_>) -> T) -> T {
        look(&Facts {
            file: &self.file,
            shape: Shape::of(&self.disk),
            known: self,
            name: self.name,
            disk: &OnDisk::new(&self.disk, &self.sources, &self.columns),
            outcome: &self.outcome,
            since: &self.since,
            changed: &self.changed,
            sums: &self.sums,
            order: self.order,
        })
    }

    /// A cell that is different from the one that was opened, and from the one on the disk.
    pub fn change(&mut self, row: usize, column: Col, new: &str) -> &mut Change {
        let change = self.change_back(row, column, new).clone();
        self.outcome.changed.push(change);
        &mut self.changed.last_mut().unwrap().1
    }

    /// A cell that was changed and written, and now it is again as it was opened.
    pub fn change_back(&mut self, row: usize, column: Col, new: &str) -> &mut Change {
        let old_row = row - 1;
        let name = self.column_name(column);
        let place = self.columns.iter().position(|column| *column == name);
        let old = place.map_or_else(String::new, |place| {
            self.disk.text_at(old_row, place).into_owned()
        });
        let change = Change {
            row: old_row,
            old_row,
            column,
            old: old.clone(),
            new: new.into(),
            how: Source::New,
            look: vec![],
        };
        self.since.changed.push((old_row, name, old, new.into()));
        let named = Known::row(self, Some(old_row), Some(old_row), Some(column));
        self.changed.push((named, change));
        &mut self.changed.last_mut().unwrap().1
    }

    /// An open question. Its rows stand in the new CSV as they were opened.
    pub fn ask(&mut self, kind: Kind, column: Option<Col>, items: Vec<Item>) {
        for item in &items {
            let waits = |line: &&mut Line| item.old_row.is_some() && line.source == item.old_row;
            if let Some(line) = self.outcome.lines.iter_mut().find(waits) {
                line.waits = true;
            }
        }
        self.outcome.open += items.len();
        self.outcome.questions.push(Question {
            kind,
            column,
            items,
        });
    }

    /// A question that she has answered: `item.reply`.
    pub fn decide(&mut self, kind: Kind, column: Option<Col>, item: Item) {
        self.outcome.questions.push(Question {
            kind,
            column,
            items: vec![item],
        });
    }

    /// A clear change in a row with an open question.
    pub fn wait(&mut self, row: usize, column: Col, new: &str) {
        self.change_back(row, column, new);
        self.since.changed.pop();
        let change = self.changed.pop().unwrap().1;
        self.outcome.waiting.push(Waiting::Cell(change));
    }

    /// A column that was added in Excel, with its title and what stands in some of the rows.
    pub fn add_column(&mut self, place: usize, title: &str, texts: &[(usize, &str)]) {
        let column = Col::New(place);
        self.added_columns.push((place, title.into()));
        self.since.columns_in.push(self.column_name(column));
        self.outcome.columns_in.push(place);
        let titles = self.disk.head.filter(|_| self.disk.titles);
        for line in &mut self.outcome.lines {
            let text = texts.iter().find(|(row, _)| line.row == Some(row - 1));
            let text = match line.source {
                Some(row) if titles == Some(row) => title,
                _ => text.map_or("", |(_, text)| *text),
            };
            line.texts.push(text.into());
            line.origins = line.origins.iter().copied().chain([column]).collect();
        }
    }

    /// A row that was added in Excel.
    pub fn add(&mut self, row: usize, texts: &[&str], look: &[LookAt]) {
        let texts: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
        self.since.added.push(self.outcome.lines.len());
        self.outcome.lines.push(Line {
            source: None,
            on_disk: None,
            row: Some(row - 1),
            origins: Arc::from_iter((0..texts.len()).map(Col::Old)),
            texts: texts.clone(),
            waits: false,
        });
        self.outcome.added.push(AddedRow {
            row: row - 1,
            cells: texts,
            count: 1,
            look: look.to_vec(),
            strange: vec![],
        });
    }

    /// A row of the disk that is not in the sheet any more.
    pub fn remove(&mut self, row: usize) {
        let old_row = row - 1;
        self.since.removed.push(old_row);
        let lines = &mut self.outcome.lines;
        let place = lines.iter().position(|line| line.source == Some(old_row));
        let place = place.expect("a row of the CSV");
        lines.remove(place);
        for added in &mut self.since.added {
            *added -= usize::from(*added > place);
        }
        self.outcome.removed.push(RemovedRow {
            old_row,
            cells: self
                .disk
                .texts(old_row)
                .map(|text| text.into_owned())
                .collect(),
        });
    }

    fn column_name(&self, column: Col) -> ColName {
        match column {
            Col::Old(column) => ColName::Old(column),
            new => {
                let names = self.new_columns();
                let found = names.into_iter().find(|(column, _)| *column == new);
                found.expect("a column that was added before").1
            }
        }
    }
}

impl Known for Made {
    fn title(&self, column: Col) -> String {
        match column {
            Col::Old(column) => self.disk.title(column),
            Col::New(place) => {
                let mut columns = self.added_columns.iter();
                let found = columns.find(|(added, _)| *added == place);
                let title = found.map(|(_, title)| title.clone());
                let title = title.filter(|title| !title.is_empty());
                title.unwrap_or_else(|| column_letters(place))
            }
        }
    }

    fn place(&self, column: Col) -> Option<usize> {
        match column {
            Col::Old(place) | Col::New(place) => Some(place),
        }
    }

    fn new_columns(&self) -> Vec<(Col, ColName)> {
        let places = self.added_columns.iter().map(|(place, _)| Col::New(*place));
        let titles = self.added_columns.iter().map(|(_, title)| title.as_str());
        places.zip(ColName::new_ones(titles)).collect()
    }

    fn row(&self, row: Option<usize>, old_row: Option<usize>, changed: Option<Col>) -> Named {
        let below_the_titles = |row: &usize| self.disk.head != Some(*row);
        let old = old_row.filter(below_the_titles);
        let line = || {
            let mut lines = self.outcome.lines.iter();
            lines.find(|line| line.source.is_none() && line.row == row)
        };
        let text = |column: Option<usize>| {
            let column = column.filter(|column| changed != Some(Col::Old(*column)))?;
            let text = match (old_row, old) {
                (Some(_), old) => self.disk.text_at(old?, column).into_owned(),
                (None, _) => line()?.texts.get(column)?.clone(),
            };
            Some(text).filter(|text| !text.is_empty())
        };
        Named {
            name: text(self.name),
            called: text(self.called),
        }
    }
}

/// One cell or row of a question, without the answers of the person.
pub fn item(row: usize, old: Option<&str>, now: &str, options: &[(Choice, &str)]) -> Item {
    Item {
        row: Some(row - 1),
        old_row: old.map(|_| row - 1),
        count: 1,
        old: old.map(str::to_owned),
        now: now.into(),
        options: options
            .iter()
            .map(|(choice, text)| (*choice, text.to_string()))
            .collect(),
        suggested: options.first().map(|(choice, _)| *choice),
        reply: None,
        text: None,
    }
}

/// The usual question: the old text is suggested.
pub fn keep_or(row: usize, old: &str, choice: Choice, new: &str) -> Item {
    item(row, Some(old), new, &[(Choice::Keep, old), (choice, new)])
}
