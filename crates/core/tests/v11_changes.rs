//! Test file 11: the list of changes as a person reads it, with 5 changes and with 5,000.

mod common;
mod excel;

use std::collections::BTreeSet;

use common::report::{self, Way};
use nomangle_core::*;
use serde_json::{Value, json};

fn change_json((named, change): &(Named, Change)) -> Value {
    let mut entry = report::change(change);
    entry["name"] = json!(named.name);
    entry["called"] = json!(named.called);
    entry
}

fn sum_json(sum: &ColumnSummary) -> Value {
    json!({
        "column": report::column(sum.column), "count": sum.count,
        "look": sum.look.iter().map(|(look, count)| json!([look.code(), count])).collect::<Vec<_>>(),
        "filled": sum.filled, "emptied": sum.emptied, "up": sum.up, "down": sum.down,
        "step": sum.step.as_ref().map(|step| match step {
            Step::Percent(size, count) => json!(["percent", size, count]),
            Step::Amount(size, count) => json!(["amount", size, count]),
        }),
        "same": sum.same, "part": sum.part,
        "examples": sum.examples.iter().map(change_json).collect::<Vec<_>>(),
    })
}

fn listed_json(listed: &Listed) -> Value {
    match listed {
        Listed::Each(cells) => cells.iter().map(change_json).collect(),
        Listed::Columns(sums) => sums.iter().map(sum_json).collect(),
    }
}

fn reply_name(reply: &Reply) -> &'static str {
    match reply {
        Reply::Choice(choice) => choice.code(),
        Reply::Text(_) => "text",
    }
}

/// How many values are asked about, how many answers there are of each kind, and three examples with the open ones first.
fn question_json(question: &Question, names: &Names) -> Value {
    let mut answers = std::collections::BTreeMap::new();
    for reply in question.items.iter().filter_map(|item| item.reply.as_ref()) {
        *answers.entry(reply_name(reply)).or_insert(0) += 1;
    }
    let mut examples: Vec<&Item> = question.items.iter().collect();
    examples.sort_by_key(|item| item.reply.is_some());
    examples.truncate(3);
    let example = |item: &&Item| {
        let named = names.of(item.row, item.old_row, None);
        json!({
            "name": named.name, "called": named.called, "row": item.row.map(|row| row + 1),
            "old row": item.old_row.map(|row| row + 1), "old": item.old, "now": item.now,
            "answer": item.reply.as_ref().map(reply_name),
        })
    };
    json!({
        "kind": question.kind.code(), "column": question.column.map(report::column),
        "count": question.items.iter().map(|item| item.count).sum::<usize>(),
        "open": question.items.iter().filter(|item| item.reply.is_none()).count(),
        "answers": answers.into_iter().collect::<Vec<_>>(),
        "examples": examples.iter().map(example).collect::<Vec<_>>(),
    })
}

fn waiting_json(waiting: &Waiting, names: &Names) -> Value {
    let named = names.of_waiting(waiting);
    match waiting {
        Waiting::Cell(change) => change_json(&(named, change.clone())),
        Waiting::Added(added) => {
            json!({"name": named.name, "called": named.called, "row": added.row + 1, "cells": added.cells, "look": []})
        }
        Waiting::Removed { old_row, cells } => {
            json!({"name": named.name, "called": named.called, "old row": old_row + 1, "cells": cells})
        }
    }
}

fn groups_json(review: &Review, outcome: &Outcome) -> Value {
    let groups = groups(review, outcome, &review.opened());
    let names = Names::new(review, outcome);
    let counts = groups.counts;
    let from_one = |column: Option<usize>| column.map(|column| column + 1);
    json!({
        "counts": {
            "cells": counts.cells, "added": counts.added, "removed": counts.removed, "moved": counts.moved,
            "columns": counts.columns, "unclear": counts.unclear, "waiting": counts.waiting,
        },
        "key": from_one(groups.key), "called": from_one(groups.called),
        "unclear": outcome.questions.iter().map(|question| question_json(question, &names)).collect::<Vec<_>>(),
        "waiting": outcome.waiting.iter().map(|waiting| waiting_json(waiting, &names)).collect::<Vec<_>>(),
        "first": listed_json(&groups.first), "cells": listed_json(&groups.rest),
        "few": matches!(groups.rest, Listed::Each(_)),
    })
}

/// The CSV and the sheet of a case. The long one has them in files of their own.
fn work(case: &Value) -> (Vec<u8>, Vec<Value>) {
    let csv = case["csv"].as_str().unwrap();
    match &case["sheet"] {
        Value::String(name) => (
            common::bytes(csv),
            serde_json::from_slice(&common::bytes(name)).unwrap(),
        ),
        sheet => (csv.into(), sheet.as_array().unwrap().clone()),
    }
}

fn review(csv: Vec<u8>, sheet: &[Value], now: Option<&[Option<usize>]>) -> Review {
    let table = common::table(&csv).unwrap();
    let book = excel::after_work(&table, sheet, now.unwrap_or(&excel::unmoved(&table)));
    let allowed = Allowed {
        deleted: now.is_some(),
        ..Allowed::default()
    };
    Review::new(&book, csv, Some(&table.note()), allowed, &Limits::default()).unwrap()
}

