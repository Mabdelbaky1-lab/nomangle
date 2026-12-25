//! Empty rows that stand together are one question, but they are still several rows.

mod common;
mod excel;

use nomangle_core::*;
use serde_json::{Value, json};

const CSV: &str = "id,name,shelf\n1,Example One,A\n2,Example Two,B\n3,Example Three,C\n";

/// These rows stand in the sheet, and the empty ones from the row with this number on go into the file as empty lines.
fn outcome(rows: Value, empty: usize) -> Outcome {
    let table = common::table(CSV.as_bytes()).unwrap();
    let book = excel::after_work(&table, rows.as_array().unwrap(), &excel::unmoved(&table));
    let (allowed, limits) = (Allowed::default(), Limits::default());
    let review = Review::new(&book, table.data, None, allowed, &limits).unwrap();
    let answers = [Answer {
        kind: Kind::BlankRow,
        column: None,
        row: Some(empty),
        reply: Reply::Choice(Choice::Empty),
    }];
    let answers = Answers::Given(&answers);
    review.result(answers, Order::Old, Rest::Wait).unwrap()
}

#[test]
fn every_line_knows_its_own_row() {
    let outcome = outcome(json!([1, 2, [null, {}], [null, {}], [null, {}], 3, 4]), 2);
    let csv = String::from_utf8(outcome.csv.unwrap()).unwrap();
    assert_eq!(
        csv,
        "id,name,shelf\n1,Example One,A\n,,\n,,\n,,\n2,Example Two,B\n3,Example Three,C\n"
    );
    let rows: Vec<Option<usize>> = outcome.lines.iter().map(|line| line.row).collect();
    assert_eq!(rows, (0..7).map(Some).collect::<Vec<_>>());
}

/// The last row is a question, and nobody knows yet whether it is the row that is missing. So nothing new goes in.
#[test]
fn all_of_them_wait() {
    let remark = json!([null, {"2": ["s", "a remark"]}]);
    let outcome = outcome(json!([1, 2, [null, {}], [null, {}], 3, remark]), 2);
    assert_eq!(outcome.csv, None, "nothing is left to be written");
    let empty = outcome.waiting.iter().find_map(|waiting| match waiting {
        Waiting::Added(row) if row.cells.iter().all(String::is_empty) => Some(row),
        _ => None,
    });
    let empty = empty.unwrap();
    assert_eq!((empty.row, empty.count), (2, 2));
}
