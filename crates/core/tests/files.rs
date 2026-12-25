//! Every test file can be read here, with nothing but the crates that we have.
mod common;

#[test]
fn every_file_can_be_read() {
    let mut cases = std::collections::BTreeMap::new();
    for name in [
        "0-messages",
        "1-letters",
        "2-fields",
        "3-cells",
        "4-numbers",
        "5-decide",
        "6-rows",
        "7-reader",
        "9-real-excel",
        "11-changes",
        "12-damage",
        "13-commit",
        "14-layout",
    ] {
        let file = common::json(&format!("{name}.json"));
        assert!(file["proves"].is_string() && file["rules"] == 1, "{name}");
        cases.insert(name, file.as_object().unwrap().len());
    }
    for (name, count) in [
        ("8-attacks", 200),
        ("10-generated", 12_000),
        ("15-answers", 20),
        ("16-books", 150),
        ("17-second-save", 500),
        ("18-two-doubts", 98),
    ] {
        let have = common::lines(&format!("{name}.jsonl.gz")).count();
        assert!(have >= count, "{name}: {have}");
        cases.insert(name, have);
    }
    println!("{cases:?}");
}

#[test]
fn base64_and_zip() {
    assert_eq!(
        common::base64("TWFuIGlzIGRpc3Rpbmd1aXNoZWQ="),
        b"Man is distinguished"
    );
    let mut packed = 0;
    for case in common::lines("17-second-save.jsonl.gz").take(20) {
        let data = common::workbook(&case["parts"]);
        packed += zip::ZipArchive::new(std::io::Cursor::new(data))
            .unwrap()
            .len();
    }
    assert!(packed > 100);
}
