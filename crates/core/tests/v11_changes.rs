//! Test file 11: the list of changes as a person reads it, with 5 changes and with 5,000.

mod common;
mod excel;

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

#[test]
fn the_list_is_the_one_that_a_person_reads() {
    let file = common::json("11-changes.json");
    let cases = file["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    for case in cases {
        let (csv, sheet) = work(case);
        let table = common::table(&csv).unwrap();
        let book = excel::after_work(&table, &sheet, &excel::unmoved(&table));
        let note = table.note();
        let review = Review::new(
            &book,
            csv,
            Some(&note),
            Allowed::default(),
            &Limits::default(),
        )
        .unwrap();
        let outcome = Way::of(case).result(&review).unwrap();
        assert_eq!(
            groups_json(&review, &outcome),
            case["groups"],
            "{}",
            case["name"]
        );
    }
    println!("{} cases", cases.len());
}
