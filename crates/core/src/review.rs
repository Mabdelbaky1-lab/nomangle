//! The new CSV: every row of the sheet beside its old one, the questions, the list of changes, and the last check.
//! Chapter 10 of `docs/core.md`.
//!
//! The workbook is always compared with the CSV that was opened. Nothing is written to a disk here.

mod alone;
mod asking;
mod check;
mod lines;
mod new_columns;
mod one_line;
mod outcome;
mod partners;
mod reasons;
mod rows;
mod slots;
mod style;

use std::sync::Arc;

use serde::{Deserialize, Serialize};

pub(crate) use self::new_columns::NewColumn;
use self::partners::{Before, Partners};
pub(crate) use self::reasons::Reasons;
use self::rows::Row;
use self::style::Style;
use crate::signs::without_spaces;
use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// Sorting in Excel does not touch the file.
    Old,
    /// The rows as they stand in the sheet.
    New,
}

/// What happens to everything else while a question is open?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rest {
    /// There is no CSV yet.
    Wait,
    /// It is written, and a row with an open question stays as it was.
    Stay,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub enum Reply {
    Choice(Choice),
    /// The person has typed what is to be written.
    Text(String),
}

/// A column in a question or in the list of changes. They have two kinds of numbers, because an answer for column 4 of the CSV
/// must never count for a new one that stands in place 4.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Col {
    /// A column of the CSV.
    Old(usize),
    /// A column that the CSV does not have, by its place in the sheet.
    New(usize),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Answer {
    pub kind: Kind,
    pub column: Option<Col>,
    /// In the sheet. `None`: all rows of this question.
    pub row: Option<usize>,
    pub reply: Reply,
}

#[derive(Clone, Copy)]
pub enum Answers<'a> {
    Suggested,
    Given(&'a [Answer]),
}

/// One cell, row or column of a question.
#[derive(Clone, PartialEq, Debug)]
pub struct Item {
    /// In the sheet.
    pub row: Option<usize>,
    pub old_row: Option<usize>,
    /// Empty rows that stand together are one item.
    pub count: usize,
    /// The old text. `None` in a new row.
    pub old: Option<String>,
    /// What a person sees there now.
    pub now: String,
    /// The answers, and what each of them writes.
    pub options: Vec<(Choice, String)>,
    pub suggested: Option<Choice>,
    /// `None`: the person has not decided.
    pub reply: Option<Reply>,
    /// What the answer writes.
    pub text: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Question {
    pub kind: Kind,
    pub column: Option<Col>,
    pub items: Vec<Item>,
}

/// A cell that is another one in the new CSV.
#[derive(Clone, PartialEq, Debug)]
pub struct Change {
    /// In the sheet.
    pub row: usize,
    pub old_row: usize,
    pub column: Col,
    pub old: String,
    pub new: String,
    pub how: Source,
    /// Why it deserves a second look.
    pub look: Vec<LookAt>,
}

/// Where a new text comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    /// The cell says it, or the person has chosen the value of the workbook.
    New,
    Formula,
    Answer(Choice),
    /// The person has typed it into the window.
    Text,
}

impl Source {
    /// Its name in `vectors/`.
    pub fn code(self) -> &'static str {
        match self {
            Source::New => "new",
            Source::Formula => "formula",
            Source::Answer(choice) => choice.code(),
            Source::Text => "text",
        }
    }
}

/// Why a change deserves a second look. Nobody has to decide anything.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LookAt {
    Title,
    Empty,
    Twice,
    Zero,
    Sign,
    /// So many times higher.
    High(u64),
    Low(u64),
    /// Also a barcode in a column that has none: the scanner was read into the wrong cell.
    Length,
    Year,
    /// Only white space is another one.
    Space,
    /// White space at an end.
    Edge,
    Break,
    /// Its row or its column cannot be seen.
    Hidden,
}

impl LookAt {
    /// Its name in `texts.csv` (behind `why.`) and in `vectors/`.
    pub fn code(self) -> &'static str {
        match self {
            LookAt::Title => "title",
            LookAt::Empty => "empty",
            LookAt::Twice => "twice",
            LookAt::Zero => "zero",
            LookAt::Sign => "sign",
            LookAt::High(_) => "high",
            LookAt::Low(_) => "low",
            LookAt::Length => "length",
            LookAt::Year => "year",
            LookAt::Space => "space",
            LookAt::Edge => "edge",
            LookAt::Break => "break",
            LookAt::Hidden => "hidden",
        }
    }
}

