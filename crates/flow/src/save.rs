//! One save of the workbook, as long as its list stands in the window: what is new against the CSV on the disk, which questions are open, and what would be
//! written. Chapters 10 and 11 of `docs/core.md`.
//!
//! It holds two CSV files and a sheet, and for a million rows that is more than a gigabyte. So whoever has one drops it as soon as its list is gone.

use std::collections::HashSet;

use nomangle_core::{
    Allowed, Answer, Answers, Col, ColName, Kind, Layout, Limits, Note, Outcome, Refused,
    Remembered, Rest, Review, Table, answers_again, open_written, remember,
};

use crate::asking::{self, Ask, asks};
use crate::compared::{Compared, Differences};
use crate::facts::{Facts, OnDisk};
use crate::folder::Rows;
use crate::listing::{self, Listing, order_line};
use crate::numbers::Did;
use crate::order::{Moved, RowOrder, has_the_same_rows};
use crate::page::{Page, Text};
use crate::texts::Words;

/// What a workbook is compared with.
pub struct Files {
    /// The CSV as it was opened for the workbook, and how it was read.
    pub opened: Vec<u8>,
    pub note: Note,
    /// The one that stands on the disk now, and which rows it has.
    pub disk: Vec<u8>,
    pub rows: Rows,
}

impl Files {
    /// As if nothing had been written since: for a second file, which holds everything that is new against the first day.
    pub fn from_the_start(opened: Vec<u8>, note: Note) -> Files {
        Files {
            disk: opened.clone(),
            rows: Rows::opened(&note),
            opened,
            note,
        }
    }
}

pub struct Save {
    w: Words,
    /// The name of the CSV.
    file: String,
    /// This person has never seen a list before.
    is_first: bool,
    review: Review,
    /// Of the CSV that was opened.
    note: Note,
    disk: Known,
    answers: Vec<Answer>,
    /// She has asked for the rows as they stand in Excel.
    wants_new_order: bool,
    /// The CSV on the disk is the one that was opened.
    is_as_opened: bool,
    found: Found,
}

/// The CSV on the disk, and where its rows and columns come from.
struct Known {
    table: Table,
    sources: Vec<Option<usize>>,
    columns: Vec<ColName>,
}

/// What the engine says when these answers are given.
struct Found {
    outcome: Outcome,
    differences: Differences,
    listing: Listing,
    order: Option<Text>,
}

/// Where a person stands in the questions.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Place {
    /// So many open questions stand before the one that is shown.
    pub at: usize,
    /// So many were answered since she began.
    pub done: usize,
    /// The box "The same answer for the others".
    pub same: bool,
}

/// What is written, with everything that is kept beside it.
pub struct New<'a> {
    pub data: &'a [u8],
    pub rows: Rows,
    pub did: Did,
}

impl Known {
    fn seen(&self) -> OnDisk<'_> {
        OnDisk::new(&self.table, &self.sources, &self.columns)
    }
}

impl Save {
    /// `memory`: what the person has said about this workbook before. `CsvChanged`: nobody knows the rows of the CSV on the disk, so somebody else wrote it.
    pub fn new(
        w: Words,
        file: &str,
        workbook: &[u8],
        files: Files,
        memory: &[Remembered],
        is_first: bool,
    ) -> Result<Save, Refused> {
        let (limits, note) = (Limits::default(), files.note);
        let table = open_written(files.disk, &note, &limits)?;
        if !files.rows.fit(&table, &note) {
            return Err(Refused::CsvChanged);
        }
        let is_as_opened = files.rows.sha256 == note.sha256;
        let disk = Known {
            table,
            sources: files.rows.lines(),
            columns: files.rows.columns,
        };
        let allowed = Allowed::default();
        let mut review = Review::new(workbook, files.opened, Some(&note), allowed, &limits)?;
        review.keep_order_of(&disk.seen().standing());
        let order = RowOrder::of(&disk.seen(), false).for_the_engine();
        let answers = match memory {
            [] => vec![], // the engine would compare everything once more to find that out
            memory => answers_again(&review, memory, order),
        };
        let found = Asked {
            w,
            file,
            is_first,
            review: &review,
            disk: &disk,
            answers: &answers,
            wants_new_order: false,
        };
        let found = found.find()?;
        Ok(Save {
            w,
            file: file.into(),
            is_first,
            review,
            note,
            disk,
            answers,
            wants_new_order: false,
            is_as_opened,
            found,
        })
    }

