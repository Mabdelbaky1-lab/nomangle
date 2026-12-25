//! Test file 15: an answer counts again when the question is still about the same thing, and else it is asked again.

mod common;

use common::report::{self, Way};
use nomangle_core::*;
use serde_json::{Value, json};

/// A list of `[kind, column, row, answer]`.
fn answers(list: &Value) -> Vec<Answer> {
    Way::of(&json!({ "answers": list })).answers.unwrap()
}

/// `[kind, column, what it is about, answer, text]`
fn memory_json(answer: &Remembered) -> Value {
    let column = answer.column.as_ref().map(|column| match column {
        ColName::Old(column) => json!(column + 1),
        ColName::New(title) => json!(title),
    });
    let who = match &answer.who {
        Who::Column(title) | Who::Titles(title) => json!([title]),
        Who::Old(row, now) => json!([row + 1, now]),
        Who::New(cells) => json!(cells),
    };
    let reply = match &answer.reply {
        Reply::Choice(choice) => choice.code(),
        Reply::Text(_) => "text",
    };
    json!([answer.kind.code(), column, who, reply, answer.text])
}

fn review(csv: &Value, parts: &Value) -> Review {
    let case = json!({"csv": csv, "parts": parts});
    report::review(&case, csv.as_str().unwrap().as_bytes()).unwrap()
}

fn result(review: &Review, answers: &[Answer]) -> Outcome {
    review
        .result(Answers::Given(answers), Order::Old, Rest::Wait)
        .unwrap()
}

#[test]
fn an_answer_counts_for_the_same_thing_only() {
    let mut count = 0;
    for case in common::lines("15-answers.jsonl.gz") {
        let name = &case["name"];
        let first = review(&case["csv"], &case["parts"]);
        let memory = remember(&result(&first, &answers(&case["answers"])), &first);
        assert_eq!(
            memory.iter().map(memory_json).collect::<Value>(),
            case["memory"],
            "memory, {name}"
        );

        // it lies in a file until the next save
        let written = serde_json::to_vec(&memory).unwrap();
        let read: Vec<Remembered> = serde_json::from_slice(&written).unwrap();
        assert_eq!(read, memory, "{name}");

        let mut parts = case["parts"].clone();
        for (part, text) in case["parts then"].as_object().unwrap() {
            parts[part] = text.clone();
        }
        let then = review(&case["csv"], &parts);
        let again = answers_again(&then, &read, Order::Old);
        assert_eq!(again, answers(&case["count"]), "what still counts, {name}");
        let outcome = result(&then, &again);
        let is_open = |question: &&Question| question.items.iter().any(|item| item.reply.is_none());
        let asked = outcome
            .questions
            .iter()
            .filter(is_open)
            .map(|question| question.kind.code());
        assert_eq!(
            json!(asked.collect::<Vec<_>>()),
            case["asked"],
            "asked again, {name}"
        );
        let new = outcome.csv.map(|csv| String::from_utf8(csv).unwrap());
        assert_eq!(json!(new), case["new"], "{name}");
        count += 1;
    }
    println!("{count} cases");
    assert_eq!(count, 20);
}
