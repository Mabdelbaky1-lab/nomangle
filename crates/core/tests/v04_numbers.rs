//! File 4: the small functions.
mod common;

use nomangle_core::*;
use serde_json::{Value, json};

/// Every case of one group must give what stands at its end.
fn group(name: &str, count: usize, function: impl Fn(&[Value]) -> Value) {
    let file = common::json("4-numbers.json");
    let groups = file["groups"].as_object().unwrap();
    let found = groups.iter().find(|(title, _)| title.starts_with(name));
    let cases = found.unwrap().1.as_array().unwrap();
    for case in cases {
        let (want, given) = case.as_array().unwrap().split_last().unwrap();
        assert_eq!(&function(given), want, "{name} {given:?}");
    }
    println!("{name} {} cases", cases.len());
    assert!(cases.len() >= count);
}

fn text(given: &Value) -> &str {
    given.as_str().unwrap()
}

fn whole(given: &Value) -> usize {
    given.as_u64().unwrap() as usize
}

fn look((look, places): (Look, Option<usize>)) -> Value {
    json!([common::look_name(look), places])
}

#[test]
fn file_4_text_to_number() {
    group("as_number:", 203, |given| {
        let number = as_number(text(&given[0]));
        if let Some((value, decimals)) = number {
            assert_eq!(
                number_text(value, decimals),
                text(&given[0]),
                "it must come back exactly"
            );
        }
        json!(number)
    });
}

#[test]
fn file_4_number_to_text() {
    let shown = |function: fn(f64, usize) -> String| {
        move |given: &[Value]| json!(function(given[0].as_f64().unwrap(), whole(&given[1])))
    };
    group("number_text:", 406, shown(number_text));
    group("rounded:", 406, shown(rounded));
    group("day_text:", 18, |given| {
        json!(day_text(given[0].as_f64().unwrap()))
    });
}

#[test]
fn file_4_number_forms() {
    group("look_of:", 42, |given| look(look_of(text(&given[0]))));
    group("built in:", 82, |given| look(built_in(whole(&given[0]))));
}

#[test]
fn file_4_texts_in_the_xml() {
    group("plain_text:", 9, |given| json!(plain_text(text(&given[0]))));
    group("xml_text:", 7, |given| json!(xml_text(text(&given[0]))));
}

#[test]
fn file_4_letters_of_columns() {
    group("column_letters:", 8, |given| {
        json!(column_letters(whole(&given[0]) - 1))
    });
}

#[test]
fn any_text_comes_back_from_the_xml() {
    let pieces = [
        "_",
        "x",
        "_x",
        "005F",
        "000D",
        "_x000D_",
        "\r",
        "\u{1}",
        "\u{ffff}",
        "\u{1f600}",
        "D83D",
        "a",
        "&",
    ];
    let mut dice = common::Dice(4);
    for _ in 0..100_000 {
        let text: String = (0..dice.below(8))
            .map(|_| pieces[dice.below(pieces.len())])
            .collect();
        let without_entities = xml_text(&text).replace("&amp;", "&");
        assert_eq!(plain_text(&without_entities), text);
    }
}