    // ---- what it is

    /// Everything that stands in the workbook stands in the CSV too: the new one would have the same bytes.
    pub fn is_all_written(&self) -> bool {
        self.found.has_the_same_bytes(&self.disk.table) && self.open() == 0
    }

    pub fn listing(&self) -> &Listing {
        &self.found.listing
    }

    /// So many questions have no answer yet.
    pub fn open(&self) -> usize {
        self.listing().news.asks
    }

    /// The CSV on the disk is the one that was opened: nothing was written since, or it was brought back.
    pub fn is_as_opened(&self) -> bool {
        self.is_as_opened
    }

    /// So many of her answers keep something out of the CSV that Excel shows.
    pub fn held(&self) -> usize {
        let answered = asking::decided(&self.found.outcome).into_iter();
        answered.filter(Ask::holds_back).count()
    }

    /// The sentence about the order of the rows, when Excel shows another one than the file has.
    pub fn order_line(&self) -> Option<&Text> {
        self.found.order.as_ref()
    }

    /// What the person has said, to be used again after the next save.
    pub fn memory(&self) -> Vec<Remembered> {
        remember(&self.found.outcome, &self.review)
    }

    /// Widths, hidden columns and fixed rows, as she has made them.
    pub fn layout(&self) -> &Layout {
        &self.review.layout
    }

    /// `None`: the button is grey, and nothing may be written.
    pub fn new_csv(&self) -> Option<New<'_>> {
        let news = self.listing().news;
        news.can_be_written().then(|| self.new_one()).flatten()
    }

    /// The same for a second file. That one may also hold nothing new yet, when only questions are open.
    pub fn second_csv(&self) -> Option<New<'_>> {
        let news = self.listing().news;
        news.is_right.then(|| self.new_one()).flatten()
    }

    fn new_one(&self) -> Option<New<'_>> {
        let data = self.found.outcome.csv.as_deref()?;
        let news = self.listing().news;
        Some(New {
            data,
            rows: self.look(|compared, _| compared.rows(data, &self.note)),
            did: match news.only_moved() {
                Some(_) => Did::Order,
                None => Did::Changes(news.numbers),
            },
        })
    }

    // ---- what a person says

    /// `None`: this question is not open any more.
    pub fn question(&self, place: Place) -> Option<Page> {
        let Place { at, done, same } = place;
        self.with_facts(|facts, asks| asking::page(self.w, facts, asks, at, done, same))
    }

    /// `pressed`: the number of an answer. -> the place of the next question. An error changes nothing: the answer does not count.
    pub fn answer(&mut self, place: Place, pressed: u16) -> Result<Place, Refused> {
        let Place { at, done, same } = place;
        let given = self.with_facts(|facts, asks| asking::answers(facts, asks, at, pressed, same));
        if given.is_empty() {
            // she will type it again in Excel, so this one stays open. With the box also all that are like it
            let next = |facts: &Facts<'_>, asks: &[Ask<'_>]| match same {
                true => asking::behind_the_like(facts, asks, at),
                false => at + 1,
            };
            return Ok(Place {
                at: self.with_facts(next),
                same: false,
                ..place
            });
        }
        let before = self.questions();
        // of two answers to one question the last one counts
        let answers = self.answers.iter().cloned().chain(given).collect();
        self.find_again(answers, self.wants_new_order)?;

        let now: HashSet<About> = self.questions().into_iter().collect();
        let is_open = |about: &&About| now.contains(*about);
        let open = before.iter().filter(is_open).count();
        Ok(Place {
            at: before.iter().take(at).filter(is_open).count(),
            done: done + before.len() - open,
            same: false,
        })
    }

    /// The questions that she has answered. `selected`: a line of this page.
    pub fn decided(&self, selected: Option<usize>) -> Page {
        let answered = asking::decided(&self.found.outcome);
        self.with_facts(|facts, _| listing::decided(self.w, facts, &answered, selected))
    }

    /// The question in this line is open again. -> its place among the open ones. An error changes nothing.
    pub fn ask_again(&mut self, line: usize) -> Result<Option<Place>, Refused> {
        let answered = asking::decided(&self.found.outcome);
        let Some(ask) = answered.get(line) else {
            return Ok(None);
        };
        let about = About::of(ask);
        let rows: HashSet<Option<usize>> = ask.items().map(|item| item.row).collect();
        let is_about_it = |answer: &Answer| {
            (answer.kind, answer.column) == (about.kind, about.column) && rows.contains(&answer.row)
        };
        let answers = self.answers.iter();
        let others = answers.filter(|answer| !is_about_it(answer)).cloned();
        self.find_again(others.collect(), self.wants_new_order)?;
        let at = self.questions().iter().position(|one| *one == about);
        Ok(at.map(|at| Place {
            at,
            ..Place::default()
        }))
    }

    /// "Write the rows in the new order", and back. An error changes nothing.
    pub fn turn_order(&mut self) -> Result<(), Refused> {
        self.find_again(self.answers.clone(), !self.wants_new_order)
    }

    fn find_again(&mut self, answers: Vec<Answer>, wants_new_order: bool) -> Result<(), Refused> {
        let asked = Asked {
            w: self.w,
            file: &self.file,
            is_first: self.is_first,
            review: &self.review,
            disk: &self.disk,
            answers: &answers,
            wants_new_order,
        };
        self.found = asked.find()?;
        self.answers = answers;
        self.wants_new_order = wants_new_order;
        Ok(())
    }

    fn questions(&self) -> Vec<About> {
        let asks = asks(&self.found.outcome).into_iter();
        asks.map(|ask| About::of(&ask)).collect()
    }

    // ---- the bridge to the engine

    fn with_facts<T>(&self, work: impl FnOnce(&Facts<'_>, &[Ask<'_>]) -> T) -> T {
        let asks = asks(&self.found.outcome);
        self.look(|compared, order| work(&compared.facts(&self.file, order), &asks))
    }

    fn look<T>(&self, work: impl FnOnce(&Compared<'_>, RowOrder) -> T) -> T {
        let disk = self.disk.seen();
        let order = RowOrder::of(&disk, self.wants_new_order);
        let Found {
            outcome,
            differences,
            ..
        } = &self.found;
        let compared = Compared::new(&self.review, outcome, &disk, differences);
        work(&compared, order)
    }
}

