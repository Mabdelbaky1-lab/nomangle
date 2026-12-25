//! What comes back out of a workbook, in the form of the test files. Rows and columns count from 1 there, and -4 is a new
//! column in place D of the sheet.

use std::borrow::Cow;

use nomangle_core::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{bytes_of, hex, workbook};

/// How a case is to be run: which answers, which order, and what happens to the rest.
pub struct Way {
    /// `None`: every question gets its suggested answer.
    pub answers: Option<Vec<Answer>>,
    pub order: Order,
    pub rest: Rest,
}

impl Way {
    pub fn of(case: &Value) -> Way {
        Way {
            answers: case["answers"]
                .as_array()
                .map(|answers| answers.iter().map(answer).collect()),
            order: match case["order"].as_str() {
                Some("new") => Order::New,
                _ => Order::Old,
            },
            rest: match case["rest"].as_str() {
                Some("stay") => Rest::Stay,
                _ => Rest::Wait,
            },
        }
    }

    pub fn result(&self, review: &Review) -> Result<Outcome, Refused> {
        let answers = match &self.answers {
            Some(answers) => Answers::Given(answers),
            None => Answers::Suggested,
        };
        review.result(answers, self.order, self.rest)
    }
}

/// `[kind, column, row or null, answer]`
fn answer(short: &Value) -> Answer {
    let word = |word: &Value| serde_json::from_value(word.clone()).unwrap();
    Answer {
        kind: serde_json::from_value(short[0].clone()).unwrap(),
        column: short[1].as_i64().map(|column| match column {
            1.. => Col::Old(column as usize - 1),
            _ => Col::New((-1 - column) as usize),
        }),
        row: short[2].as_u64().map(|row| row as usize - 1),
        reply: match short[3]["text"].as_str() {
            Some(text) => Reply::Text(text.into()),
            None => Reply::Choice(word(&short[3])),
        },
    }
}

/// What may have happened to the columns. Missing: only new ones.
pub fn allowed(case: &Value) -> Allowed {
    let is_allowed = |what: &str| {
        let list = case["allowed"].as_array();
        list.is_some_and(|list| list.iter().any(|one| one == what))
    };
    Allowed {
        deleted: is_allowed("deleted"),
        moved: is_allowed("moved"),
    }
}

/// The note that was made when the CSV was opened, on a Windows with this old alphabet.
pub fn note(csv: &[u8], system: &Value) -> Result<Note, Refused> {
    let how = Open::First {
        system: serde_json::from_value(system.clone()).unwrap(),
        letters: None,
        separator: None,
    };
    Ok(Table::open(csv.to_vec(), how, &Limits::default())?.note())
}

pub fn column(column: Col) -> i64 {
    match column {
        Col::Old(column) => column as i64 + 1,
        Col::New(place) => -(place as i64) - 1,
    }
}

fn above_zero(number: Option<usize>) -> Value {
    json!(number.map(|number| number + 1))
}

fn look(look: LookAt) -> Value {
    match look {
        LookAt::High(times) | LookAt::Low(times) => json!([look.code(), times]),
        _ => json!([look.code()]),
    }
}

fn looks(list: &[LookAt]) -> Value {
    list.iter().copied().map(look).collect()
}

pub fn change(change: &Change) -> Value {
    json!({
        "row": change.row + 1,
        "old row": change.old_row + 1,
        "column": column(change.column),
        "old": change.old,
        "new": change.new,
        "how": change.how.code(),
        "look": looks(&change.look),
    })
}

fn added(row: &AddedRow) -> Value {
    let mut entry = json!({"row": row.row + 1, "cells": row.cells, "look": looks(&row.look)});
    if row.count > 1 {
        entry["count"] = json!(row.count);
    }
    entry
}

fn removed(row: &RemovedRow) -> Value {
    json!({"old row": row.old_row + 1, "cells": row.cells})
}

fn waiting(waiting: &Waiting) -> Value {
    match waiting {
        Waiting::Cell(cell) => {
            let mut entry = change(cell);
            // the only place where the files count a new column above zero
            if let Col::New(place) = cell.column {
                entry["column"] = json!(place + 1);
            }
            entry
        }
        Waiting::Added { row, cells } => json!({"row": row + 1, "cells": cells, "look": []}),
        Waiting::Removed { old_row, cells } => json!({"old row": old_row + 1, "cells": cells}),
    }
}

