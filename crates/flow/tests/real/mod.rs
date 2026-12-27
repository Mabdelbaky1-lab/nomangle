//! One save through the real engine: a CSV, a workbook as Excel saves it, and what stands on the disk at this moment.
#![allow(dead_code)] // every test file uses other parts of it

#[path = "../../../core/tests/common/mod.rs"]
pub mod common;
#[path = "../../../core/tests/excel/mod.rs"]
pub mod excel;

use std::collections::BTreeSet;

use nomangle_core::*;
use nomangle_flow::asking::{Ask, asks};
use nomangle_flow::compared::{Compared, Differences};
use nomangle_flow::facts::{Facts, OnDisk};
use nomangle_flow::folder::Rows;
use nomangle_flow::order::RowOrder;
use serde_json::Value;

pub struct Save {
    /// The name of the CSV.
    pub file: String,
    /// As it was opened for the workbook.
    pub csv: Vec<u8>,
    pub note: Note,
    pub workbook: Vec<u8>,
    /// As it stands on the disk now, and its rows.
    pub disk: Vec<u8>,
    pub rows: Rows,
}

/// The engine has read the workbook and the disk.
pub struct Read<'a> {
    save: &'a Save,
    pub review: &'a Review,
    /// The CSV on the disk.
    pub table: &'a Table,
    disk: &'a OnDisk<'a>,
    order: RowOrder,
}

/// What the program knows when it shows the list.
pub struct Seen<'a> {
    pub outcome: &'a Outcome,
    pub facts: &'a Facts<'a>,
    pub asks: &'a [Ask<'a>],
    /// The CSV on the disk.
    pub table: &'a Table,
    /// To be kept when the new CSV is written.
    pub rows: Option<Rows>,
}

/// Every workbook in `vectors/` that the program takes, with the name of its case. In file 17 something is written already.
pub fn saves() -> impl Iterator<Item = (String, Save)> {
    let files = ["8-attacks", "16-books", "18-two-doubts"].into_iter();
    let first = files.flat_map(|file| {
        let cases: Vec<Value> = common::lines(&format!("{file}.jsonl.gz")).collect();
        let named = move |case: Value| Some((format!("{file}: {}", case["name"]), taken(&case)?));
        cases.into_iter().filter_map(named)
    });
    let second = common::lines("17-second-save.jsonl.gz");
    let second = second.map(|case| (format!("17: {}", case["name"]), Save::second(&case)));
    first.chain(second)
}

/// `None`: the program does not take this workbook, for example because a column was deleted.
fn taken(case: &Value) -> Option<Save> {
    let csv = common::bytes_of(case, "csv");
    let note = common::report::note(&csv, &case["system"]).ok()?;
    let save = Save::first("shop.csv", csv, note, &case["parts"]);
    save.review().is_ok().then_some(save)
}

impl Save {
    /// A CSV, and what a person has made of its rows in Excel. `sheet`: in the short form of `excel::after_work`. `now`: the place of each column in the sheet.
    pub fn worked(csv: &str, sheet: &[Value], now: &[usize]) -> Save {
        let table = common::table(csv.as_bytes()).map_err(|why| why.code());
        let table = table.unwrap();
        let now: Vec<Option<usize>> = now.iter().copied().map(Some).collect();
        let note = table.note();
        Save {
            file: "shop.csv".into(),
            workbook: excel::after_work(&table, sheet, &now),
            disk: csv.into(),
            rows: Rows::opened(&note),
            csv: csv.into(),
            note,
        }
    }

    /// Nothing is written yet.
    pub fn first(file: &str, csv: Vec<u8>, note: Note, parts: &Value) -> Save {
        Save {
            file: file.into(),
            workbook: common::workbook(parts),
            disk: csv.clone(),
            rows: Rows::opened(&note),
            csv,
            note,
        }
    }

    /// A case of `vectors/17-second-save.jsonl.gz`: something is written already.
    pub fn second(case: &Value) -> Save {
        let text = |name: &str| case[name].as_str().unwrap().as_bytes().to_vec();
        let csv = text("csv");
        let table = common::table(&csv).map_err(|why| why.code());
        let note = table.unwrap().note();
        let rows = case["disk rows"].as_array().unwrap();
        let source = |row: &Value| Some(row[0].as_u64()? as usize - 1);
        let sources: Vec<Option<usize>> = rows.iter().map(source).collect();
        // in this file the new columns stand behind the old ones, and two with the same title by their number
        let cells = rows.iter().map(|row| row[1].as_object().unwrap());
        let names = cells.flat_map(|cells| cells.keys());
        let new: BTreeSet<&str> = names.filter_map(|name| name.strip_prefix("new ")).collect();
        let new = new.into_iter().map(|name| ColName::New(name.into()));
        let columns = (0..note.columns).map(ColName::Old).chain(new).collect();
        Save {
            disk: text("disk"),
            rows: Rows::pack("", &note.sha256, &sources, columns),
            ..Save::first("shop.csv", csv, note, &case["parts"])
        }
    }

    /// `rest`: what happens to everything else while a question is open.
    pub fn look<T>(&self, answers: Answers<'_>, rest: Rest, look: impl FnOnce(Seen<'_>) -> T) -> T {
        self.read(|read| read.look(&read.result(answers, rest), look))
    }

    /// The new CSV is written, and the person saves the same workbook again.
    pub fn after(&self, csv: &[u8], rows: &Rows) -> Save {
        let written = self.written(csv).note().sha256;
        assert_eq!([&rows.sha256, &rows.opened], [&written, &self.note.sha256]);
        Save {
            disk: csv.to_vec(),
            rows: rows.clone(),
            csv: self.csv.clone(),
            note: self.note.clone(),
            workbook: self.workbook.clone(),
            file: self.file.clone(),
        }
    }

    /// A CSV that we have written, or the one that was opened.
    fn written(&self, csv: &[u8]) -> Table {
        let table = open_written(csv.to_vec(), &self.note, &Limits::default());
        table.map_err(|why| why.code()).unwrap()
    }

    fn review(&self) -> Result<Review, Refused> {
        let (limits, allowed) = (Limits::default(), Allowed::default());
        let (book, csv, note) = (&self.workbook, self.csv.clone(), Some(&self.note));
        Review::new(book, csv, note, allowed, &limits)
    }

    pub fn read<T>(&self, work: impl FnOnce(&Read<'_>) -> T) -> T {
        let mut review = self.review().map_err(|why| why.code()).unwrap();
        let table = self.written(&self.disk);
        let lines = self.rows.lines();
        let disk = OnDisk::new(&table, &lines, &self.rows.columns);
        review.keep_order_of(&disk.standing());
        work(&Read {
            save: self,
            review: &review,
            table: &table,
            order: RowOrder::of(&disk, false),
            disk: &disk,
        })
    }
}

impl Read<'_> {
    pub fn result(&self, answers: Answers<'_>, rest: Rest) -> Outcome {
        let order = self.order.for_the_engine();
        let outcome = self.review.result(answers, order, rest);
        outcome.map_err(|why| why.code()).unwrap()
    }

    pub fn look<T>(&self, outcome: &Outcome, look: impl FnOnce(Seen<'_>) -> T) -> T {
        let differences = Differences::new(self.review, outcome, self.disk);
        let compared = Compared::new(self.review, outcome, self.disk, &differences);
        let new = outcome.csv.as_ref();
        look(Seen {
            outcome,
            facts: &compared.facts(&self.save.file, self.order),
            asks: &asks(outcome),
            table: self.table,
            rows: new.map(|new| compared.rows(new, &self.save.note)),
        })
    }
}