/// Every case with its review and what its answers make of it.
fn cases() -> impl Iterator<Item = (Value, Review, Outcome)> {
    let mut file = common::json("11-changes.json");
    let cases: Vec<Value> = serde_json::from_value(file["cases"].take()).unwrap();
    assert_eq!(cases.len(), 7);
    println!("{} cases", cases.len());
    cases.into_iter().map(|case| {
        let (csv, sheet) = work(&case);
        let review = review(csv, &sheet, None);
        let outcome = Way::of(&case).result(&review).unwrap();
        (case, review, outcome)
    })
}

#[test]
fn the_list_is_the_one_that_a_person_reads() {
    for (case, review, outcome) in cases() {
        let groups = groups_json(&review, &outcome);
        assert_eq!(groups, case["groups"], "{}", case["name"]);
    }
}

/// "Price: 298 up, 1 down" stands above the list and counts the whole column. In the list itself the
/// cells that deserve a second look have a sum of their own.
#[test]
fn the_sum_of_a_column_counts_all_its_changes() {
    let counts = |sum: &ColumnSummary| [sum.count, sum.up, sum.down, sum.filled, sum.emptied];
    let mut divided = 0;
    for (case, review, outcome) in cases() {
        let disk = review.opened();
        let groups = groups(&review, &outcome, &disk);
        let (Listed::Columns(first), Listed::Columns(rest)) = (groups.first, groups.rest) else {
            continue;
        };
        let sums = sums(&listed(&review, &outcome, &disk));
        let columns: BTreeSet<Col> = first.iter().chain(&rest).map(|sum| sum.column).collect();
        assert!(columns.into_iter().eq(sums.iter().map(|sum| sum.column)));
        for sum in &sums {
            let parts = first.iter().chain(&rest);
            let parts: Vec<_> = parts.filter(|part| part.column == sum.column).collect();
            let mut together = [0; 5];
            for part in parts.iter().map(|part| counts(part)) {
                together = std::array::from_fn(|number| together[number] + part[number]);
            }
            assert_eq!(counts(sum), together, "{} {:?}", case["name"], sum.column);
            divided += usize::from(parts.len() > 1);
        }
    }
    assert!(divided > 0, "no column stands in both parts of a list");
}

/// As long as nothing is written, the CSV on the disk is the opened one, and the list says what the review has found. Only
/// where the review speaks of a whole row or a whole column, the list names every value that is gone.
#[test]
fn before_the_first_writing_the_list_is_what_the_review_has_found() {
    let mut compared = 0;
    for file in [
        "8-attacks.jsonl.gz",
        "16-books.jsonl.gz",
        "18-two-doubts.jsonl.gz",
    ] {
        for case in common::lines(file) {
            let csv = common::bytes_of(&case, "csv");
            let review = report::review(&case, &csv);
            let Ok((review, outcome)) = review.and_then(|review| {
                let outcome = Way::of(&case).result(&review)?;
                Ok((review, outcome))
            }) else {
                continue;
            };
            let mut questions = outcome.questions.iter();
            let is_whole_row = questions.any(|question| question.kind == Kind::EmptiedRow);
            if is_whole_row || report::allowed(&case).deleted {
                continue;
            }
            let listed = listed(&review, &outcome, &review.opened()).into_iter();
            let changes: Vec<Change> = listed.map(|(_, change)| change).collect();
            assert_eq!(changes, outcome.changed, "{file}: {}", case["name"]);
            compared += changes.len();
        }
    }
    println!("{compared} changes");
    assert!(compared >= 290);
}

#[test]
fn thirty_changes_have_a_line_each_and_one_more_makes_sums() {
    let rows: String = (1..=40)
        .map(|number| format!("{number},open\r\n"))
        .collect();
    let csv = format!("no,state\r\n{rows}");
    for (count, has_lines) in [(30, true), (31, false)] {
        let row = |row: usize| match row {
            1 => json!(1),
            _ if row <= count + 1 => json!([row, {"2": ["s", "sent"]}]),
            _ => json!(row),
        };
        let sheet: Vec<Value> = (1..=41).map(row).collect();
        let review = review(csv.clone().into(), &sheet, None);
        let outcome = review.result(Answers::Suggested, Order::Old, Rest::Wait);
        let groups = groups(&review, &outcome.unwrap(), &review.opened());
        assert_eq!(groups.counts.cells, count);
        for part in [&groups.first, &groups.rest] {
            assert_eq!(
                matches!(part, Listed::Each(_)),
                has_lines,
                "{count} changes"
            );
        }
    }
}

/// "Type it again in Excel. Cell C2": a column has the letter of its place in the sheet now.
#[test]
fn a_column_is_found_where_it_stands_now() {
    let csv = "id,item,color,price\r\n1,Example Pen,blue,2.50\r\n2,Example Cup,red,4.00\r\n";
    let note = |text| json!({"2": ["s", text]});
    let sheet = [json!([1, note("note")]), json!([2, note("new")]), json!(3)];
    let now = [Some(0), Some(2), None, Some(3)];
    let review = review(csv.into(), &sheet, Some(&now));
    let old: Vec<Option<usize>> = (0..5)
        .map(|column| review.place(Col::Old(column)))
        .collect();
    assert_eq!(old, [Some(0), Some(2), None, Some(3), None]);
    assert_eq!(review.place(Col::New(1)), Some(1));
    let new: Vec<(Col, ColName)> = review.new_columns().collect();
    assert_eq!(new, [(Col::New(1), ColName::New("note".into()))]);

    let outcome = review
        .result(Answers::Given(&[]), Order::Old, Rest::Stay)
        .unwrap();
    assert_eq!(Names::new(&review, &outcome).columns(), [Some(0), Some(1)]);
}
