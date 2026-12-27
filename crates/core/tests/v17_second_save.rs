//! Test file 17, the save after a writing: what is new against the CSV on the disk, and when nothing may be written.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use nomangle_core::*;
use serde_json::{Value, json};

type Cells = BTreeMap<ColName, String>;

/// `"3"`, or `"new colour"`.
fn name(text: &str) -> ColName {
    text.strip_prefix("new ").map_or_else(
        || ColName::Old(text.parse::<usize>().unwrap() - 1),
        |title| ColName::New(title.into()),
    )
}

fn name_json(name: &ColName) -> String {
    match name {
        ColName::Old(column) => (column + 1).to_string(),
        ColName::New(title) => format!("new {title}"),
    }
}

/// The rows of a case: `[old row or null, {column: text}, does it wait, its row on the disk when it was added in Excel]`.
struct Rows {
    lines: Vec<Line>,
    columns: Vec<ColName>,
}

impl Rows {
    fn new(rows: &[(Option<usize>, Cells, bool)]) -> Rows {
        let names = rows.iter().flat_map(|(_, cells, _)| cells.keys().cloned());
        let columns: Vec<ColName> = names.collect::<BTreeSet<_>>().into_iter().collect();
        let line = |(source, cells, waits): &(Option<usize>, Cells, bool)| {
            let texts = columns
                .iter()
                .map(|name| cells.get(name).cloned().unwrap_or_default());
            Line {
                source: *source,
                on_disk: None,
                row: None,
                texts: texts.collect(),
                origins: (0..columns.len()).map(Col::Old).collect(),
                waits: *waits,
            }
        };
        let lines = rows.iter().map(line).collect();
        Rows { lines, columns }
    }

    fn read(list: &Value) -> Rows {
        let row = |row: &Value| {
            let cells = row[1].as_object().unwrap().iter();
            let cells = cells.map(|(column, text)| (name(column), text.as_str().unwrap().into()));
            let source = row[0].as_u64().map(|row| row as usize - 1);
            (source, cells.collect(), row[2] == true)
        };
        let list = list.as_array().unwrap();
        let mut rows = Rows::new(&list.iter().map(row).collect::<Vec<_>>());
        for (line, row) in rows.lines.iter_mut().zip(list) {
            line.on_disk = row[3].as_u64().map(|row| row as usize - 1);
        }
        rows
    }

    /// The columns have other numbers here than in the file, and only their names count.
    fn standing(&self) -> Standing<'_> {
        let columns = self.columns.iter().cloned();
        Standing::New {
            lines: &self.lines,
            columns: columns
                .enumerate()
                .map(|(field, name)| (Col::Old(field), name))
                .collect(),
        }
    }

    fn cells(&self, row: usize) -> Value {
        let cells = self.columns.iter().zip(&self.lines[row].texts);
        let filled = cells.filter(|(_, text)| !text.is_empty());
        filled
            .map(|(name, text)| (name_json(name), json!(text)))
            .collect::<serde_json::Map<_, _>>()
            .into()
    }
}

fn sorted(list: impl IntoIterator<Item = Value>) -> Vec<String> {
    let mut out: Vec<String> = list.into_iter().map(|value| value.to_string()).collect();
    out.sort();
    out
}

fn list(value: &Value) -> Vec<Value> {
    value.as_array().unwrap().clone()
}

