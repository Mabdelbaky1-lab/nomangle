//! File 4: the small functions.
//! START: the groups `day_text`, `look_of`, `built in`, `plain_text`, `xml_text` and `column_letters` come with their functions (chapters 5 and 6).

mod common;

use nomangle_core::{as_number, number_text, rounded};
use serde_json::{Value, json};

fn group(name: &str) -> Vec<Value> {
    let file = common::json("4-numbers.json");
    let groups = file["groups"].as_object().unwrap();
    let (_, cases) = groups
        .iter()
        .find(|(title, _)| title.starts_with(name))
        .unwrap();
    cases.as_array().unwrap().clone()
}

#[test]
fn file_4_text_to_number() {
    let cases = group("as_number:");
    for case in &cases {
        let text = case[0].as_str().unwrap();
        let number = as_number(text);
        assert_eq!(json!(number), case[1], "{text}");
        if let Some((value, decimals)) = number {
            assert_eq!(
                number_text(value, decimals),
                text,
                "it must come back exactly"
            );
        }
    }
    assert!(cases.len() >= 203);
}

#[test]
fn file_4_number_to_text() {
    for (name, function) in [
        ("number_text:", number_text as fn(f64, usize) -> String),
        ("rounded:", rounded),
    ] {
        let cases = group(name);
        for case in &cases {
            let (value, decimals) = (
                case[0].as_f64().unwrap(),
                case[1].as_u64().unwrap() as usize,
            );
            assert_eq!(
                function(value, decimals),
                case[2].as_str().unwrap(),
                "{name} {value} {decimals}"
            );
        }
        assert!(cases.len() >= 406);
    }
}
