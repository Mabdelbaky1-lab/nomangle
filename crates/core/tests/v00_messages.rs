//! File 0: every refusal has the code of its sentence, and the 32 questions stand in their order.
mod common;

use nomangle_core::*;
use serde_json::{Value, json};

#[test]
fn file_0_every_refusal_has_its_code() {
    let all = [
        Refused::Empty,
        Refused::TooBig,
        Refused::NotCsv(OtherFile::Pdf),
        Refused::ZeroBytes,
        Refused::LettersBroken {
            letters: Alphabet::Utf8,
            line: 1,
        },
        Refused::LettersMixed { line: 1 },
        Refused::LettersNotExact(Alphabet::Windows(1252)),
        Refused::OpenQuote { line: 1 },
        Refused::TooManyRows(1),
        Refused::TooManyColumns(1),
        Refused::TooManyCells(1),
        Refused::TextTooLong { row: 1, column: 1 },
        Refused::NewerRules,
        Refused::CsvChanged,
        Refused::NotXlsx,
        Refused::NotComplete,
        Refused::Broken(String::new()),
        Refused::TooLarge(String::new()),
        Refused::OtherFile,
        Refused::SheetGone,
        Refused::SheetEmpty,
        Refused::SheetUnknown,
        Refused::MarksBroken(String::new()),
        Refused::ColumnDeleted(vec![]),
        Refused::ColumnMoved,
        Refused::CheckFailed(String::new()),
    ];
    let file = common::json("0-messages.json");
    let codes: Vec<&Value> = file["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| &case[0])
        .collect();
    assert_eq!(
        json!(all.iter().map(Refused::code).collect::<Vec<_>>()),
        json!(codes)
    );
    println!("{} cases", codes.len());
    assert!(codes.len() >= 26);

    let again: Vec<&str> = all
        .iter()
        .filter(|refused| refused.try_again())
        .map(Refused::code)
        .collect();
    assert_eq!(again, ["not-complete", "broken"]);
}

#[test]
fn file_0_the_questions_stand_in_their_order() {
    let file = common::json("0-messages.json");
    let names = file["kinds"].as_array().unwrap();
    let kinds: Vec<Kind> = names
        .iter()
        .map(|name| serde_json::from_value(name.clone()).unwrap())
        .collect();
    assert!(kinds.is_sorted() && kinds.len() == 32);
    for (kind, name) in kinds.iter().zip(names) {
        assert_eq!(kind.code(), name.as_str().unwrap());
        assert_eq!(&json!(kind), name);
    }
}