fn check_since(since: &Since, disk: &Rows, new: &Rows, want: &Value, what: &str) {
    let changed = since
        .changed
        .iter()
        .map(|(row, column, old, text)| json!([row + 1, name_json(column), old, text]));
    assert_eq!(
        sorted(changed),
        sorted(list(&want["changed"])),
        "changed, {what}"
    );
    let added = since.added.iter().map(|row| new.cells(*row));
    assert_eq!(sorted(added), sorted(list(&want["added"])), "added, {what}");
    let removed = since.removed.iter().map(|row| disk.cells(*row));
    assert_eq!(
        sorted(removed),
        sorted(list(&want["removed"])),
        "removed, {what}"
    );
    let names = |columns: &[ColName]| json!(columns.iter().map(name_json).collect::<Vec<_>>());
    assert_eq!(
        names(&since.columns_in),
        want["columns in"],
        "columns in, {what}"
    );
    assert_eq!(
        names(&since.columns_out),
        want["columns out"],
        "columns out, {what}"
    );
    assert_eq!(
        json!(since.takes_back),
        want["takes back"],
        "takes back, {what}"
    );
    assert_eq!(
        json!(since.moves_rows),
        want["rows moved"],
        "rows moved, {what}"
    );
    assert!(
        since.added.is_sorted() && since.removed.is_sorted(),
        "{what}"
    );
    let lists = ["changed", "added", "removed", "columns in", "columns out"];
    let is_empty = lists.iter().all(|name| list(&want[*name]).is_empty());
    assert_eq!(since.is_empty(), is_empty, "nothing to show, {what}");
    if want["nothing changed"] == true {
        assert!(is_empty && !since.takes_back, "nothing changed, {what}");
    }
}

#[test]
fn the_list_and_the_button_follow_the_disk() {
    let (mut cases, mut results, mut back) = (0, 0, 0);
    for case in common::lines("17-second-save.jsonl.gz") {
        cases += 1;
        let disk = Rows::read(&case["disk rows"]);
        for kind in ["clear", "suggested", "answered"] {
            let Some(want) = case.get(kind) else { continue };
            let new = Rows::read(&want["rows"]);
            let since = since(&disk.standing(), &new.standing(), want["open"] != 0);
            check_since(
                &since,
                &disk,
                &new,
                want,
                &format!("{} ({kind})", case["name"]),
            );
            results += 1;
            back += usize::from(since.takes_back);
        }
    }
    println!("{cases} saves, {results} results, {back} of them wait for an answer");
    assert!(cases >= 584 && results > 1_100 && back > 100);
}

/// The same answers as in the file: none, all suggested ones, and the new columns only.
fn result(review: &Review, kind: &str) -> Outcome {
    let clear = |answers: &[Answer]| {
        let answers = Answers::Given(answers);
        review.result(answers, Order::Old, Rest::Stay).unwrap()
    };
    let new_columns = || {
        let questions = clear(&[]).questions;
        let columns = questions
            .iter()
            .filter(|question| question.kind == Kind::Column);
        let answer = |question: &Question| Answer {
            kind: Kind::Column,
            column: question.column,
            row: None,
            reply: Reply::Choice(Choice::In),
        };
        columns.map(answer).collect::<Vec<Answer>>()
    };
    match kind {
        "clear" => clear(&[]),
        "suggested" => {
            let every = review.result(Answers::Suggested, Order::Old, Rest::Wait);
            every.unwrap()
        }
        _ => clear(&new_columns()),
    }
}

/// The rows of a CSV as bytes, without their line ends and without their order.
fn sorted_rows(csv: &str) -> Vec<&str> {
    let mut rows: Vec<&str> = csv.lines().collect();
    rows.sort_unstable();
    rows
}

