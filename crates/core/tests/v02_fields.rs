//! File 2: a text becomes rows of raw fields.
mod common;

use nomangle_core::{Refused, read_rows};

#[test]
fn file_2_fields() {
    let file = common::json("2-fields.json");
    let cases = file["cases"].as_array().unwrap();
    for case in cases {
        let csv = case["csv"].as_str().unwrap();
        let got = match common::table(csv.as_bytes()) {
            Err(refused) => common::refusal(&refused),
            Ok(table) => {
                let again = common::raw_rows(&table).concat().concat();
                assert_eq!(table.prefix.clone() + &again, csv, "{}", case["name"]);
                common::fields(&table)
            }
        };
        common::same(case, &got, &["name", "csv"]);
    }
    println!("{} cases", cases.len());
    assert!(cases.len() >= 54);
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
