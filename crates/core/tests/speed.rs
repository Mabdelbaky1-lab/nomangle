//! How fast the engine is: `cargo test --release -p nomangle-core -- --ignored speed --nocapture`
//!
//! Every time is the middle of five runs. The goal is printed beside it, and twice the goal is a mistake.

mod common;

use std::io::Cursor;
use std::time::{Duration, Instant};

use common::Dice;
use nomangle_core::*;

fn measure<T>(what: &str, goal: Duration, mut work: impl FnMut() -> T) {
    let mut times: Vec<Duration> = (0..5)
        .map(|_| {
            let start = Instant::now();
            std::hint::black_box(work());
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    println!("{what}: {:.2?} (goal {goal:?})", times[2]);
    assert!(times[2] < goal * 2, "{what} took {:?}", times[2]);
}

const ENGLISH: Region = Region {
    decimal: '.',
    list: ',',
    order: DayOrder::MonthDay,
    sign: '/',
    letters: Alphabet::Windows(1252),
};

/// One after the other: two at the same time would measure each other.
#[test]
#[ignore = "only with --release"]
fn speed() {
    whole_file(
        1_000,
        Duration::from_millis(200),
        Duration::from_millis(200),
    );
    whole_file(
        100_000,
        Duration::from_millis(1_500),
        Duration::from_millis(2_500),
    );
    whole_file(1_000_000, Duration::from_secs(15), Duration::from_secs(30));
    one_long_row();
    rows_that_are_equal();
}

const FIRST: Open<'_> = Open::First {
    system: None,
    letters: None,
    separator: None,
};

/// From the CSV to the workbook, and from the saved workbook to the list of changes.
fn whole_file(count: usize, until_excel: Duration, until_the_list: Duration) {
    let mut dice = Dice(1);
    let mut rows: Vec<String> = (0..count).map(|row| product(row, &mut dice)).collect();
    let csv = rows.concat().into_bytes();
    measure(
        &format!("{count} rows, until Excel can begin"),
        until_excel,
        || {
            let table = Table::open(csv.clone(), FIRST, &Limits::default()).unwrap();
            let mut book = Cursor::new(Vec::new());
            write_workbook(&table, "products", &Layout::default(), &mut book).unwrap();
            (damage(&table, &ENGLISH), book)
        },
    );

    let table = Table::open(csv, FIRST, &Limits::default()).unwrap();
    let after = |work: &str, rows: &[String]| {
        let book = saved_workbook(&table, &rows.concat());
        let what = format!("{count} rows, {work}, until the list");
        measure(&what, until_the_list, || list_of_changes(&table, &book));
    };
    for _ in 0..count / 100 {
        let row = 1 + dice.below(count - 1);
        rows[row] = rows[row].replace(",EUR,", ",USD,");
    }
    after("one of a hundred changed", &rows);
    for _ in 0..10 {
        rows.remove(1 + dice.below(rows.len() - 1));
        rows.push(product(count + rows.len(), &mut dice));
    }
    after("and 10 rows other ones", &rows);
    rows[1..].sort_by_cached_key(|row| row.split(',').nth(2).map(String::from));
    after("and sorted by name", &rows);
}

fn list_of_changes(table: &Table, book: &[u8]) -> Groups {
    let (csv, note, limits) = (table.data.clone(), table.note(), Limits::default());
    let review = Review::new(book, csv, Some(&note), Allowed::default(), &limits).unwrap();
    let outcome = review
        .result(Answers::Given(&[]), Order::Old, Rest::Stay)
        .unwrap();
    assert!(outcome.csv.is_some());
    groups(&review, &outcome, &review.opened())
}

/// The titles have all columns that Excel has, so every other row could have them too. And all other rows were typed anew.
fn one_long_row() {
    let titles: Vec<String> = (1..=16_384).map(|column| format!("c{column}")).collect();
    let file = |word: &str| {
        let rows = (1..=2_000).map(|row| format!("{word} {row},{word}\n"));
        titles.join(",") + "\n" + &rows.collect::<String>()
    };
    let table = Table::open(file("old").into(), FIRST, &Limits::default()).unwrap();
    let book = saved_workbook(&table, &file("new"));
    let what = "2,000 other rows below 16,384 titles, until the list";
    measure(what, Duration::from_millis(2_500), || {
        list_of_changes(&table, &book)
    });
}

/// One row of a list as shops have it. The first one holds the titles.
fn product(row: usize, dice: &mut Dice) -> String {
    if row == 0 {
        return "code,barcode,name,price,currency,stock,weight,since,phone,note\r\n".into();
    }
    let names = ["Dates", "Clay cup", "Rose water", "Wool", "Coffee", "Salt"];
    let notes = ["", "", "", "fragile", "\"cool, dry\"", "new in 2026"];
    format!(
        "{row:07},{},{} {},{}.{:02},EUR,{},{}.{},2026-{:02}-{:02},07700900{:03},{}\r\n",
        4_006_381_000_000 + dice.below(1_000_000_000),
        names[dice.below(names.len())],
        dice.below(9_000),
        dice.below(900),
        dice.below(100),
        dice.below(500),
        dice.below(30),
        dice.below(10),
        1 + dice.below(12),
        1 + dice.below(28),
        dice.below(1_000),
        notes[dice.below(notes.len())],
    )
}

/// The workbook as if somebody had made these rows out of the table in Excel.
fn saved_workbook(table: &Table, rows: &str) -> Vec<u8> {
    let mut other = open_written(rows.into(), &table.note(), &Limits::default()).unwrap();
    // our hidden names in the workbook belong to the opened CSV
    other.sha256.clone_from(&table.sha256);
    let mut book = Cursor::new(Vec::new());
    write_workbook(&other, "products", &Layout::default(), &mut book).unwrap();
    book.into_inner()
}

/// The most difficult lists for chapter 8 of `docs/core.md`: so few values that most rows are equal, and none has a name.
fn rows_that_are_equal() {
    let goal = Duration::from_secs(1);
    let mut dice = Dice(1);
    let new = || Key::Text("typed".into());
    for values in [1, 2, 10] {
        let old = equal_rows(50_000, values, &mut dice);
        let what = |work: &str| format!("50,000 rows with {values} values in a column, {work}");

        let mut changed = old.clone();
        for _ in 0..50 {
            changed[dice.below(50_000)][dice.below(4)] = new();
        }
        measure(&what("50 cells typed"), goal, || {
            match_rows(&old, &changed, None)
        });

        let mut moved = changed.clone();
        moved.rotate_left(20_000);
        measure(&what("and 20,000 rows moved"), goal, || {
            match_rows(&old, &moved, None)
        });

        let mut sorted = changed.clone();
        sorted.sort_by_key(|row| format!("{:?}", row[1]));
        measure(&what("and sorted"), goal, || {
            match_rows(&old, &sorted, None)
        });

        for (place, row) in sorted.iter_mut().enumerate() {
            row[2] = Key::Number((place as f64 / 7.0).to_bits());
        }
        measure(&what("and one column new"), goal, || {
            match_rows(&old, &sorted, None)
        });
    }
}

fn equal_rows(count: usize, values: usize, dice: &mut Dice) -> Vec<Vec<Key<'static>>> {
    let mut cell = |letter: char| Key::Text(format!("{letter}{}", dice.below(values)).into());
    (0..count)
        .map(|_| "abcd".chars().map(&mut cell).collect())
        .collect()
}
