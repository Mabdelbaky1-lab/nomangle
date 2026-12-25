//! File 2: a text becomes rows of raw fields.
//! START: when `Table::open` is written, this goes through it and looks at `prefix` and `head` too.

mod common;

use nomangle_core::{LineEnd, Refused, find_separator, read_rows, text_of};

#[test]
fn file_2_fields() {
    let file = common::json("2-fields.json");
    let mut ran = 0;
    for case in file["cases"].as_array().unwrap() {
        let (name, csv) = (
            case["name"].as_str().unwrap(),
            case["csv"].as_str().unwrap(),
        );
        // the line of Excel, chapter 3, point 1
        let cut = csv.find(['\r', '\n']).unwrap_or(csv.len());
        let said = csv[..cut]
            .to_lowercase()
            .strip_prefix("sep=")
            .and_then(|sign| sign.parse::<char>().ok());
        let said = said.filter(|sign| ",;\t|".contains(*sign));
        let line_end = if csv[cut..].starts_with("\r\n") {
            2
        } else {
            usize::from(cut < csv.len())
        };
        let text = if said.is_some() {
            &csv[cut + line_end..]
        } else {
            csv
        };
        let separator = said.unwrap_or_else(|| find_separator(text));
        let rows = read_rows(text, separator, 1 + usize::from(said.is_some()), None);
        ran += 1;
        if case["refused"].is_string() {
            let line = case["facts"]["line"].as_u64().unwrap() as usize;
            assert_eq!(rows, Err(Refused::OpenQuote { line }), "{name}");
            continue;
        }
        assert_eq!(
            separator.to_string(),
            case["separator"].as_str().unwrap(),
            "{name}"
        );
        let rows = rows.unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
        let raw: Vec<Vec<&str>> = rows
            .iter()
            .map(|row| {
                row.fields
                    .iter()
                    .map(|field| &text[field.clone()])
                    .collect()
            })
            .collect();
        assert_eq!(serde_json::json!(raw), case["raw"], "{name}");
        let ends: Vec<&str> = rows.iter().map(|row| sign(row.end)).collect();
        assert_eq!(serde_json::json!(ends), case["ends"], "{name}");
        let texts: Vec<Vec<_>> = raw
            .iter()
            .map(|row| row.iter().map(|raw| text_of(raw)).collect())
            .collect();
        let expected = if case["texts"].is_null() {
            &case["raw"]
        } else {
            &case["texts"]
        };
        assert_eq!(&serde_json::json!(texts), expected, "{name}");

        // all fields, separators and line ends together are the text again
        let again: String = raw
            .iter()
            .zip(&rows)
            .map(|(row, one)| row.join(&separator.to_string()) + sign(one.end))
            .collect();
        assert_eq!(again, text, "{name}");
    }
    println!("{ran} cases");
    assert!(ran >= 46, "only {ran} cases");
}

#[test]
fn a_file_that_no_sheet_can_hold_is_counted_and_not_kept() {
    let most = "\n".repeat(1_048_576);
    assert_eq!(
        read_rows(&most, ',', 1, None).map(|rows| rows.len()),
        Ok(1_048_576)
    );
    assert_eq!(
        read_rows(&(most + "x\n"), ',', 1, None),
        Err(Refused::TooManyRows(1_048_577))
    );
}

fn sign(end: LineEnd) -> &'static str {
    match end {
        LineEnd::None => "",
        LineEnd::Lf => "\n",
        LineEnd::Cr => "\r",
        LineEnd::CrLf => "\r\n",
    }
}