/// What is not in the new CSV yet, because a question is open.
#[derive(Clone, PartialEq, Debug)]
pub enum Waiting {
    Cell(Change),
    Added { row: usize, cells: Vec<String> },
    Removed { old_row: usize, cells: Vec<String> },
}

/// One row of the new CSV.
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    /// Its row in the opened CSV. `None`: a new one.
    pub source: Option<usize>,
    /// Its row in the sheet. `None`: nothing of it stands there.
    pub row: Option<usize>,
    pub texts: Vec<String>,
    /// The column of each text. All lines of one length share this list.
    pub origins: Arc<[Col]>,
    /// It stands here as it was opened, because a question about it is open.
    pub waits: bool,
}

/// What a workbook makes of the CSV.
#[derive(Clone, PartialEq, Debug)]
pub struct Outcome {
    /// Every row of the new CSV, in its order.
    pub lines: Vec<Line>,
    /// `None` while everything waits for an answer.
    pub csv: Option<Vec<u8>>,
    /// So many questions have no answer.
    pub open: usize,
    pub questions: Vec<Question>,
    /// These three name only what is in the new CSV.
    pub changed: Vec<Change>,
    pub added: Vec<AddedRow>,
    pub removed: Vec<RemovedRow>,
    pub waiting: Vec<Waiting>,
    /// So many old rows stand somewhere else in the sheet.
    pub moved: usize,
    /// The column by which they were sorted, and whether its highest value stands first.
    pub moved_by: Option<(usize, bool)>,
    /// The places of the new columns that went in.
    pub columns_in: Vec<usize>,
    pub notes: Vec<Notice>,
    pub warnings: Vec<Notice>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct AddedRow {
    /// In the sheet.
    pub row: usize,
    pub cells: Vec<String>,
    /// Empty rows that stand together are one entry.
    pub count: usize,
    pub look: Vec<LookAt>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct RemovedRow {
    pub old_row: usize,
    pub cells: Vec<String>,
}

/// What is told without a question. The numbers say how many, and of how many.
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
    /// The name of the sheet.
    CopyDiffers(String),
}

impl Notice {
    /// Its name in `texts.csv` and in `vectors/`.
    pub fn code(&self) -> &'static str {
        match self {
            Notice::Formulas(_) => "formulas",
            Notice::HiddenRows(_) => "hidden-rows",
            Notice::OtherSheets(_) => "other-sheets",
            Notice::FirstQuotes(_) => "first-quotes",
            Notice::FirstBreaks(_) => "first-breaks",
            Notice::FirstLetters(_) => "first-letters",
            Notice::ManyRemoved(..) => "many-removed",
            Notice::MostChanged(..) => "most-changed",
            Notice::EqualRows(_) => "equal-rows",
            Notice::CopyDiffers(_) => "copy-differs",
        }
    }
}

/// Where the titles stand now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Head {
    /// On top, or there are none.
    Fine,
    Moved,
    Gone,
}

/// The workbook beside the untouched CSV, with everything that can be said before a person answers. Rows and columns count from 0.
pub struct Review {
    pub(crate) table: Table,
    pub(crate) places: Places,
    /// How the person left the sheet.
    pub layout: Layout,
    sheet: Sheet,
    /// For every place of the sheet the column of the CSV that stands there.
    columns: Vec<Option<usize>>,
    /// To be added to a number that is a day.
    shift: f64,
    /// Results of formulas can be old.
    by_hand: bool,
    facts: Vec<Facts>,
    style: Style,
    /// The rows of the CSV down to the last one with something in it. Empty lines behind it cannot be seen in Excel: they stay.
    pub(crate) old_count: usize,
    /// The rows of the sheet down to the last one with something in a column of the CSV.
    found: usize,
    /// The column that names every old row.
    pub(crate) key: Option<usize>,
    /// The same among the columns that are still there.
    name: Option<usize>,
    rows: Vec<Row>,
    head: Head,
    /// From left to right.
    pub(crate) extra: Vec<NewColumn>,
    /// The new file and its questions may have so many texts.
    most_texts: usize,
    notes: Vec<Notice>,
    warnings: Vec<Notice>,
}

impl Review {
    /// `csv`: the untouched copy from the day when the workbook was made. `note`: what was kept beside it.
    pub fn new(
        workbook: &[u8],
        csv: Vec<u8>,
        note: Option<&Note>,
        allowed: Allowed,
        limits: &Limits,
    ) -> Result<Review, Refused> {
        let first = Open::First {
            system: None,
            letters: None,
            separator: None,
        };
        let table = Table::open(csv, note.map_or(first, Open::Again), limits)?;
        let book = Workbook::open(workbook, limits)?;
        let places = find_places(&book, &table, allowed)?;
        let sheet = book.sheet(places.sheet)?;
        let mut review = Review::beside(table, places, sheet, &book.contents, limits);
        if review.found == 0 && review.old_count > 0 {
            return Err(Refused::SheetEmpty);
        }
        review.find_rows(limits)?;
        review.take_notes(&book)?;
        Ok(review)
    }

