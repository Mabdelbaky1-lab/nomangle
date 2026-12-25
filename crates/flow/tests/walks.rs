//! Three people at work. What they have saved in Excel (`data/walks.jsonl.gz`) goes through the real engine into the list, the questions and the new CSV.

#[allow(dead_code)] // every test file uses other parts of it
mod fake;
mod real;
#[allow(dead_code)]
mod work;

use std::rc::Rc;

use fake::{DOCUMENTS, Pc};
use nomangle_core::*;
use nomangle_flow::folder::Rows;
use nomangle_flow::listing::Listing;
use nomangle_flow::page::Tone;
use nomangle_flow::terminal::{self, Command};
use nomangle_flow::texts::{Words, number, unframed};
use nomangle_flow::world::Lang;
use serde_json::{Value, json};

use real::common::{self, report::Way};
use real::{Save, Seen};
use work::choose_the_alphabet;

struct Walk {
    facts: Value,
    csv: Vec<u8>,
    note: Note,
    /// The alphabet that the person has chosen, because the file does not say it.
    letters: Option<Alphabet>,
}

fn walks() -> Vec<Walk> {
    let walks = common::lines("../crates/flow/tests/data/walks.jsonl.gz");
    let walk = |facts: Value| {
        let csv = common::bytes_of(&facts, "csv");
        let letters = serde_json::from_value(facts["letters"].clone()).unwrap();
        let how = Open::First {
            system: None,
            letters,
            separator: None,
        };
        let table = Table::open(csv.clone(), how, &Limits::default());
        let note = table.map_err(|why| why.code()).unwrap().note();
        Walk {
            facts,
            csv,
            note,
            letters,
        }
    };
    walks.map(walk).collect()
}

/// As it is set in Windows on the PC of this person.
fn region(facts: &Value) -> Region {
    let sign = |name: &str| facts[name].as_str().unwrap().chars().next().unwrap();
    Region {
        decimal: sign("decimal"),
        list: sign("list"),
        order: match facts["dates"].as_str().unwrap() {
            "dmy" => DayOrder::DayMonth,
            _ => DayOrder::MonthDay,
        },
        sign: sign("sign"),
        letters: serde_json::from_value(facts["letters"].clone()).unwrap(),
    }
}

/// What the window says after one save.
struct Said {
    counts: Value,
    csv: Option<Vec<u8>>,
    rows: Option<Rows>,
    headline: String,
    /// One line for a whole column.
    sums: Vec<String>,
}

fn say(seen: Seen<'_>) -> Said {
    let list = Listing::new(Words(Lang::En), seen.facts, seen.asks, false);
    let numbers = list.numbers;
    let page = list.page(false, "");
    let sums = page.lines.iter().filter(|line| line.tone == Tone::Strong);
    Said {
        counts: json!({
            "cells": numbers.cells,
            "added": numbers.added,
            "removed": numbers.removed,
            "unclear": seen.asks.len(),
        }),
        csv: seen.outcome.csv.clone(),
        rows: seen.rows,
        headline: unframed(&page.headline),
        sums: sums.map(|line| unframed(&line.text)).collect(),
    }
}

impl Walk {
    /// Every save, as if nothing was written before.
    fn saves(&self) -> impl Iterator<Item = (&Value, Save)> {
        let saves = self.facts["saves"].as_array().unwrap();
        let file = self.facts["file"].as_str().unwrap();
        saves.iter().map(move |save| {
            let (csv, note) = (self.csv.clone(), self.note.clone());
            (save, Save::first(file, csv, note, &save["parts"]))
        })
    }
}

/// `new` of a save, or nothing while a question is open.
fn new_csv(save: &Value) -> Option<Vec<u8>> {
    let is_there = save["new"].is_string() || save["new64"].is_string();
    is_there.then(|| common::bytes_of(save, "new"))
}

/// 1,579 cells of Sara, 128 of Huda and 12 of Omar.
#[test]
fn check_counts_what_excel_alone_would_have_changed() {
    for walk in walks() {
        let file = walk.facts["file"].as_str().unwrap();
        let csv = format!("{DOCUMENTS}/{file}");
        let pc = Pc::new();
        pc.write(&csv, &walk.csv);
        if let Some(letters) = walk.letters {
            choose_the_alphabet(&pc, &csv, letters);
        }
        let set = walk.facts["region"].clone();
        pc.set(|settings| settings.region = Rc::new(move || region(&set)));

        let check = Command::Check(csv.into());
        let said = pc.run(|mut world| terminal::run(&mut world, &check, Lang::En));
        let (said, code) = said.unwrap();
        let cells = number(walk.facts["damage"].as_u64().unwrap() as usize);
        let want = format!("{file}: Excel alone would change at least {cells} cells");
        assert_eq!(said.lines().nth(1), Some(&*want), "{said}");
        assert_eq!(code, 0);
    }
}

#[test]
fn the_list_counts_what_they_have_done() {
    let mut sums = vec![];
    for walk in walks() {
        for (want, save) in walk.saves() {
            let did = &want["did"];
            let said = save.look(Answers::Given(&[]), Rest::Stay, say);
            assert_eq!(said.counts, want["counts"], "{did}");
            assert!(said.csv == Some(common::bytes_of(want, "clear")), "{did}");
            sums.push(said.sums.join(""));

            let answers = Way::of(want).answers.unwrap();
            let said = save.look(Answers::Given(&answers), Rest::Wait, say);
            assert_eq!(said.counts, want["decided"], "{did}");
            assert!(said.csv == new_csv(want), "{did}");
        }
    }
    // Sara has more changes than anybody reads one by one
    let [most, all] = ["Price: 39 up", "Price: 40 up"];
    assert_eq!(sums, [most, most, most, all, "", "", ""]);
}

/// She writes what is clear after every save, and the next list says only what is new against the file.
#[test]
fn what_is_written_is_not_told_again() {
    let mut told = vec![];
    for walk in walks() {
        let (mut disk, mut rows) = (walk.csv.clone(), Rows::opened(&walk.note));
        for (want, mut save) in walk.saves() {
            let answers = Way::of(want).answers.unwrap();
            (save.disk, save.rows) = (disk, rows);
            let said = save.look(Answers::Given(&answers), Rest::Stay, say);
            told.push(said.headline);

            (save.disk, save.rows) = (said.csv.unwrap(), said.rows.unwrap());
            let again = save.look(Answers::Given(&answers), Rest::Stay, say);
            assert!(again.csv.as_ref() == Some(&save.disk), "{}", want["did"]);
            assert_eq!(again.rows.as_ref(), Some(&save.rows), "{}", want["did"]);
            let mut nothing = json!({"cells": 0, "added": 0, "removed": 0});
            nothing["unclear"] = said.counts["unclear"].clone();
            assert_eq!(again.counts, nothing, "{}", want["did"]);
            (disk, rows) = (save.disk, save.rows);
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
