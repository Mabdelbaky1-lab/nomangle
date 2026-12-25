//! Test file 7: workbooks that no Excel writes are read right or refused, and never guessed.

mod common;

use nomangle_core::{Value as CellValue, *};
use serde_json::{Value, json};

use common::{base64, bytes_of, json, workbook};

/// All parts of a workbook that is right, and in their place those that the case has.
fn packed(case: &Value, base: &Value) -> Vec<u8> {
    if let Some(book) = case["book64"].as_str() {
        return base64(book);
    }
    let mut parts = base.clone();
    for (name, text) in case["parts"].as_object().unwrap() {
        let (plain, how) = name.split_once('|').unwrap_or((name, ""));
        let old = parts.as_object_mut().unwrap().remove(plain);
        let (name, text) = match how {
            "spaces" => {
                let spaces = " ".repeat(text.as_u64().unwrap() as usize);
                let text = old
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .replacen("<sst ", &(spaces + "<sst "), 1);
                (plain, json!(text))
            }
            _ => (name.as_str(), text.clone()),
        };
        parts[name] = text;
    }
    workbook(&parts)
}

fn limits(case: &Value) -> Limits {
    let usual = Limits::default();
    let limit = |name: &str| case["limits"][name].as_u64();
    Limits {
        unpacked: limit("unpacked").unwrap_or(usual.unpacked),
        parts: limit("parts").map_or(usual.parts, |limit| limit as usize),
        string: limit("string").map_or(usual.string, |limit| limit as usize),
        cells: limit("cells").map_or(usual.cells, |limit| limit as usize),
        ..usual
    }
}

/// The cells of the sheet with the CSV, and the new CSV with every suggested answer.
fn read(book: &[u8], csv: &[u8], limits: &Limits) -> Result<(Sheet, Option<String>), Refused> {
    let table = common::table(csv)?;
    let review = Review::new(book, csv.to_vec(), None, Allowed::default(), limits)?;
    let outcome = review.result(Answers::Suggested, Order::Old, Rest::Wait)?;
    let book = Workbook::open(book, limits)?;
    let places = find_places(&book, &table, Allowed::default())?;
    let new = outcome.csv.map(|csv| String::from_utf8(csv).unwrap());
    Ok((book.sheet(places.sheet)?, new))
}

/// `[[row, [[column, kind, value, look, places, formula], ...]], ...]`, and what is empty at the end is left out.
fn short(sheet: &Sheet) -> Value {
    let cell = |(column, cell): &(usize, Cell)| {
        let (kind, value) = match &cell.value {
            CellValue::Number(number) => ("n", json!(number)),
            CellValue::Text(text) => ("s", json!(**text)),
            CellValue::Bool(value) => ("b", json!(value)),
            CellValue::Error(text) => ("e", json!(text.as_deref())),
            CellValue::Date(text) => ("d", json!(**text)),
        };
        let formula = cell.formula.as_ref().map(|formula| &formula.text);
        let look = common::look_name(cell.look);
        without_end(vec![
            json!(column + 1),
            json!(kind),
            value,
            json!(look),
            json!(cell.places),
            json!(formula),
        ])
    };
    let row = |row: &SheetRow| json!([row.row + 1, row.cells.iter().map(cell).collect::<Vec<_>>()]);
    sheet.rows.iter().map(row).collect()
}

fn without_end(mut cell: Vec<Value>) -> Value {
    while cell.len() > 3 && matches!(cell.last(), Some(last) if last.is_null() || last == "") {
        cell.pop();
    }
    json!(cell)
}

/// Numbers stand in the file as text.
fn with_numbers(cells: &Value) -> Value {
    let mut cells = cells.clone();
    for row in cells.as_array_mut().unwrap() {
        for cell in row[1].as_array_mut().unwrap() {
            if cell[1] == "n" {
                cell[2] = json!(cell[2].as_str().unwrap().parse::<f64>().unwrap());
            }
            *cell = without_end(cell.as_array().unwrap().clone());
        }
    }
    cells
}

#[test]
fn every_workbook_is_read_right_or_refused() {
    let file = json("7-reader.json");
    let csv = bytes_of(&file, "csv");
    let mut count = 0;
    for case in file["cases"].as_array().unwrap() {
        let book = packed(case, &file["base"]);
        match (read(&book, &csv, &limits(case)), case["refused"].as_str()) {
            (Ok((sheet, new)), None) => {
                let name = &case["name"];
                assert_eq!(short(&sheet), with_numbers(&case["cells"]), "{name}");
                assert_eq!(json!(new), case["new"], "{name}");
            }
            (Err(refused), Some(code)) => assert_eq!(refused.code(), code, "{}", case["name"]),
            (Ok(_), Some(code)) => panic!("{}: read, and not refused as {code}", case["name"]),
            (Err(refused), None) => panic!("{}: {refused:?}", case["name"]),
        }
        count += 1;
    }
    println!("{count} workbooks");
    assert!(count >= 131);
}