    fn beside(
        table: Table,
        places: Places,
        sheet: Sheet,
        contents: &Contents,
        limits: &Limits,
    ) -> Review {
        let mut columns = vec![];
        for (column, place) in places.now.iter().enumerate() {
            if let Some(place) = *place {
                columns.resize(columns.len().max(place + 1), None);
                columns[place] = Some(column);
            }
        }
        let has_text = |row: &usize| table.texts(*row).any(|text| !text.is_empty());
        let last = (0..table.rows.len()).rfind(has_text);
        let stands_in = |row: &&SheetRow| {
            let mut cells = row.cells.iter();
            cells.any(|(place, _)| columns.get(*place).is_some_and(Option::is_some))
        };
        let found = sheet.rows.iter().rfind(stands_in);
        let facts: Vec<Facts> = (0..table.width).map(|at| Facts::of(&table, at)).collect();
        Review {
            layout: layout_of(&sheet, &places.now, &table),
            old_count: last.map_or(0, |last| last + 1),
            found: found.map_or(0, |last| last.row + 1),
            shift: contents.shift,
            by_hand: contents.by_hand,
            style: Style::of(&table, &facts),
            key: None,
            name: None,
            rows: vec![],
            head: Head::Fine,
            extra: vec![],
            most_texts: limits.cells.saturating_mul(2),
            notes: vec![],
            warnings: vec![],
            table,
            places,
            sheet,
            columns,
            facts,
        }
    }

    fn find_rows(&mut self, limits: &Limits) -> Result<(), Refused> {
        let before = Before::of(self);
        let partners = Partners::of(self, &before, limits)?;
        (self.name, self.key) = self.names(&partners);
        let mut rows = self.rows_of(&partners, limits)?;
        self.ask_about_lone_columns(&mut rows, &partners, &before);
        self.head = self.head_of(&rows, &partners);
        self.extra = self.find_new_columns(&mut rows, &partners);
        self.rows = rows;
        Ok(())
    }

    /// The column that names every old row below the titles, among those that are still there and among all.
    fn names(&self, partners: &Partners) -> (Option<usize>, Option<usize>) {
        let first = self.table.first();
        let below = partners.old.get(first..).unwrap_or_default();
        let name = key_column(below).and_then(|at| partners.alive.get(at).copied());
        if partners.alive.len() == self.table.width {
            return (name, name);
        }
        let put = |row: usize| {
            let fields = self.table.rows.get(row).map_or(0, |row| row.fields.len());
            (0..fields)
                .map(|column| self.table.put(row, column).into())
                .collect()
        };
        let all: Vec<Vec<Key>> = (first..self.old_count).map(put).collect();
        (name, key_column(&all))
    }

    fn take_notes(&mut self, book: &Workbook<'_>) -> Result<(), Refused> {
        let cells = (0..self.found).flat_map(|row| self.cells(row));
        let formulas = cells.filter(|(_, cell)| cell.formula.is_some()).count();
        let hidden = self.sheet.hidden.range(..self.found).count();
        let others = book.contents.sheets.len().saturating_sub(1);
        for (count, notice) in [
            (formulas, Notice::Formulas(formulas)),
            (hidden, Notice::HiddenRows(hidden)),
            (others, Notice::OtherSheets(others)),
        ] {
            if count > 0 {
                self.notes.push(notice);
            }
        }
        // the person may have worked in the copy
        for copy in &book.contents.copies {
            let name = book.contents.sheets.get(*copy).map(|sheet| &sheet.name);
            if *copy != self.places.sheet
                && let Some(name) = name
                && !has_same_values(&book.sheet(*copy)?, &self.sheet)
            {
                self.warnings.push(Notice::CopyDiffers(name.clone()));
            }
        }
        Ok(())
    }

