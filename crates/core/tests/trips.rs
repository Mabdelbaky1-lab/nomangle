//! Random files, random work in Excel, and what must come out. The one who types here also knows what every cell must say
//! afterwards, so the right texts do not come from the rules, and the new CSV is read by another program (`csv`).
//!
//! A question is always right, a text that nobody meant never is: a typed value is written as it is, or somebody is asked;
//! where nobody can know what was meant, somebody must be asked; and what nobody touched keeps every byte.
//!
//! Other files: `TRIPS_SEED=7 cargo test -p nomangle-core --test trips`.

#[path = "trips/checks.rs"]
mod checks;
mod common;
mod excel;
#[path = "trips/file.rs"]
mod file;
#[path = "trips/work.rs"]
mod work;

use std::collections::BTreeMap;

use checks::{Checked, Trip};
use common::Dice;
use file::{File, chance, one_of};
use nomangle_core::*;
use work::Work;

const TRIPS: u64 = 20_000;

/// How often something happened.
type Seen = BTreeMap<&'static str, usize>;

/// `None`: a file without any text, which nobody can work with.
fn random_trip(dice: &mut Dice) -> Result<Option<Trip>, String> {
    let file = File::random(dice);
    let how = Open::First {
        system: Some(Alphabet::Windows(1256)),
        letters: None,
        separator: Some(file.separator),
    };
    let table = match Table::open(file.data.clone(), how, &Limits::default()) {
        Ok(table) => table,
        Err(_) if file.texts.iter().flatten().all(String::is_empty) => return Ok(None),
        Err(refused) => return Err(format!("not opened, {refused:?}: {:?}", file.rows)),
    };
    let work = Work::random(dice, &file, &table);
    let order = one_of(dice, &[Order::Old, Order::Old, Order::New]);
    Ok(Some(Trip {
        file,
        table,
        work,
        order,
    }))
}

fn review(trip: &Trip) -> Result<Review, Refused> {
    let now = trip.work.places(trip.table.width);
    let book = excel::after_work(&trip.table, &trip.work.sheet(), &now);
    let may_change = Allowed {
        deleted: true,
        moved: true,
    };
    let (csv, note) = (trip.file.data.clone(), trip.table.note());
    Review::new(&book, csv, Some(&note), may_change, &Limits::default())
}

/// An answer to so many of the open questions. A person can also type a text of her own.
fn answers_to(outcome: &Outcome, dice: &mut Dice, percent: usize) -> Vec<Answer> {
    let mut answers = Vec::new();
    for question in &outcome.questions {
        for item in question.items.iter().filter(|item| item.reply.is_none()) {
            if !chance(dice, percent) {
                continue;
            }
            let is_cell = question.kind != Kind::Column && question.column.is_some();
            let reply = if is_cell && chance(dice, 10) {
                Reply::Text("her own text".into())
            } else {
                Reply::Choice(item.options[dice.below(item.options.len())].0)
            };
            answers.push(Answer {
                kind: question.kind,
                column: question.column,
                row: item.row,
                reply,
            });
        }
    }
    answers
}

/// Work, save, answer some questions, answer all of them. Each time the file must be right.
fn go(trip: &Trip, dice: &mut Dice, seen: &mut Seen) -> Checked {
    let mut count = |what: &'static str, times: usize| *seen.entry(what).or_default() += times;
    count("trips", 1);
    let review = match review(trip) {
        Ok(review) => review,
        Err(Refused::SheetEmpty) if trip.is_empty() => {
            count("trips with an empty sheet", 1);
            return Ok(());
        }
        Err(refused) => return Err(format!("{refused:?}")),
    };
    let result = |answers: Answers, rest: Rest| {
        let outcome = review.result(answers, trip.order, rest);
        let outcome = outcome.map_err(|refused| format!("{refused:?}"))?;
        trip.check(&outcome)?;
        Ok::<Outcome, String>(outcome)
    };
    result(Answers::Suggested, Rest::Wait)?;
    let mut outcome = result(Answers::Given(&[]), Rest::Wait)?;
    for question in &outcome.questions {
        count(question.kind.code(), question.items.len());
    }
    let mut answers = answers_to(&outcome, dice, 50);
    result(Answers::Given(&[]), Rest::Stay)?;
    result(Answers::Given(&answers), Rest::Stay)?;
    while outcome.csv.is_none() {
        answers.extend(answers_to(&outcome, dice, 100));
        outcome = result(Answers::Given(&answers), Rest::Wait)?;
    }
    let old_columns = trip.work.columns.iter().flatten().copied();
    let is_other = !old_columns.eq(0..trip.table.width);
    count("cells changed", outcome.changed.len());
    count("rows added", outcome.added.len());
    count("rows removed", outcome.removed.len());
    count("trips with moved rows", usize::from(outcome.moved > 0));
    if trip.work.is_moved {
        count("rows found again after a move", trip.known_rows().len());
    }
    count("new columns", outcome.columns_in.len());
    count("trips with moved or deleted columns", usize::from(is_other));
    let is_same = outcome.csv.as_ref() == Some(&trip.file.data);
    count("files as they were", usize::from(is_same));
    Ok(())
}

/// Every `step`th trip from `first` on, and what went wrong.
fn some_trips(seed: u64, first: u64, step: u64) -> (Seen, Vec<String>) {
    let (mut seen, mut wrong) = (Seen::new(), Vec::new());
    for number in (first..TRIPS).step_by(step as usize) {
        let mut dice = Dice((seed << 32) + number);
        let done = random_trip(&mut dice).and_then(|trip| match trip {
            Some(trip) => go(&trip, &mut dice, &mut seen).map_err(|what| format!("{what}\n{trip}")),
            None => Ok(()),
        });
        wrong.extend(done.err().map(|what| format!("trip {number}: {what}")));
    }
    (seen, wrong)
}

#[test]
fn only_what_a_person_has_done_comes_into_the_file() {
    let seed: u64 = std::env::var("TRIPS_SEED").map_or(1, |seed| seed.parse().unwrap());
    let threads = std::thread::available_parallelism().map_or(4, usize::from) as u64;
    let (mut seen, mut wrong) = (Seen::new(), Vec::new());
    std::thread::scope(|scope| {
        let part = |first| scope.spawn(move || some_trips(seed, first, threads));
        for part in (0..threads).map(part).collect::<Vec<_>>() {
            let (others, more) = part.join().unwrap();
            wrong.extend(more);
            for (what, times) in others {
                *seen.entry(what).or_default() += times;
            }
        }
    });
    println!("{seen:#?}");
    let some = wrong.iter().take(3).cloned().collect::<Vec<_>>();
    assert!(
        wrong.is_empty(),
        "{} went wrong\n{}",
        wrong.len(),
        some.join("\n")
    );
    assert!(seen["trips"] > 19_000 && seen["cells changed"] > 20_000);
    assert!(seen["rows found again after a move"] > 5_000);
}
