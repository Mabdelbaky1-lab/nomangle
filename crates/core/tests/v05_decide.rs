//! File 5: what a changed cell becomes, with all its answers.
mod common;

use nomangle_core::*;
use serde_json::{Value, json};

/// The text that is written, or the question with its answers.
fn told(decision: &Decision, old: Option<&str>) -> Value {
    let kind = match decision {
        Decision::Write(text) => return json!(text),
        Decision::Ask { kind, .. } => kind,
    };
    let (options, is_suggested) = options_of(decision, old, old.is_some());
    let suggested = options.first().filter(|_| is_suggested);
    json!({
        "ask": kind,
        "suggested": suggested.map(|(choice, _)| choice),
        "options": options,
    })
}

#[test]
fn file_5_decide() {
    let file = common::json("5-decide.json");
    let mut count = 0;
    let mut wrong = vec![];
    for block in file["cases"].as_array().unwrap() {
        let mut texts: Vec<&str> = block["texts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|text| text.as_str().unwrap())
            .collect();
        if texts.is_empty() {
            texts.push("");
        }
        let line = |text: &&str| format!("x,\"{}\"\r\n", text.replace('"', "\"\""));
        let csv = String::from("n,title\r\n") + &texts.iter().map(line).collect::<String>();
        let table = common::table(csv.as_bytes()).unwrap();
        let facts = Facts::of(&table, 1);
        let (old, title) = (block["old"].as_str(), block["title"] == json!(true));
        let shift = block["shift"].as_f64().unwrap_or(0.0);
        for pair in block["cells"].as_array().unwrap() {
            count += 1;
            let decision = decide(&common::cell(&pair[0]), &facts, old, title, shift);
            let got = told(&decision, old);
            if got != pair[1] {
                wrong.push(format!(
                    "{} {old:?} {}\n  want {}\n  got  {got}",
                    block["name"], pair[0], pair[1]
                ));
            }
        }
    }
    println!("{count} cases");
    assert!(
        wrong.is_empty(),
        "{} wrong\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(count >= 3317);
}

#[test]
fn a_text_of_nothing_but_hidden_signs_empties_the_cell() {
    let table = common::table("n,name\r\n1,Example One\r\n2,Example Two\r\n".as_bytes()).unwrap();
    let decision = decide(
        &common::cell(&json!(["s", "\u{200f}"])),
        &Facts::of(&table, 1),
        Some("Example One"),
        false,
        0.0,
    );
    let options = json!([["form", ""], ["keep", "Example One"], ["new", "\u{200f}"]]);
    assert_eq!(
        told(&decision, Some("Example One")),
        json!({"ask": "hidden", "suggested": "form", "options": options})
    );
}

/// The number of deleted and inserted cells, found by trying everything.
fn slow_steps(old: &[usize], now: &[usize]) -> usize {
    match (old, now) {
        ([], rest) | (rest, []) => rest.len(),
        ([first, old @ ..], [other, now @ ..]) if first == other => slow_steps(old, now),
        ([_, less @ ..], [_, fewer @ ..]) => 1 + slow_steps(less, now).min(slow_steps(old, fewer)),
    }
}

#[test]
fn the_smallest_number_of_steps() {
    let mut dice = common::Dice(5);
    for _ in 0..3000 {
        let mut list = || -> Vec<usize> { (0..dice.below(8)).map(|_| dice.below(3)).collect() };
        let (old, now) = (list(), list());
        let count = slow_steps(&old, &now);
        for most in 0..12 {
            assert_eq!(
                steps(&old, &now, most),
                Some(count).filter(|count| *count <= most),
                "{old:?} {now:?} {most}"
            );
        }
    }
}

#[test]
fn cells_that_moved_to_the_side() {
    let row = |text: &str| -> Vec<Key> {
        let key = |text: &str| {
            if text == "." {
                Key::Empty
            } else {
                Key::Text(text.into())
            }
        };
        text.split(' ').map(key).collect()
    };
    let old = row("1 a b c d");
    for (now, far) in [
        ("1 b c d .", 1),
        ("1 c d . .", 2),
        ("1 . a b c", -1),
        ("1 x a b c", -1),
        ("1 . . a b", -2),
        ("1 a b c d", 0),
        ("1 a x c d", 0),
        ("1 a b d .", 0), // two changes can be typed
        ("1 b c x .", 0),
        ("a b c d .", 1),
    ] {
        assert_eq!(moved_by(&old, &row(now)), far, "{now}");
    }
}

#[test]
fn a_word_that_stands_there_already_is_fine_and_a_number_is_no_word() {
    let days = "n,day\r\n1,24.12.2026\r\n2,25.12.2026\r\n3,26.12.2026\r\n4,27.12.2026\r\n5,28.12.2026\r\n\
                6,29.12.2026\r\n7,30.12.2026\r\n8,31.12.2026\r\n9,1.12.2026\r\n10,unknown\r\n";
    let amounts = "n;price\r\n1;12,50\r\n2;13,75\r\n3;14.80\r\n4;007.5\r\n";
    for (csv, text, is_asked) in [
        (days, "unknown", false),
        (days, "nobody", true),
        (days, "1.1", true),
        (amounts, "007.5", false),
        (amounts, "14.80", true),
    ] {
        let facts = Facts::of(&common::table(csv.as_bytes()).unwrap(), 1);
        let decision = decide(&common::cell(&json!(["s", text])), &facts, None, false, 0.0);
        assert_eq!(decision != Decision::Write(text.into()), is_asked, "{text}");
    }
}