    /// The new rows in the form that can be compared with the CSV on the disk.
    pub fn standing(&self, outcome: &Outcome) -> Vec<Standing> {
        let titles = self.extra.iter().map(|column| column.title.as_str());
        let places = self.extra.iter().map(|column| column.place);
        let names: Vec<(usize, ColName)> = places.zip(ColName::new_ones(titles)).collect();
        let name = |column: &Col| match column {
            Col::Old(column) => Some(ColName::Old(*column)),
            Col::New(place) => {
                let found = names
                    .binary_search_by_key(place, |(place, _)| *place)
                    .ok()?;
                names.get(found).map(|(_, name)| name.clone())
            }
        };
        let standing = |line: &Line| {
            let cells = line.origins.iter().zip(&line.texts);
            let filled = cells.filter(|(_, text)| !text.is_empty());
            Standing {
                source: line.source,
                cells: filled
                    .filter_map(|(column, text)| Some((name(column)?, text.clone())))
                    .collect(),
                waits: line.waits,
            }
        };
        outcome.lines.iter().map(standing).collect()
    }

    /// The opened CSV in the same form.
    pub fn opened(&self) -> Vec<Standing> {
        let standing = |row| {
            let cells = self.table.texts(row).enumerate();
            let filled = cells.filter(|(_, text)| !text.is_empty());
            Standing {
                source: Some(row),
                cells: filled
                    .map(|(column, text)| (ColName::Old(column), text.into_owned()))
                    .collect(),
                waits: false,
            }
        };
        (0..self.table.rows.len()).map(standing).collect()
    }

    /// What a person calls this column: its title, or the letter that she sees in Excel when the title is empty or stands there twice.
    pub fn title(&self, column: Col) -> String {
        let head = self.table.head.filter(|_| self.table.titles);
        let old: Vec<_> = head.map_or(vec![], |head| self.table.texts(head).collect());
        let new = || self.extra.iter().map(|column| column.title.as_str());
        let (title, place) = match column {
            Col::Old(column) => {
                let place = self.places.now.get(column).copied().flatten();
                (
                    old.get(column).map(|title| &**title),
                    place.unwrap_or(column),
                )
            }
            Col::New(place) => {
                let mut columns = self.extra.iter();
                let found = columns.find(|column| column.place == place);
                (found.map(|column| column.title.as_str()), place)
            }
        };
        let title = title.unwrap_or_default();
        let count = old
            .iter()
            .map(|title| &**title)
            .chain(new())
            .filter(|other| *other == title)
            .count();
        if count > 1 || without_spaces(title).is_empty() {
            column_letters(place)
        } else {
            title.into()
        }
    }

    /// Everything that stands in a row of the sheet, a formula as a formula. New columns count behind those of the CSV.
    pub(crate) fn content(&self, row: usize) -> Vec<(usize, String)> {
        let cells = self.sheet.row(row).map_or(&[][..], |row| &row.cells);
        let content = |(place, cell): &(usize, Cell)| {
            let column = self.column_at(*place).unwrap_or(self.table.width + place);
            let text = match &cell.formula {
                Some(formula) => format!("={}", formula.text),
                None => self.shown(Some(cell)).into_owned(),
            };
            (column, text)
        };
        let mut content: Vec<(usize, String)> = cells.iter().map(content).collect();
        content.sort_unstable_by_key(|(column, _)| *column);
        content
    }

    /// The columns of the CSV that are still in the sheet.
    fn alive(&self) -> impl Iterator<Item = usize> {
        let now = self.places.now.iter().enumerate();
        now.filter_map(|(column, place)| place.map(|_| column))
    }

    fn column_at(&self, place: usize) -> Option<usize> {
        self.columns.get(place).copied().flatten()
    }

    fn cell(&self, row: usize, column: usize) -> Option<&Cell> {
        let place = self.places.now.get(column).copied().flatten()?;
        self.sheet.row(row)?.cell(place)
    }

    /// The filled cells of a row in the columns of the CSV.
    fn cells(&self, row: usize) -> impl Iterator<Item = (usize, &Cell)> {
        let cells = self.sheet.row(row).map_or(&[][..], |row| &row.cells);
        cells
            .iter()
            .filter_map(|(place, cell)| Some((self.column_at(*place)?, cell)))
    }

    fn is_blank(&self, row: usize) -> bool {
        self.cells(row).next().is_none()
    }

    fn is_number_column(&self, column: usize) -> bool {
        self.facts.get(column).is_some_and(|facts| facts.number)
    }
}

fn has_same_values(one: &Sheet, other: &Sheet) -> bool {
    fn values(row: &SheetRow) -> impl Iterator<Item = (usize, &Value)> {
        row.cells.iter().map(|(place, cell)| (*place, &cell.value))
    }
    let is_same = |(one, other): (&SheetRow, &SheetRow)| {
        one.row == other.row && values(one).eq(values(other))
    };
    one.rows.len() == other.rows.len() && one.rows.iter().zip(&other.rows).all(is_same)
}
