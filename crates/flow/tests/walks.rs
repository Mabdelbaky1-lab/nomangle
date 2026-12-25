//! Three people at work. What they have saved in Excel (`data/walks.jsonl.gz`) goes through the real engine into the list, the questions and the new CSV.

mod real;

use nomangle_core::*;
use nomangle_flow::folder::Rows;
use nomangle_flow::listing::Listing;
use nomangle_flow::page::Page;
use nomangle_flow::texts::{Words, unframed};
use nomangle_flow::world::Lang;
use serde_json::{Value, json};

use real::common::{self, report::Way};
use real::{Save, Seen};

struct Walk {
    facts: Value,
    csv: Vec<u8>,
    note: Note,
}

fn walks() -> Vec<Walk> {
    let walks = common::lines("../crates/flow/tests/data/walks.jsonl.gz");
    let walk = |facts: Value| {
        let csv = common::bytes_of(&facts, "csv");
        let how = Open::First {
            system: None,
            letters: serde_json::from_value(facts["letters"].clone()).unwrap(),
            separator: None,
        };
        let table = Table::open(csv.clone(), how, &Limits::default());
        let note = table.map_err(|why| why.code()).unwrap().note();
        Walk { facts, csv, note }
    };
    walks.map(walk).collect()
}

/// What the window says after one save.
struct Said {
    counts: Value,
    csv: Option<Vec<u8>>,
    rows: Option<Rows>,
    page: Page,
}

impl Walk {
    fn saves(&self) -> &[Value] {
        self.facts["saves"].as_array().unwrap()
    }

    fn look(&self, save: &Value, disk: (&[u8], &Rows), answers: &[Answer], rest: Rest) -> Said {
        let file = self.facts["file"].as_str().unwrap();
        let one = Save {
            csv: self.csv.clone(),
            note: self.note.clone(),
            workbook: common::workbook(&save["parts"]),
        };
        let say = |seen: Seen<'_>| {
            let list = Listing::new(Words(Lang::En), seen.facts, seen.asks, false);
            let numbers = list.numbers;
            Said {
                counts: json!({"cells": numbers.cells, "added": numbers.added, "removed": numbers.removed, "unclear": seen.asks.len()}),
                csv: seen.outcome.csv.clone(),
                rows: seen.rows,
                page: list.page(false, ""),
            }
        };
        one.look(file, disk, Answers::Given(answers), rest, say)
    }
}

/// `new` of a save, or nothing while a question is open.
fn new_csv(save: &Value) -> Option<Vec<u8>> {
    let is_there = save["new"].is_string() || save["new64"].is_string();
    is_there.then(|| common::bytes_of(save, "new"))
}

#[test]
fn the_list_counts_what_they_have_done() {
    for walk in walks() {
        let opened = Rows::opened(&walk.note);
        let disk = (&*walk.csv, &opened);
        for save in walk.saves() {
            let did = &save["did"];
            let said = walk.look(save, disk, &[], Rest::Stay);
            assert_eq!(said.counts, save["counts"], "{did}");
            assert!(said.csv == Some(common::bytes_of(save, "clear")), "{did}");

            let answers = Way::of(save).answers.unwrap();
            let said = walk.look(save, disk, &answers, Rest::Wait);
            assert_eq!(said.counts, save["decided"], "{did}");
            assert!(said.csv == new_csv(save), "{did}");
        }
    }
}

/// She writes what is clear after every save, and the next list says only what is new against the file.
#[test]
fn what_is_written_is_not_told_again() {
    let mut told = vec![];
    for walk in walks() {
        let (mut csv, mut rows) = (walk.csv.clone(), Rows::opened(&walk.note));
        for save in walk.saves() {
            let answers = Way::of(save).answers.unwrap();
            let said = walk.look(save, (&csv, &rows), &answers, Rest::Stay);
            told.push(unframed(&said.page.headline));
            (csv, rows) = (said.csv.unwrap(), said.rows.unwrap());

            let again = walk.look(save, (&csv, &rows), &answers, Rest::Stay);
            assert!(again.csv.as_ref() == Some(&csv), "{}", save["did"]);
            assert_eq!(again.rows.as_ref(), Some(&rows), "{}", save["did"]);
            let nothing =
                json!({"cells": 0, "added": 0, "removed": 0, "unclear": said.counts["unclear"]});
            assert_eq!(again.counts, nothing, "{}", save["did"]);
        }
    }
    let sara = [
        "products.csv: 39 cells changed, 1 question",
        "products.csv: 2 cells changed",
    ];
    let huda = [
        "الموظفون.csv: 3 cells changed, 2 questions",
        "الموظفون.csv: 1 row added",
    ];
    let omar = ["countries.csv: 2 cells changed, 1 row added"];
    assert_eq!(told, [&sara[..], &sara, &huda, &omar].concat());
}
