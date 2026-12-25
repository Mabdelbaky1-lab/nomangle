//! The save after a writing: what is new against the CSV on the disk, and when nothing may be written.
mod common;

use std::collections::BTreeMap;

use nomangle_core::again::{ColName, Standing, since};
use serde_json::{Value, json};

fn rows(list: &Value) -> Vec<Standing> {
    let name = |text: &str| {
        text.strip_prefix("new ").map_or_else(
            || ColName::Old(text.parse::<usize>().unwrap() - 1),
            |title| ColName::New(title.into()),
        )
    };
    list.as_array()
        .unwrap()
        .iter()
        .map(|row| Standing {
            source: row[0].as_u64().map(|row| row as usize - 1),
            cells: row[1]
                .as_object()
                .unwrap()
                .iter()
                .map(|(column, text)| (name(column), text.as_str().unwrap().to_owned()))
                .collect(),
            waits: row.get(2).is_some_and(|waits| waits == true),
        })
        .collect()
}

fn shown(name: &ColName) -> String {
    match name {
        ColName::Old(column) => (column + 1).to_string(),
        ColName::New(title) => format!("new {title}"),
    }
}

fn sorted(mut list: Vec<Value>) -> Vec<String> {
    let mut out: Vec<String> = list.drain(..).map(|value| value.to_string()).collect();
    out.sort();
    out
}

#[test]
fn the_list_and_the_button_follow_the_disk() {
    let (mut cases, mut back) = (0, 0);
    for case in common::lines("17-second-save.jsonl.gz") {
        let disk = rows(&case["disk rows"]);
        for kind in ["clear", "suggested", "answered"] {
            let Some(want) = case.get(kind) else { continue };
            let new = rows(&want["rows"]);
            let got = since(&disk, &new, want["open"] != 0);
            let cells = |row: &Standing| {
                Value::Object(
                    row.cells
                        .iter()
                        .map(|(name, text)| (shown(name), json!(text)))
                        .collect(),
                )
            };
            let what = format!("{} ({kind})", case["name"]);
            let changed = got
                .changed
                .iter()
                .map(|(row, column, old, text)| json!([row + 1, shown(column), old, text]))
                .collect();
            assert_eq!(
                sorted(changed),
                sorted(want["changed"].as_array().unwrap().clone()),
                "changed, {what}"
            );
            assert_eq!(
                sorted(got.added.iter().map(|at| cells(&new[*at])).collect()),
                sorted(want["added"].as_array().unwrap().clone()),
                "added, {what}"
            );
            assert_eq!(
                sorted(got.removed.iter().map(|at| cells(&disk[*at])).collect()),
                sorted(want["removed"].as_array().unwrap().clone()),
                "removed, {what}"
            );
            assert_eq!(
                json!(got.columns_in.iter().map(shown).collect::<Vec<_>>()),
                want["columns in"],
                "columns in, {what}"
            );
            assert_eq!(
                json!(got.columns_out.iter().map(shown).collect::<Vec<_>>()),
                want["columns out"],
                "columns out, {what}"
            );
            assert_eq!(
                json!(got.takes_back),
                want["takes back"],
                "takes back, {what}"
            );
            if want["nothing changed"] == true {
                assert!(got.is_empty() && !got.takes_back, "nothing changed, {what}");
            }
            cases += 1;
            back += usize::from(got.takes_back);
        }
    }
    println!("{cases} saves, {back} of them wait for an answer");
    assert!(cases > 900 && back > 100);
}

#[test]
fn a_row_that_waits_may_not_lose_what_is_written() {
    let row = |source, price: &str, waits| Standing {
        source,
        cells: BTreeMap::from([
            (ColName::Old(0), "0101".into()),
            (ColName::Old(2), price.into()),
        ]),
        waits,
    };
    let disk = [row(Some(1), "7.10", false)];
    assert!(since(&disk, &[row(Some(1), "6.73", true)], true).takes_back);
    assert!(
        !since(&disk, &[row(Some(1), "6.73", false)], false).takes_back,
        "the person took it back in Excel"
    );
    assert!(since(&[row(None, "7.10", false)], &[], true).takes_back);
    assert!(since(&disk, &disk, true).is_empty());
}

#[test]
fn two_new_columns_with_one_title_are_two_columns() {
    let names = ColName::new_ones(["note", "size", "note", "note"]);
    let titles: Vec<_> = names.iter().filter_map(ColName::title).collect();
    assert_eq!(titles, ["note", "size", "note", "note"]);
    let row = |first: &str| {
        vec![Standing {
            source: Some(1),
            cells: names
                .iter()
                .cloned()
                .zip([first, "M", "x", "y"].map(String::from))
                .collect(),
            waits: false,
        }]
    };
    let got = since(&row("a"), &row("A"), false);
    assert_eq!(got.changed, [(1, names[0].clone(), "a".into(), "A".into())]);
}