#[test]
fn the_engine_makes_these_rows_and_the_list_names_every_new_value() {
    let (mut cases, mut results, mut other_order) = (0, 0, 0);
    for case in common::lines("17-second-save.jsonl.gz") {
        cases += 1;
        let text = |name: &str| case[name].as_str().unwrap();
        let (table, book) = (
            common::table(text("csv").as_bytes()).unwrap(),
            common::workbook(&case["parts"]),
        );
        let (note, limits) = (table.note(), Limits::default());
        let review = Review::new(
            &book,
            text("csv").into(),
            Some(&note),
            Allowed::default(),
            &limits,
        );
        let mut review = review.unwrap();
        let rows = Rows::read(&case["disk rows"]);
        let on_disk = open_written(text("disk").into(), &note, &limits).unwrap();
        let disk = Standing::File {
            table: &on_disk,
            sources: rows.lines.iter().map(|line| line.source).collect(),
            columns: rows.columns.clone(),
        };
        review.keep_order_of(&disk);
        for kind in ["clear", "suggested", "answered"] {
            let Some(want) = case.get(kind) else { continue };
            let what = format!("{} ({kind})", case["name"]);
            let outcome = result(&review, kind);
            assert_eq!(json!(outcome.open), want["open"], "open questions, {what}");
            let new = outcome
                .csv
                .as_deref()
                .map(|csv| std::str::from_utf8(csv).unwrap());
            assert_eq!(json!(new), want["new"], "the CSV, {what}");
            let since = since(&disk, &review.standing(&outcome), outcome.open > 0);
            check_since(&since, &rows, &Rows::read(&want["rows"]), want, &what);

            // the list for the person says the same as the comparison
            let named = listed(&review, &outcome, &disk);
            let named = named
                .iter()
                .map(|(_, change)| (change.old_row, &change.old, &change.new));
            let changed = since
                .changed
                .iter()
                .map(|(row, _, old, new)| (*row, old, new));
            assert_eq!(
                named.collect::<BTreeSet<_>>(),
                changed.collect::<BTreeSet<_>>(),
                "{what}"
            );
            let counts = groups(&review, &outcome, &disk).counts;
            let all = [
                since.changed.len(),
                since.added.len(),
                since.removed.len(),
                since.columns_in.len(),
            ];
            assert_eq!(
                [counts.cells, counts.added, counts.removed, counts.columns],
                all,
                "{what}"
            );

            // nothing in the list, and other bytes: then only the order is new
            let new = new.unwrap();
            if since.is_empty() && new != text("disk") {
                assert_eq!(sorted_rows(new), sorted_rows(text("disk")), "{what}");
                other_order += 1;
            }
            results += 1;
        }
    }
    println!("{cases} saves, {results} results, {other_order} with nothing new but the order");
    assert!(cases >= 584 && results > 1_100);
}

/// Two columns of one row.
fn row(source: Option<usize>, price: &str, waits: bool) -> (Option<usize>, Cells, bool) {
    let cells = [
        (ColName::Old(0), "0101".into()),
        (ColName::Old(2), price.into()),
    ];
    (source, cells.into(), waits)
}

fn compare(
    disk: &[(Option<usize>, Cells, bool)],
    new: &[(Option<usize>, Cells, bool)],
    open: bool,
) -> Since {
    since(
        &Rows::new(disk).standing(),
        &Rows::new(new).standing(),
        open,
    )
}

#[test]
fn a_row_that_waits_may_not_lose_what_is_written() {
    let disk = [row(Some(1), "7.10", false)];
    assert!(compare(&disk, &[row(Some(1), "6.73", true)], true).takes_back);
    let taken_back = compare(&disk, &[row(Some(1), "6.73", false)], false);
    assert!(!taken_back.takes_back, "the person took it back in Excel");
    assert!(compare(&[row(None, "7.10", false)], &[], true).takes_back);
    assert!(compare(&disk, &disk, true).is_empty());
}

#[test]
fn of_equal_rows_the_last_ones_come_and_go() {
    let rows = |count| vec![row(None, "7.10", false); count];
    assert_eq!(compare(&rows(3), &rows(1), false).removed, [1, 2]);
    assert_eq!(compare(&rows(1), &rows(3), false).added, [1, 2]);
}

#[test]
fn rows_that_come_or_go_are_named_from_top_to_bottom() {
    let (typed, old, other) = (
        row(None, "7.10", false),
        row(Some(1), "6.73", false),
        row(Some(5), "9.00", false),
    );
    let (few, all) = ([other.clone()], [typed, old, other]);
    assert_eq!(compare(&few, &all, false).added, [0, 1]);
    assert_eq!(compare(&all, &few, false).removed, [0, 1]);
}

#[test]
fn two_new_columns_with_one_title_are_two_columns() {
    let names = ColName::new_ones(["note", "size", "note", "note"]);
    let titles: Vec<_> = names.iter().filter_map(ColName::title).collect();
    assert_eq!(titles, ["note", "size", "note", "note"]);
    let rows = |first: &str| {
        let texts = [first, "M", "x", "y"].map(String::from);
        Rows::new(&[(Some(1), names.iter().cloned().zip(texts).collect(), false)])
    };
    let since = since(&rows("a").standing(), &rows("A").standing(), false);
    assert_eq!(
        since.changed,
        [(1, names[0].clone(), "a".into(), "A".into())]
    );
}
