//! How fast the engine is: `cargo test --release -p nomangle-core -- --ignored speed --nocapture`
//!
//! Every time is the middle of five runs. The goal is printed beside it, and twice the goal is a mistake.

mod common;

use std::time::{Duration, Instant};

use common::Dice;
use nomangle_core::{Key, match_rows};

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

/// Rows made of so few values that most of them are equal, and none has a name. The most difficult lists for chapter 8 of
/// `docs/core.md`.
fn equal_rows(count: usize, values: usize, dice: &mut Dice) -> Vec<Vec<Key>> {
    let mut cell = |letter: char| Key::Text(format!("{letter}{}", dice.below(values)));
    (0..count)
        .map(|_| "abcd".chars().map(&mut cell).collect())
        .collect()
}

#[test]
#[ignore = "only with --release"]
fn speed_of_50_000_equal_rows() {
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
