//! Small files that would need more memory than there is, or an endless time.

mod common;
mod excel;

use nomangle_core::*;
use serde_json::{Value, json};

#[test]
fn one_very_long_row_counts_for_all_rows() {
    let csv = ",".repeat(16_383) + "\n" + &"1\n".repeat(10_000);
    let refused = common::table(csv.as_bytes()).err();
    assert_eq!(refused, Some(Refused::TooManyCells(10_001 * 16_384)));
    let csv = ",".repeat(16_383) + "\n" + &"1\n".repeat(1_000);
    assert!(common::table(csv.as_bytes()).is_ok());
}

/// The new CSV with these rows in the sheet, when so many cells are allowed.
fn new_file(
    csv: &str,
    (rows, now): (&[Value], &[Option<usize>]),
    cells: usize,
    answers: Answers<'_>,
) -> Result<Option<Vec<u8>>, Refused> {
    let table = common::table(csv.as_bytes()).unwrap();
    let book = excel::after_work(&table, rows, now);
    let limits = Limits {
        cells,
        ..Limits::default()
    };
    let review = Review::new(&book, table.data, None, Allowed::default(), &limits)?;
    let outcome = review.result(answers, Order::Old, Rest::Wait)?;
    Ok(outcome.csv)
}

fn is_too_large(result: &Result<Option<Vec<u8>>, Refused>) -> bool {
    matches!(result, Err(Refused::TooLarge(why)) if why.ends_with("texts"))
}

/// Twenty new columns between the first and the second one. Each of them has only a title, and every row gets twenty fields more.
#[test]
fn new_columns_make_every_row_longer() {
    let csv = "a,b,c\n".to_owned() + &"1,x,y\n".repeat(9);
    let titles: serde_json::Map<String, Value> = (2..22)
        .map(|place| (place.to_string(), json!(["s", "new"])))
        .collect();
    let mut rows: Vec<Value> = (1..=10).map(Value::from).collect();
    rows[0] = json!([1, titles]);
    let now = [Some(0), Some(21), Some(22)];
    let new = |cells, choice| {
        let answer = |place| Answer {
            kind: Kind::Column,
            column: Some(Col::New(place)),
            row: None,
            reply: Reply::Choice(choice),
        };
        let answers: Vec<Answer> = (1..21).map(answer).collect();
        new_file(&csv, (&rows, &now), cells, Answers::Given(&answers))
    };
    // ten rows with 23 fields
    let long = new(115, Choice::In).unwrap().unwrap();
    assert_eq!(long.iter().filter(|sign| **sign == b',').count(), 220);
    assert!(is_too_large(&new(114, Choice::In)));
    assert_eq!(new(114, Choice::Out), Ok(Some(csv.clone().into())));
}

/// Behind a very long row many with one cell: each of them is a question, and shows all its empty cells.
#[test]
fn a_question_about_a_row_shows_the_whole_row() {
    let csv = (0..500)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(",")
        + "\n";
    let csv = csv.clone() + &csv.replace(',', ",1");
    let row = |row| {
        if row < 3 {
            json!(row)
        } else {
            json!([null, {"1": ["s", "a remark"]}])
        }
    };
    let rows: Vec<Value> = (1..=100).map(row).collect();
    let now: Vec<Option<usize>> = (0..500).map(Some).collect();
    let new = |cells| new_file(&csv, (&rows, &now), cells, Answers::Suggested);
    assert_eq!(new(30_000), Ok(Some(csv.clone().into())));
    assert!(is_too_large(&new(20_000)));
}

/// The search for the rows needs a place for every row in every column: 402 rows and 500 columns, and ten times as many places as cells are allowed.
#[test]
fn one_very_long_row_makes_the_search_for_rows_too_large() {
    let csv = (0..500)
        .map(|n| n.to_string())
        .collect::<Vec<_>>()
        .join(",")
        + "\n"
        + &(1..=200).map(|n| format!("{n}\n")).collect::<String>();
    let rows: Vec<Value> = (1..=201).map(Value::from).collect();
    let now: Vec<Option<usize>> = (0..500).map(Some).collect();
    let new = |cells| new_file(&csv, (&rows, &now), cells, Answers::Suggested);
    assert_eq!(new(20_100), Ok(Some(csv.clone().into())));
    let why = "rows of very different lengths".to_owned();
    assert_eq!(new(20_099), Err(Refused::TooLarge(why)));
}

#[test]
fn a_question_keeps_more_than_one_text() {
    let rows: String = (1..=100).map(|n| format!("Example {n},1.50\n")).collect();
    let csv = "name,price\n".to_owned() + &rows;
    let row = |row| {
        if row == 1 {
            json!(1)
        } else {
            json!([row, {"2": ["e", "#N/A"]}])
        }
    };
    let rows: Vec<Value> = (1..=101).map(row).collect();
    let now = [Some(0), Some(1)];
    let new = |cells| new_file(&csv, (&rows, &now), cells, Answers::Suggested);
    assert_eq!(new(500), Ok(Some(csv.clone().into())));
    assert!(is_too_large(&new(300)));
}

/// A workbook keeps a long text once, in however many cells it stands. In the new CSV it stands in every row.
#[test]
fn one_long_text_in_many_cells() {
    let csv: String = (1..=30).map(|n| format!("{n},x\n")).collect();
    let table = common::table(csv.as_bytes()).unwrap();
    let limits = Limits {
        csv_bytes: 10_000,
        ..Limits::default()
    };
    let new = |count| {
        let row = |row| match row {
            row if row <= count => json!([row, {"2": ["s", "a".repeat(1_000)]}]),
            row => json!(row),
        };
        let rows: Vec<Value> = (1..=30).map(row).collect();
        let book = excel::after_work(&table, &rows, &[Some(0), Some(1)]);
        let review = Review::new(&book, csv.clone().into(), None, Allowed::default(), &limits);
        review.err()
    };
    assert_eq!(new(10), None);
    let why = "the texts in the cells".to_owned();
    assert_eq!(new(11), Some(Refused::TooLarge(why)));
}
