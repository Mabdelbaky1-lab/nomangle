//! File 3: which value and which form every cell gets, and what is too much for a sheet.
mod common;

use nomangle_core::*;
use serde_json::{Value, json};

/// The form of a column as the test files write it.
fn form(form: &Form) -> Value {
    if form.number {
        json!(["number", form.decimals])
    } else {
        json!(["text", form.why, form.row])
    }
}

/// `[row, column, value, form]`, and `true` behind it when the cell is bold.
fn cell(out: Out<'_>) -> Value {
    let value = match out.value {
        Put::Empty => Value::Null,
        Put::Number(value) => json!(value),
        Put::Text(text) => json!(text),
    };
    let mut cell = vec![
        json!(out.row + 1),
        json!(out.column + 1),
        value,
        json!(out.form.code()),
    ];
    cell.extend(out.bold.then_some(json!(true)));
    Value::Array(cell)
}

/// `csv`, or `csv parts`: texts, or a text and how often it comes.
fn csv(case: &Value) -> String {
    let part = |part: &Value| match part {
        Value::Array(many) => many[0]
            .as_str()
            .unwrap()
            .repeat(many[1].as_u64().unwrap() as usize),
        one => one.as_str().unwrap().to_owned(),
    };
    match &case["csv parts"] {
        Value::Array(parts) => parts.iter().map(part).collect(),
        _ => case["csv"].as_str().unwrap().to_owned(),
    }
}

#[test]
fn file_3_cells() {
    let file = common::json("3-cells.json");
    let cases = file["cases"].as_array().unwrap();
    for case in cases {
        let got = match common::table(csv(case).as_bytes()) {
            Err(refused) => common::refusal(&refused),
            Ok(_) if case["fits"] == json!(true) => json!({"fits": true}),
            Ok(table) => json!({
                "titles": table.titles,
                "forms": table.forms.iter().map(form).collect::<Vec<_>>(),
                "right to left": right_to_left(&table),
                "cells": cells_of(&table).map(cell).collect::<Vec<_>>(),
            }),
        };
        common::same(case, &got, &["name", "csv", "csv parts"]);
    }
    println!("{} cases", cases.len());
    assert!(cases.len() >= 55);
}

#[test]
fn file_3_names_of_the_sheet() {
    let file = common::json("3-cells.json");
    let names = file["sheet_names"].as_array().unwrap();
    for name in names {
        assert_eq!(
            sheet_name(name[0].as_str().unwrap()),
            name[1].as_str().unwrap()
        );
    }
    assert!(names.len() >= 9);
}

/// The new CSV when nobody touched the workbook that was made with this note.
fn untouched(csv: &[u8], note: &Note) -> Result<Vec<u8>, Refused> {
    let limits = Limits::default();
    let table = Table::open(csv.to_vec(), Open::Again(note), &limits)?;
    let mut packed = std::io::Cursor::new(vec![]);
    write_workbook(&table, "list", &Layout::default(), &mut packed).unwrap();
    let review = Review::new(
        packed.get_ref(),
        csv.to_vec(),
        Some(note),
        Allowed::default(),
        &limits,
    )?;
    let outcome = review.result(Answers::Suggested, Order::Old, Rest::Wait)?;
    assert!(outcome.questions.is_empty() && outcome.changed.is_empty());
    Ok(outcome.csv.unwrap())
}

#[test]
fn file_3_notes() {
    let file = common::json("3-cells.json");
    let cases = file["notes"].as_array().unwrap();
    for case in cases {
        let csv = case["csv"].as_str().unwrap().as_bytes();
        let note: Note = serde_json::from_value(case["note"].clone()).unwrap();
        let got = match untouched(csv, &note) {
            Ok(new) => json!({"new": String::from_utf8(new).unwrap()}),
            Err(refused) => common::refusal(&refused),
        };
        common::same(case, &got, &["name", "csv", "note"]);
        if case["name"] == "a new note" {
            assert_eq!(common::table(csv).unwrap().note(), note);
        }
    }
    assert!(cases.len() >= 5);
}

#[test]
fn a_note_is_the_same_one_after_it_was_kept() {
    for csv in [
        "no;code\r\n1;007\r\n",
        "\u{feff}a\n1.5\n2.25\n",
        "1;5.5\n2;6.25\n",
    ] {
        let note = common::table(csv.as_bytes()).unwrap().note();
        let kept: Note = serde_json::from_str(&serde_json::to_string(&note).unwrap()).unwrap();
        assert_eq!(kept, note);
        let again = Table::open(csv.into(), Open::Again(&kept), &Limits::default()).unwrap();
        assert_eq!(again.note(), note);
    }
}

#[test]
fn a_note_that_does_not_fit_is_made_again() {
    let csv = "id,name\r\n1,Example \u{e9}\r\n";
    let fresh = common::table(csv.as_bytes()).unwrap().note();
    let with_separator = |separator| Note {
        separator,
        ..fresh.clone()
    };
    let damaged = [
        // the first byte of the last letter in the CSV
        ("half a letter", with_separator('\u{c3}')),
        ("another sign", with_separator(':')),
        (
            "a form is missing",
            Note {
                forms: fresh.forms[1..].to_vec(),
                ..fresh.clone()
            },
        ),
        (
            "nothing in it is right",
            Note {
                separator: ';',
                letters: Alphabet::Windows(1252),
                titles: false,
                forms: vec![],
                ..fresh.clone()
            },
        ),
    ];
    for (name, note) in damaged {
        let table = Table::open(csv.into(), Open::Again(&note), &Limits::default()).unwrap();
        assert_eq!(table.note(), fresh, "{name}");
    }
}

fn parts(table: &Table, sheet: &str, layout: &Layout) -> Vec<(String, String)> {
    let mut book = std::io::Cursor::new(vec![]);
    write_workbook(table, sheet, layout, &mut book).unwrap();
    common::parts_of(book.get_ref())
}

#[test]
fn the_workbook_has_exactly_the_seven_parts_that_excel_opened() {
    let file = common::json("7-reader.json");
    let table = common::table(file["csv"].as_str().unwrap().as_bytes()).unwrap();
    let parts = parts(&table, "orders", &Layout::default());
    assert_eq!(file["base"].as_object().unwrap().len(), parts.len());
    for (name, text) in parts {
        assert_eq!(text, file["base"][&name].as_str().unwrap(), "{name}");
    }
}
