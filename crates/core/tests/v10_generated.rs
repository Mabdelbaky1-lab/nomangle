//! Test file 10: random texts, and random work in random tables. The generator knows the right texts itself, so the
//! expected CSV does not come from the rules.

mod common;
mod excel;

use nomangle_core::*;
use serde_json::{Value, json};

use common::report::{self, Way};

fn fields(case: &Value) {
    let got = match common::table(case["csv"].as_str().unwrap().as_bytes()) {
        Ok(table) => common::fields(&table),
        Err(refused) => json!({"refused": refused.code()}),
    };
    common::same(case, &got, &["t", "csv"]);
}

/// The bytes of the file: its mark, and then the text in its letters.
fn csv_of(case: &Value) -> (Vec<u8>, Alphabet) {
    let letters = match &case["letters"] {
        Value::Null => Alphabet::Utf8,
        letters => serde_json::from_value(letters.clone()).unwrap(),
    };
    let mut data = match case["mark"].as_str() {
        None | Some("") => vec![],
        Some(_) => letters.mark().to_vec(),
    };
    data.extend(encode(case["csv"].as_str().unwrap(), letters).unwrap());
    (data, letters)
}

fn trip(case: &Value) {
    let (csv, letters) = csv_of(case);
    let table = common::table(&csv).unwrap();
    let sheet = case["sheet"].as_array().map_or(&[][..], Vec::as_slice);
    let book = excel::after_work(&table, sheet, &excel::unmoved(&table));
    let limits = Limits::default();
    let review = Review::new(&book, csv, None, Allowed::default(), &limits);
    let review = review.unwrap_or_else(|refused| panic!("{refused:?}: {case}"));
    let text = |outcome: &Outcome| {
        let csv = outcome.csv.as_ref()?;
        Some(decode(&csv[table.letters.mark.len()..], letters).unwrap())
    };
    let way = Way::of(case);
    let result = |way: &Way| {
        way.result(&review)
            .unwrap_or_else(|refused| panic!("{refused:?}: {case}"))
    };
    let outcome = result(&way);
    let clear = (!outcome.questions.is_empty()).then(|| {
        text(&result(&Way {
            answers: Some(vec![]),
            order: way.order,
            rest: Rest::Stay,
        }))
    });
    let forms = table.forms.iter().map(|form| {
        if form.number {
            json!(form.decimals)
        } else {
            json!(form.why)
        }
    });
    let mut got = json!({
        "separator": table.separator,
        "forms": forms.collect::<Vec<_>>(),
        "new": text(&outcome),
        "changed": outcome.changed.iter().map(change).collect::<Vec<_>>(),
        "rows": [
            json!(outcome.added.len()),
            json!(outcome.removed.iter().map(|row| row.old_row + 1).collect::<Vec<_>>()),
            json!(outcome.moved),
        ],
        "asked": outcome.questions.iter().map(asked).collect::<Vec<_>>(),
        "said": outcome.warnings.iter().chain(&outcome.notes).map(report::notice).collect::<Vec<_>>(),
        "clear": clear,
        "titles": table.titles,
    });
    // what is not there is not in the file
    let parts = got.as_object_mut().unwrap();
    parts.retain(|name, part| {
        !(part.is_null() || part == &json!([]) || name == "titles" && part == true)
    });
    common::same(
        case,
        &got,
        &["t", "csv", "letters", "mark", "sheet", "answers", "order"],
    );
}

/// `[row, old row, column, old, new, how, reasons to look]`
fn change(change: &Change) -> Value {
    let long = report::change(change);
    let mut short: Vec<Value> = ["row", "old row", "column", "old", "new", "how"]
        .map(|name| long[name].clone())
        .into();
    for look in long["look"].as_array().unwrap() {
        let words = look.as_array().unwrap().iter();
        let words = words.map(|word| word.as_str().map_or(word.to_string(), str::to_owned));
        short.push(json!(words.collect::<Vec<_>>().join(" ")));
    }
    json!(short)
}

/// `[kind, column, [[row, answers, suggested], ...]]`
fn asked(question: &Question) -> Value {
    let item = |item: &Item| {
        let options = item.options.iter();
        let options = options.map(|(choice, text)| json!([choice.code(), text]));
        json!([
            item.row.map(|row| row + 1),
            options.collect::<Vec<_>>(),
            item.suggested.map(Choice::code)
        ])
    };
    json!([
        question.kind.code(),
        question.column.map(report::column),
        question.items.iter().map(item).collect::<Vec<_>>()
    ])
}

#[test]
fn every_random_trip_comes_back_right() {
    let (mut texts, mut trips) = (0, 0);
    for case in common::lines("10-generated.jsonl.gz") {
        if case["t"] == "fields" {
            fields(&case);
            texts += 1;
        } else {
            trip(&case);
            trips += 1;
        }
    }
    println!("{texts} texts, {trips} trips");
    assert!(texts >= 5_200 && trips >= 6_800);
}
