//! Three people at work. What they have saved in Excel (`data/walks.jsonl.gz`) goes through the real engine into the list, the questions and the new CSV: first
//! step by step, and at the end through the whole program.

mod checks;
mod fake;
mod office;
mod real;
mod window;
mod work;

use std::rc::Rc;

use fake::{DOCUMENTS, Pc};
use nomangle_core::*;
use nomangle_flow::folder::Rows;
use nomangle_flow::listing::Listing;
use nomangle_flow::page::{Tone, id};
use nomangle_flow::terminal::{self, Command};
use nomangle_flow::texts::{Words, number, unframed};
use nomangle_flow::world::Lang;
use serde_json::{Value, json};

use office::Office;
use real::common::{self, report::Way};
use real::{Save, Seen};
use work::choose_the_alphabet;

/// What stands above the list when every save is written: only what is new against the file. Sara walks twice, because Excel does not always make a date of 5-5.
const WHAT_IS_NEW: [&str; 7] = [
    "products.csv: 39 cells changed, 1 question",
    "products.csv: 2 cells changed",
    "products.csv: 39 cells changed, 1 question",
    "products.csv: 2 cells changed",
    "الموظفون.csv: 3 cells changed, 2 questions",
    "الموظفون.csv: 1 row added",
    "countries.csv: 2 cells changed, 1 row added",
];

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
    let numbers = list.news.numbers;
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
    fn file(&self) -> &str {
        self.facts["file"].as_str().unwrap()
    }

    fn path(&self) -> String {
        format!("{DOCUMENTS}/{}", self.file())
    }

    /// How many cells Excel alone would have changed.
    fn damage(&self) -> String {
        number(self.facts["damage"].as_u64().unwrap() as usize)
    }

    /// The PC of this person, and what was said on it about the alphabet.
    fn pc(&self) -> Pc {
        let pc = Pc::new();
        pc.write(self.path(), &self.csv);
        if let Some(letters) = self.letters {
            choose_the_alphabet(&pc, &self.path(), letters);
        }
        let set = self.facts["region"].clone();
        pc.set(|settings| settings.region = Rc::new(move || region(&set)));
        pc
    }

    /// The CSV stands in Excel, and our window says what a double click on it would have done.
    fn at_work(&self) -> Office {
        let office = Office::open(&self.pc(), &self.path());
        let cells = self.damage();
        let harm = format!("Opened in Excel directly, at least {cells} cells");
        assert!(office.says(&harm), "{:?}", office.window.lines());
        office
    }

    /// Every save, as if nothing was written before.
    fn saves(&self) -> impl Iterator<Item = (&Value, Save)> {
        let saves = self.facts["saves"].as_array().unwrap();
        saves.iter().map(move |save| {
            let (csv, note) = (self.csv.clone(), self.note.clone());
            (save, Save::first(self.file(), csv, note, &save["parts"]))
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
        let (pc, csv) = (walk.pc(), walk.path());
        let check = Command::Check(csv.into());
        let said = pc.run(|mut world| terminal::run(&mut world, &check, Lang::En));
        let (said, code) = said.unwrap();
        let (file, cells) = (walk.file(), walk.damage());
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
    assert_eq!(told, WHAT_IS_NEW);
}

/// The whole day at the window. They open the CSV, save, answer what the walk answers, and press "Write".
#[test]
fn at_the_window_they_get_the_same_file() {
    let mut told = vec![];
    for walk in walks() {
        let mut office = walk.at_work();
        for (want, save) in walk.saves() {
            office.saves(save.workbook);
            answer(&mut office, want);
            told.push(office.window.headline());
            office.writes();
            let must = new_csv(want).unwrap_or_else(|| common::bytes_of(want, "clear"));
            let is_right = office.pc.read(walk.path()) == Some(must);
            assert!(is_right, "{}", want["did"]);
        }
    }
    assert_eq!(told, WHAT_IS_NEW);
}

/// They save and save, and press nothing. Every list counts from the file as it was opened, and the file stays that.
#[test]
fn at_the_window_every_save_counts_the_same() {
    for walk in walks() {
        let mut office = walk.at_work();
        for (want, save) in walk.saves() {
            office.saves(save.workbook);
            let counts = &want["counts"];
            let [cells, added, removed, unclear] =
                ["cells", "added", "removed", "unclear"].map(|name| &counts[name]);
            let line = format!(
                "changes changed={cells} added={added} removed={removed} unclear={unclear}"
            );
            assert_eq!(office.log().last(), Some(&line), "{}", want["did"]);
        }
        assert!(office.pc.read(walk.path()) == Some(walk.csv));
    }
}

/// The payroll program has written the list while Huda was working on it. Its work stays where it is, and hers gets a file of its own.
#[test]
fn huda_and_the_payroll_program_both_keep_their_work() {
    let walk = walks()
        .into_iter()
        .find(|walk| walk.file() == "الموظفون.csv");
    let walk = walk.unwrap();
    let mut office = Office::open_in(&walk.pc(), &walk.path(), Some(Lang::Ar));
    let mut hers = None;
    for (want, save) in walk.saves() {
        office.saves(save.workbook);
        hers = new_csv(want);
    }
    let foreign = common::bytes_of(&walk.facts, "foreign");
    office.pc.write(walk.path(), &foreign);
    office.writes();
    assert_eq!(office.name(), "conflict");
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "written");
    assert!(office.pc.read(walk.path()) == Some(foreign));
    let second = format!("{DOCUMENTS}/الموظفون (تعديلاتي).csv");
    assert!(hers.is_some() && office.pc.read(second) == hers);
}

/// The walk says which of the answers it takes. In all of them it is the value that Excel has now, and that is the first button.
fn answer(office: &mut Office, want: &Value) {
    for given in Way::of(want).answers.unwrap() {
        assert_eq!(given.reply, Reply::Choice(Choice::New));
        office.window.press(id::DECIDE);
        office.window.press(id::ANSWER);
    }
}