/// Which question it is, before and after another one was answered.
#[derive(PartialEq, Eq, Hash)]
struct About {
    kind: Kind,
    column: Option<Col>,
    row: Option<usize>,
    old_row: Option<usize>,
}

impl About {
    fn of(ask: &Ask<'_>) -> About {
        About {
            kind: ask.question.kind,
            column: ask.question.column,
            row: ask.first.row,
            old_row: ask.first.old_row,
        }
    }
}

/// A question to the engine: what comes out of this workbook when these answers are given?
struct Asked<'a> {
    w: Words,
    file: &'a str,
    is_first: bool,
    review: &'a Review,
    disk: &'a Known,
    answers: &'a [Answer],
    wants_new_order: bool,
}

impl Asked<'_> {
    /// Whatever is not clear stays in the new CSV as it stands in the opened one.
    fn find(&self) -> Result<Found, Refused> {
        let disk = self.disk.seen();
        let order = RowOrder::of(&disk, self.wants_new_order);
        let answers = Answers::Given(self.answers);
        let result = self
            .review
            .result(answers, order.for_the_engine(), Rest::Stay);
        let outcome = result?;
        let differences = Differences::new(self.review, &outcome, &disk);
        let compared = Compared::new(self.review, &outcome, &disk, &differences);
        let facts = compared.facts(self.file, order);
        let listing = Listing::new(self.w, &facts, &asks(&outcome), self.is_first);
        let moves_rows = facts.moves_rows();
        let found = Found {
            order: order_line(self.w, &facts),
            listing,
            outcome,
            differences,
        };
        match () {
            () if found.is_silent(&self.disk.table) => {
                Err(Refused::CheckFailed("the list is silent".into()))
            }
            // the window says that the file keeps its old order
            () if order == RowOrder::Old && moves_rows => {
                Err(Refused::CheckFailed("rows of the file move".into()))
            }
            () => Ok(found),
        }
    }
}

