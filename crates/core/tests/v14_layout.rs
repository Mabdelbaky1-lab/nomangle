//! Test file 14: how the person left the sheet is there again in the next workbook.

mod common;

use nomangle_core::*;
use serde_json::{Value, json};

/// Our own workbook with the columns and the fixed part of this case, as Excel has saved them.
fn saved(table: &Table, case: &Value) -> Vec<u8> {
    let mut parts: serde_json::Map<_, _> = parts(table, &Layout::default()).into_iter().collect();
    let sheet = parts["xl/worksheets/sheet1.xml"].as_str().unwrap();
    let sheet = with(sheet, "sheetViews", case["sheetViews"].as_str().unwrap());
    let sheet = with(&sheet, "cols", case["cols"].as_str().unwrap());
    parts["xl/worksheets/sheet1.xml"] = json!(sheet);
    common::workbook(&Value::Object(parts))
}

fn parts(table: &Table, layout: &Layout) -> Vec<(String, Value)> {
    let parts = common::parts_of(&book(table, layout)).into_iter();
    parts.map(|(name, text)| (name, json!(text))).collect()
}

fn book(table: &Table, layout: &Layout) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    write_workbook(table, "orders", layout, &mut out).unwrap();
    out.into_inner()
}

/// The sheet with another element of this name.
fn with(sheet: &str, name: &str, element: &str) -> String {
    let (before, rest) = sheet.split_once(&format!("<{name}>")).unwrap();
    let (_, after) = rest.split_once(&format!("</{name}>")).unwrap();
    format!("{before}{element}{after}")
}

fn read(book: &[u8]) -> Sheet {
    let book = Workbook::open(book, &Limits::default()).unwrap();
    book.sheet(0).unwrap()
}

fn widths<'a>(sheet: &'a Sheet, table: &Table) -> Vec<Option<&'a f64>> {
    let columns = 0..table.width;
    columns.map(|column| sheet.widths.get(&column)).collect()
}

fn from_one(columns: &[usize]) -> Vec<usize> {
    columns.iter().map(|column| column + 1).collect()
}

/// The way that a person takes: work, save, and open the next export with the same titles.
fn layout(case: &Value, table: &Table) {
    let now: Vec<usize> = serde_json::from_value(case["now"].clone()).unwrap();
    let now: Vec<_> = now.iter().map(|place| Some(place - 1)).collect();
    let layout = layout_of(&read(&saved(table, case)), &now, table);
    let next = read(&book(table, &layout));
    let other = layout.widths.iter();
    let other = other.map(|(column, width)| json!([column + 1, width]));
    let hidden: Vec<usize> = next.hidden_columns.iter().copied().collect();
    let got = json!({
        "layout": {
            "widths": other.collect::<Vec<_>>(),
            "hidden": from_one(&layout.hidden),
            "frozen": layout.frozen,
        },
        "next": {
            "widths": widths(&next, table),
            "hidden": from_one(&hidden),
            "frozen": next.frozen,
        },
    });
    common::same(case, &got, &["name", "sheetViews", "cols", "now"]);
}

#[test]
fn what_a_person_changed_about_the_sheet_is_there_again() {
    let file = common::json("14-layout.json");
    let table = common::table(file["csv"].as_str().unwrap().as_bytes()).unwrap();
    assert_eq!(json!(layout_key(&table)), file["layout_key"]);
    let own: Vec<f64> = serde_json::from_value(file["own"].clone()).unwrap();
    let own: Vec<_> = own.iter().map(Some).collect();
    assert_eq!(
        widths(&read(&book(&table, &Layout::default())), &table),
        own
    );
    let cases = file["cases"].as_array().unwrap();
    cases.iter().for_each(|case| layout(case, &table));
    println!("{} sheets", cases.len());
    assert!(cases.len() >= 8);
}
