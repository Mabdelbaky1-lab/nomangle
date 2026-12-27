//! File 6: which row of the sheet is which row of the CSV.

mod common;

use nomangle_core::{Key, Pair, key_column, longest_rise, match_rows, sorted_by};
use serde_json::Value;

fn key(value: &Value) -> Key<'_> {
    match value {
        Value::Null => Key::Empty,
        Value::Number(number) => Key::Number(number.as_f64().unwrap().to_bits()),
        Value::String(text) => Key::Text(text.into()),
        Value::Array(day) if day[0] == "d" => Key::Day(day[1].as_str().unwrap().into()),
        Value::Array(error) => Key::Error(error[1].as_str().map(Into::into)),
        other => panic!("not a cell: {other}"),
    }
}

fn rows(value: &Value) -> Vec<Vec<Key<'_>>> {
    let rows = value.as_array().unwrap().iter();
    rows.map(|row| row.as_array().unwrap().iter().map(key).collect())
        .collect()
}

/// `null`, `[3]` or `[3, "guess"]`, counted from 1
fn pair(value: &Value) -> Option<Pair> {
    let number = value.get(0)?.as_u64().unwrap();
    Some(Pair {
        old: number as usize - 1,
        sure: value.get(1).is_none(),
    })
}

#[test]
fn file_6_which_row_is_which() {
    let file = common::json("6-rows.json");
    let cases = file["cases"].as_array().unwrap();
    for case in cases {
        let head = case["titles"].as_bool().unwrap().then_some(0);
        let want: Vec<_> = case["pairs"].as_array().unwrap().iter().map(pair).collect();
        let got = match_rows(&rows(&case["old"]), &rows(&case["new"]), head);
        assert_eq!(got, want, "{}", case["name"]);
    }
    println!("file 6: {} cases", cases.len());
    assert!(cases.len() >= 493);
}

fn table<'a>(rows: &[&[&'a str]]) -> Vec<Vec<Key<'a>>> {
    let cell = |text: &&'a str| match (text.is_empty(), text.parse::<f64>()) {
        (true, _) => Key::Empty,
        (_, Ok(number)) => Key::Number(number.to_bits()),
        _ => Key::Text((*text).into()),
    };
    rows.iter()
        .map(|row| row.iter().map(cell).collect())
        .collect()
}

/// When nearly all of a very long list is gone, there are too many ways in which nothing was moved.
/// Then the rows stay as they were found, and nobody waits.
#[test]
fn too_many_ways_are_not_searched() {
    let kept: [&[&str]; 5] = [
        &["Pen", "x", "2"],
        &["Pen", "y", "3"],
        &["Bag", "x", "4"],
        &["Pen", "y", "5"],
        &["Cup", "x", "7"],
    ];
    let typed_over = table(&[kept[0], kept[3], kept[2], kept[1], kept[4]]);
    let partners = |gone: usize| -> Vec<usize> {
        let mut old = kept.to_vec();
        old.resize(kept.len() + gone, &["Mug", "x", "1"]);
        let pairs = match_rows(&table(&old), &typed_over, None);
        pairs.into_iter().flatten().map(|pair| pair.old).collect()
    };
    assert_eq!(partners(1934), [0, 1, 2, 3, 4]);
    assert_eq!(partners(1935), [0, 3, 2, 1, 4]);
}

/// The search goes only as far to the side as cells were typed, so 31,000 rows are not too many for it.
#[test]
fn two_rows_far_from_each_other_were_typed_over() {
    let list = |second: &'static str, last_but_one: &'static str| -> Vec<Vec<Key<'static>>> {
        let mut rows: Vec<[&str; 3]> = vec![["Mug", "x", "1"]; 31_014];
        rows[0] = ["Pen", "x", "2"];
        rows[1] = ["Pen", "y", second];
        rows[31_012] = ["Pen", "y", last_but_one];
        rows[31_013] = ["Cup", "x", "7"];
        let rows: Vec<&[&str]> = rows.iter().map(|row| &row[..]).collect();
        table(&rows)
    };
    let pairs = match_rows(&list("3", "5"), &list("5", "3"), None);
    let partners = pairs.iter().flatten().map(|pair| pair.old);
    assert!(partners.eq(0..31_014));
}

#[test]
fn a_name_is_different_in_every_row_and_never_missing() {
    let name = |rows: &[&[&str]]| key_column(&table(rows), 0);
    assert_eq!(name(&[&["x", "7"], &["x", "8"]]), Some(1));
    assert_eq!(name(&[&["x", "7"], &[], &["", ""], &["y", "8"]]), Some(0));
    assert_eq!(name(&[&["x", "7"], &["x", ""]]), None);
    assert_eq!(
        name(&[&["x", "7"], &["x"]]),
        None,
        "a short row has nothing there"
    );
    assert_eq!(name(&[&["7.5"], &["8"]]), None, "a price is no name");
    assert_eq!(name(&[&["x"]]), None, "one row needs no name");
}

#[test]
fn of_equally_long_rises_the_lowest_counts() {
    assert_eq!(longest_rise(&[]), Vec::<usize>::new());
    assert_eq!(longest_rise(&[4, 5, 1, 2, 3]), [2, 3, 4]);
    assert_eq!(longest_rise(&[1, 5, 2, 6, 3]), [0, 2, 4]);
    assert_eq!(longest_rise(&[3, 2, 1]), [2]);
    assert_eq!(longest_rise(&[2, 2]), [1], "equal numbers do not rise");
}

#[test]
fn sorted_as_excel_sorts() {
    let sorted = |rows: &[&[&str]], order: &[usize]| sorted_by(&table(rows), order);
    // numbers, then texts without a look at capitals, and what is empty always at the end
    let mixed: &[&[&str]] = &[&["A"], &["b"], &[""], &["10"]];
    assert_eq!(sorted(mixed, &[3, 0, 1, 2]), Some((0, false)));
    assert_eq!(sorted(mixed, &[1, 0, 3, 2]), Some((0, true)));
    assert_eq!(sorted(mixed, &[0, 1, 2, 3]), None);
    let second: &[&[&str]] = &[&["y", "1"], &["x", "3"], &["x", "2"], &["y", "4"]];
    assert_eq!(sorted(second, &[0, 2, 1, 3]), Some((1, false)));
    let ready: &[&[&str]] = &[&["1"], &["2"], &["3"]];
    assert_eq!(sorted(ready, &[0, 2]), None, "it was in this order before");
}