impl Found {
    fn has_the_same_bytes(&self, disk: &Table) -> bool {
        self.outcome.csv.as_ref() == Some(&disk.data)
    }

    /// Something is new, and no line says what. That is right in one case only: rows or new columns stand in another order. Everything else would be written
    /// without anybody having seen it: chapter 10.8, point 1.
    fn is_silent(&self, disk: &Table) -> bool {
        let news = self.listing.news;
        if news.numbers.all() > 0 || news.asks > 0 || self.has_the_same_bytes(disk) {
            return false;
        }
        match news.moved {
            Some(Moved::Rows) => {
                let new = self.outcome.csv.as_ref();
                !new.is_some_and(|new| has_the_same_rows(disk, new))
            }
            Some(Moved::Columns) => false,
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use nomangle_core::{Open, write_workbook};

    use super::*;
    use crate::names::sha256;
    use crate::world::Lang;

    fn table(csv: &str) -> Table {
        let how = Open::First {
            system: None,
            letters: None,
            separator: None,
        };
        Table::open(csv.into(), how, &Limits::default()).unwrap()
    }

    /// Nothing was typed in Excel, and `disk` is what we have written since: these rows of the CSV that was opened.
    fn save(disk: &str, rows: [Option<usize>; 3]) -> Save {
        let opened = table("no,name\n1,Tea\n2,Salt\n");
        let mut workbook = Cursor::new(vec![]);
        write_workbook(&opened, "products", &Layout::default(), &mut workbook).unwrap();
        let note = opened.note();
        let columns = Rows::opened(&note).columns;
        let files = Files {
            opened: opened.data.clone(),
            rows: Rows::pack(&sha256(disk.as_bytes()), &note.sha256, &rows, columns),
            note,
            disk: disk.into(),
        };
        let workbook = workbook.into_inner();
        Save::new(
            Words(Lang::En),
            "products.csv",
            &workbook,
            files,
            &[],
            false,
        )
        .unwrap()
    }

    fn found(disk: &str, rows: [usize; 3]) -> Found {
        save(disk, rows.map(Some)).found
    }

    /// The net below everything else. Nothing is known that falls into it, so it is tried with a CSV that does not belong to its save: other bytes, and the same
    /// values.
    #[test]
    fn what_the_list_does_not_show_is_never_written() {
        let rows = [Some(0), Some(1), Some(2)];
        let save = save("no,name\n1,Tea\n2,Salt\n", rows);
        let quoted = Known {
            table: table("no,name\n1,Tea\n2,\"Salt\"\n"),
            sources: rows.into(),
            columns: vec![ColName::Old(0), ColName::Old(1)],
        };
        let asked = Asked {
            w: save.w,
            file: &save.file,
            is_first: false,
            review: &save.review,
            disk: &quoted,
            answers: &[],
            wants_new_order: false,
        };
        let why = asked.find().err();
        assert_eq!(why, Some(Refused::CheckFailed("the list is silent".into())));
    }

    /// The last look before a list is shown. No save is known that ends here, so a list is held beside a CSV that it does not belong to.
    #[test]
    fn a_list_that_says_nothing_about_a_change_is_silent() {
        let same = "no,name\n1,Tea\n2,Salt\n";
        let nothing_new = found(same, [0, 1, 2]);
        assert!(!nothing_new.is_silent(&table(same)));
        assert!(nothing_new.is_silent(&table("no,name\n1,Tea\n2,Pepper\n")));

        let sorted = "no,name\n2,Salt\n1,Tea\n";
        let only_the_order = found(sorted, [0, 2, 1]);
        assert_eq!(only_the_order.listing.news.moved, Some(Moved::Rows));
        assert!(!only_the_order.is_silent(&table(sorted)));
        assert!(only_the_order.is_silent(&table("no,name\n2,Pepper\n1,Tea\n")));

        let one_cell = found("no,name\n1,Tea\n2,Pepper\n", [0, 1, 2]);
        assert!(!one_cell.is_silent(&table("no,name\n1,Tea\n2,Pepper\n")));
    }
}
