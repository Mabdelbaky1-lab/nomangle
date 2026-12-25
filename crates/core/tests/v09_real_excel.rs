//! Test file 9: what the real Excel has saved, and the CSV and the changes that must come out.

mod common;

use nomangle_core::*;
use serde_json::{Value, json};

use common::report::{self, Way};

fn read(name: &str) -> Vec<u8> {
    common::bytes(&format!("real-excel/{name}"))
}

/// A workbook, or the parts of another one with a few texts replaced.
fn book(name: &str) -> Vec<u8> {
    if !name.ends_with(".json") {
        return read(name);
    }
    let patch: Value = serde_json::from_slice(&read(name)).unwrap();
    let packed = std::io::Cursor::new(read(patch["from"].as_str().unwrap()));
    let mut parts = json!({});
    let mut zip = zip::ZipArchive::new(packed).unwrap();
    for number in 0..zip.len() {
        let mut part = zip.by_index(number).unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut part, &mut text).unwrap();
        parts[&*part.name().unwrap()] = json!(text);
    }
    for (name, texts) in patch["parts"].as_object().unwrap() {
        let mut part = parts[name].as_str().unwrap().to_owned();
        for texts in texts.as_array().unwrap() {
            let (old, new) = (texts[0].as_str().unwrap(), texts[1].as_str().unwrap());
            assert_eq!(part.matches(old).count(), 1, "{old}");
            part = part.replace(old, new);
        }
        parts[name] = json!(part);
    }
    common::workbook(&parts)
}

#[test]
fn what_the_real_excel_saved_comes_back_right() {
    let file = common::json("9-real-excel.json");
    let cases = file["cases"].as_array().unwrap();
    let mut whole_files = 0;
    for case in cases {
        let csv = read(case["csv"].as_str().unwrap());
        let book = book(case["book"].as_str().unwrap());
        let way = Way::of(case);
        let name = format!("{}, {:?}", case["book"], way.order);
        let limits = Limits::default();
        let review = Review::new(&book, csv.clone(), None, Allowed::default(), &limits);
        let outcome = review.and_then(|review| way.result(&review));
        let outcome = outcome.unwrap_or_else(|refused| panic!("{name}: {refused:?}"));
        report::same_report(
            &report::report(&outcome, &csv, way.order),
            &case["report"],
            &name,
        );
        // of the file with 20,000 rows only the fingerprint is here, and that one stands in the report
        if let Some(new) = case["new"].as_str().filter(|new| !new.starts_with('5')) {
            let new = read(new);
            assert!(
                outcome.csv.as_ref() == Some(&new),
                "{name}: not the bytes of the file"
            );
            whole_files += 1;
        }
    }
    println!(
        "{} workbooks, {whole_files} of them against a file",
        cases.len()
    );
    assert!(cases.len() >= 28 && whole_files >= 10);
}
