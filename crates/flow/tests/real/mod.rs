//! One save through the real engine: a CSV, a workbook as Excel saves it, and what stands on the disk at this moment.
#![allow(dead_code)] // every test file uses other parts of it

#[path = "../../../core/tests/common/mod.rs"]
pub mod common;

use std::collections::BTreeSet;

use nomangle_core::*;
use nomangle_flow::asking::{Ask, asks};
use nomangle_flow::compared::Compared;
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

impl Save {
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

    pub fn read<T>(&self, work: impl FnOnce(&Read<'_>) -> T) -> T {
        let (limits, allowed) = (Limits::default(), Allowed::default());
        let (book, csv, note) = (&self.workbook, self.csv.clone(), Some(&self.note));
        let review = Review::new(book, csv, note, allowed, &limits);
        let review = review.map_err(|why| why.code()).unwrap();
        let table = open_written(self.disk.clone(), &self.note, &limits);
        let table = table.map_err(|why| why.code()).unwrap();
        let lines = self.rows.lines();
        let disk = OnDisk::new(&table, &lines, &self.rows.columns);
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
        let compared = Compared::new(self.review, outcome, self.disk);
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
