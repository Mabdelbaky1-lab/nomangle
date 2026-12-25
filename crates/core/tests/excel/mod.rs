//! A workbook as Excel saves it after some work, made from the short form of a sheet that `vectors/README.md` describes.
#![allow(dead_code)]

use std::io::{Cursor, Read};

use nomangle_core::*;
use serde_json::{Value, json};

use crate::common;

const SHEET: &str = "'orders'!";

/// `5`: row 5 of the CSV as we have put it. `[5, {"3": cell}]`: the same with other cells, `null` is an emptied one.
/// `[null, {"1": cell}]`: a new row. `now`: where every column of the CSV stands in the sheet, `None` when it was deleted.
pub fn after_work(table: &Table, sheet: &[Value], now: &[Option<usize>]) -> Vec<u8> {
    let mut parts = our_workbook(table);
    let mut forms = vec![("General".to_owned(), false)];
    let row = |(row, short)| row_xml(table, row, short, now, &mut forms);
    let rows: String = sheet.iter().enumerate().map(row).collect();
    parts["xl/worksheets/sheet1.xml"] =
        json!(main("worksheet", &format!("<sheetData>{rows}</sheetData>")));
    parts["xl/styles.xml"] = json!(styles(&forms));
    parts["xl/workbook.xml"] = json!(with_columns_at(
        parts["xl/workbook.xml"].as_str().unwrap(),
        now
    ));
    common::workbook(&parts)
}

/// Every column where we have put it.
pub fn unmoved(table: &Table) -> Vec<Option<usize>> {
    (0..table.width).map(Some).collect()
}

fn our_workbook(table: &Table) -> Value {
    let mut book = Cursor::new(Vec::new());
    write_workbook(table, "orders", &Layout::default(), &mut book).unwrap();
    let mut book = zip::ZipArchive::new(book).unwrap();
    let mut parts = json!({});
    for number in 0..book.len() {
        let mut part = book.by_index(number).unwrap();
        let mut text = String::new();
        part.read_to_string(&mut text).unwrap();
        parts[&*part.name().unwrap()] = json!(text);
    }
    parts
}

/// Excel moves our hidden names together with their columns.
fn with_columns_at(contents: &str, now: &[Option<usize>]) -> String {
    let mut areas = contents.split(SHEET);
    let mut out = areas.next().unwrap().to_owned();
    for (area, place) in areas.zip(now) {
        let letters = place.map(column_letters);
        out += &letters.map_or("#REF!".into(), |letters| {
            format!("{SHEET}${letters}:${letters}")
        });
        out += &area[area.find('<').unwrap()..];
    }
    out
}

fn row_xml(
    table: &Table,
    row: usize,
    short: &Value,
    now: &[Option<usize>],
    forms: &mut Vec<(String, bool)>,
) -> String {
    let (old, new) = match short {
        Value::Array(row) => (&row[0], row[1].as_object()),
        old => (old, None),
    };
    let mut cells = std::collections::BTreeMap::new();
    if let Some(old) = old.as_u64() {
        let put = (0..table.width)
            .filter_map(|column| Some((now[column]?, put_cell(table, old as usize - 1, column)?)));
        cells.extend(put);
    }
    for (column, cell) in new.into_iter().flatten() {
        let column = column.parse::<usize>().unwrap() - 1;
        if cell.is_null() {
            cells.remove(&column);
        } else {
            cells.insert(column, cell.clone());
        }
    }
    let cell = |(column, cell): (&usize, &Value)| {
        let place = format!("{}{}", column_letters(*column), row + 1);
        cell_xml(&place, cell, forms)
    };
    let cells: String = cells.iter().map(cell).collect();
    format!(r#"<row r="{}">{cells}</row>"#, row + 1)
}

/// The cell that we have put into the workbook, in the short form.
fn put_cell(table: &Table, row: usize, column: usize) -> Option<Value> {
    match table.put(row, column) {
        Put::Empty => None,
        Put::Text(text) => Some(json!(["s", text])),
        Put::Number(number) => {
            let (_, places) = as_number(&table.text_at(row, column)).unwrap();
            Some(json!(["n", number.to_string(), "", places]))
        }
    }
}

/// `[kind, value, look, places, formula]`, and what is empty at the end is left out.
fn cell_xml(place: &str, cell: &Value, forms: &mut Vec<(String, bool)>) -> String {
    let style = style_of(cell, forms);
    let formula = cell[4]
        .as_str()
        .map_or(String::new(), |text| format!("<f>{}</f>", xml_text(text)));
    let value = |text: &str| format!("<v>{}</v>", xml_text(text));
    let (kind, content) = match (cell[0].as_str().unwrap(), &cell[1]) {
        ("n", number) => ("n", formula + &value(number.as_str().unwrap())),
        ("s", text) if formula.is_empty() => {
            let text = xml_text(text.as_str().unwrap());
            (
                "inlineStr",
                format!(r#"<is><t xml:space="preserve">{text}</t></is>"#),
            )
        }
        ("s", text) => ("str", formula + &value(text.as_str().unwrap())),
        ("b", is_true) => (
            "b",
            formula + &value(if is_true == true { "1" } else { "0" }),
        ),
        ("d", day) => ("d", formula + &value(day.as_str().unwrap())),
        // a formula without a result
        (_, Value::Null) => ("n", formula),
        (_, error) => ("e", formula + &value(error.as_str().unwrap())),
    };
    format!(r#"<c r="{place}" s="{style}" t="{kind}">{content}</c>"#)
}

/// The place of the form that this cell needs, in the list of all forms.
fn style_of(cell: &Value, forms: &mut Vec<(String, bool)>) -> usize {
    let places = cell[3].as_u64().map(|places| places as usize);
    let code = match (cell[2].as_str().unwrap_or_default(), places) {
        ("date", _) => "yyyy-mm-dd".into(),
        ("percent", _) => "0%".into(),
        ("pad", places) => "0".repeat(places.unwrap()),
        ("other", _) => "0.00E+00".into(),
        (_, None) => "General".into(),
        (_, Some(0)) => "0".into(),
        (_, Some(places)) => format!("0.{}", "0".repeat(places)),
    };
    let form = (code, cell[2] == "mark");
    let known = forms.iter().position(|other| *other == form);
    known.unwrap_or_else(|| {
        forms.push(form);
        forms.len() - 1
    })
}

fn styles(forms: &[(String, bool)]) -> String {
    let (mut codes, mut cells) = (String::new(), String::new());
    for (number, (code, has_mark)) in (164..).zip(forms) {
        codes += &format!(r#"<numFmt numFmtId="{number}" formatCode="{code}"/>"#);
        cells += &format!(
            r#"<xf numFmtId="{number}" quotePrefix="{}"/>"#,
            u8::from(*has_mark)
        );
    }
    main(
        "styleSheet",
        &format!("<numFmts>{codes}</numFmts><cellXfs>{cells}</cellXfs>"),
    )
}

fn main(element: &str, content: &str) -> String {
    format!(
        r#"<{element} xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">{content}</{element}>"#
    )
}