fn question(question: &Question) -> Value {
    let item = |item: &Item| {
        let reply = item.reply.as_ref().map(|reply| match reply {
            Reply::Choice(choice) => choice.code(),
            Reply::Text(_) => "text",
        });
        let options = item.options.iter();
        let options = options.map(|(choice, text)| json!([choice.code(), text]));
        let mut entry = json!({
            "row": above_zero(item.row),
            "old row": above_zero(item.old_row),
            "old": item.old,
            "now": item.now,
            "options": options.collect::<Vec<_>>(),
            "suggested": item.suggested.map(Choice::code),
            "answer": reply,
            "text": item.text,
        });
        if item.count > 1 {
            entry["count"] = json!(item.count);
        }
        entry
    };
    json!({
        "kind": question.kind.code(),
        "column": question.column.map(column),
        "items": question.items.iter().map(item).collect::<Vec<_>>(),
    })
}

/// A note or a warning with its numbers.
pub fn notice(notice: &Notice) -> Value {
    match notice {
        Notice::Formulas(count)
        | Notice::HiddenRows(count)
        | Notice::OtherSheets(count)
        | Notice::FirstQuotes(count)
        | Notice::FirstBreaks(count)
        | Notice::FirstLetters(count)
        | Notice::EqualRows(count) => json!([notice.code(), count]),
        Notice::ManyRemoved(count, of) | Notice::MostChanged(count, of) => {
            json!([notice.code(), count, of])
        }
        Notice::CopyDiffers(name) => json!([notice.code(), name]),
    }
}

pub fn questions(outcome: &Outcome) -> Value {
    outcome.questions.iter().map(question).collect()
}

/// `csv`: the file as it was opened.
pub fn report(outcome: &Outcome, csv: &[u8], order: Order) -> Value {
    let new = outcome.csv.as_deref();
    let moved_by = outcome.moved_by;
    json!({
        "result": match new {
            None => "waits",
            Some(new) if new == csv => "same",
            Some(_) => "changed",
        },
        "sha256": new.map(|new| hex(&Sha256::digest(new))),
        "open": outcome.open,
        "changed": outcome.changed.iter().map(change).collect::<Vec<_>>(),
        "added": outcome.added.iter().map(added).collect::<Vec<_>>(),
        "removed": outcome.removed.iter().map(removed).collect::<Vec<_>>(),
        "waiting": outcome.waiting.iter().map(waiting).collect::<Vec<_>>(),
        "moved": outcome.moved,
        "moved by": moved_by.map(|(column, down)| json!({"column": column + 1, "down": down})),
        "order": if order == Order::New { "new" } else { "old" },
        "columns added": outcome.columns_in.iter().map(|place| place + 1).collect::<Vec<_>>(),
        "questions": questions(outcome),
        "warnings": outcome.warnings.iter().map(notice).collect::<Vec<_>>(),
        "notes": outcome.notes.iter().map(notice).collect::<Vec<_>>(),
    })
}

/// Both reports say the same. When not, only the first part that differs is shown: a whole report fills the screen.
pub fn same_report(got: &Value, want: &Value, name: &str) {
    for (part, want) in want.as_object().unwrap() {
        assert_eq!(&got[part], want, "{part}, {name}");
    }
    assert_eq!(got, want, "{name}");
}

/// One line of the files 8, 16 and 18: a CSV, the workbook after the work, and what must come out.
pub fn attack(case: &Value) {
    let csv = bytes_of(case, "csv");
    let way = Way::of(case);
    let got = review(case, &csv).and_then(|review| way.result(&review));
    let name = case["name"].as_str().unwrap();
    match (got, case["refused"].as_str()) {
        (Err(refused), code) => assert_eq!(Some(refused.code()), code, "{name}: {refused:?}"),
        (Ok(_), Some(code)) => panic!("{name}: not refused as {code}"),
        (Ok(outcome), None) => {
            let is_open = case["new"].is_null() && case["new64"].is_null();
            let new = (!is_open).then(|| bytes_of(case, "new"));
            let shown = |csv: &Option<Vec<u8>>| {
                csv.as_deref()
                    .map(String::from_utf8_lossy)
                    .map(Cow::into_owned)
            };
            assert_eq!(shown(&outcome.csv), shown(&new), "the new CSV, {name}");
            assert_eq!(outcome.csv, new, "the bytes of the new CSV, {name}");
            same_report(&report(&outcome, &csv, way.order), &case["report"], name);
        }
    }
}

/// `parts` and `allowed` of a case against its CSV.
pub fn review(case: &Value, csv: &[u8]) -> Result<Review, Refused> {
    let note = note(csv, &case["system"])?;
    let book = workbook(&case["parts"]);
    Review::new(
        &book,
        csv.to_vec(),
        Some(&note),
        allowed(case),
        &Limits::default(),
    )
}
