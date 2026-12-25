//! One save through the real engine: a CSV, a workbook as Excel saves it, and what stands on the disk at this moment.
#![allow(dead_code)] // every test file uses other parts of it

#[path = "../../../core/tests/common/mod.rs"]
pub mod common;

use nomangle_core::*;
use nomangle_flow::asking::{Ask, asks};
use nomangle_flow::compared::Compared;
use nomangle_flow::facts::{Facts, OnDisk};
use nomangle_flow::folder::Rows;
use nomangle_flow::order::RowOrder;

pub struct Save {
    /// The CSV that was opened for the workbook.
    pub csv: Vec<u8>,
    pub note: Note,
    pub workbook: Vec<u8>,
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
    /// `disk`: the CSV that stands there now, and its rows.
    pub fn look<T>(
        &self,
        file: &str,
        disk: (&[u8], &Rows),
        answers: Answers<'_>,
        rest: Rest,
        look: impl FnOnce(Seen<'_>) -> T,
    ) -> T {
        let limits = Limits::default();
        let none = Allowed::default();
        let review = Review::new(
            &self.workbook,
            self.csv.clone(),
            Some(&self.note),
            none,
            &limits,
        );
        let review = review.map_err(|why| why.code()).unwrap();
        let (data, rows) = disk;
        let table = open_written(data.to_vec(), &self.note, &limits);
        let table = table.map_err(|why| why.code()).unwrap();
        let lines = rows.lines();
        let disk = OnDisk::new(&table, &lines, &rows.columns);
        let order = RowOrder::of(&disk, false);
        let outcome = review.result(answers, order.for_the_engine(), rest);
        let outcome = outcome.map_err(|why| why.code()).unwrap();
        let compared = Compared::new(&review, &outcome, &disk);
        let new = outcome.csv.as_ref();
        look(Seen {
            outcome: &outcome,
            facts: &compared.facts(file, order),
            asks: &asks(&outcome),
            table: &table,
            rows: new.map(|new| compared.rows(new, &self.note)),
        })
    }
}
