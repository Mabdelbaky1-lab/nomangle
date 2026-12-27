//! The questions: with one of every shape that the test files of the engine have, and the cases of the specification.

mod checks;
mod made;

use std::collections::HashSet;

use made::{KINDS, Made, item, keep_or};
use nomangle_core::{
    Alphabet, Choice, Col, ColName, Item, Kind, Limits, Open, Reply, Table, encode, short_pair,
};
use nomangle_flow::asking::{self, About, asks};
use nomangle_flow::page::{Page, id};
use nomangle_flow::texts::{Words, isolated, unframed};
use nomangle_flow::world::Lang;

const EN: Words = Words(Lang::En);

/// A CSV with so many rows and columns, and with this text in one cell. `c3` is the title of the third column.
fn csv_with(rows: usize, columns: usize, row: Option<usize>, column: usize, text: &str) -> String {
    let quoted = |text: &str| format!("\"{}\"", text.replace('"', "\"\""));
    let field = |at: usize, place: usize| match at {
        _ if (Some(at), place) == (row, column) => quoted(text),
        0 => format!("c{}", place + 1),
        _ => format!("v{at}.{place}"),
    };
    let line = |at: usize| {
        let fields: Vec<String> = (0..columns).map(|place| field(at, place)).collect();
        fields.join(",") + "\n"
    };
    (0..rows).map(line).collect()
}

/// One real question of the engine, in a CSV that has the old text where it belongs.
struct Real {
    made: Made,
    kind: Kind,
    column: Option<Col>,
    item: Item,
}

fn choice(code: &str) -> Choice {
    let all = [
        Choice::Keep,
        Choice::New,
        Choice::Form,
        Choice::Empty,
        Choice::Out,
        Choice::In,
        Choice::Top,
    ];
    let mut found = all.into_iter().filter(|choice| choice.code() == code);
    found.next().unwrap()
}

/// See `data/make_questions.py`.
fn real_questions() -> Vec<Real> {
    let data: serde_json::Value =
        serde_json::from_str(include_str!("data/questions.json")).unwrap();
    let read = |one: &serde_json::Value| {
        let number = |key: &str| one[key].as_i64();
        let from_0 = |key: &str| number(key).map(|row| usize::try_from(row).unwrap() - 1);
        let text = |value: &serde_json::Value| value.as_str().map(str::to_owned);
        let kind = one["kind"].as_str().unwrap();
        let kind = KINDS.into_iter().find(|known| known.code() == kind);
        let column = number("column").map(|column| match column {
            1.. => Col::Old(usize::try_from(column).unwrap() - 1),
            _ => Col::New(usize::try_from(-column).unwrap() - 1),
        });
        let options = one["options"].as_array().unwrap().iter();
        let options = options.map(|one| (choice(one[0].as_str().unwrap()), text(&one[1]).unwrap()));
        let item = Item {
            row: from_0("row"),
            old_row: from_0("old row"),
            count: usize::try_from(number("count").unwrap()).unwrap(),
            old: text(&one["old"]),
            now: text(&one["now"]).unwrap(),
            options: options.collect(),
            suggested: one["suggested"].as_str().map(choice),
            reply: None,
            text: None,
        };
        let place = match column {
            Some(Col::Old(place)) => place,
            _ => 0,
        };
        let old = item.old.clone().unwrap_or_default();
        let row = item
            .old_row
            .filter(|_| item.old.is_some() && column.is_some());
        let mut made = Made::new("orders.csv", &csv_with(16, 8, row, place, &old));
        made.name = Some(5).filter(|name| *name != place);
        if let Some(Col::New(place)) = column {
            made.added_columns = vec![(place, "note".into())];
        }
        let kind = kind.unwrap();
        if kind == Kind::Letters {
            made.disk = in_an_old_alphabet(&made.disk);
        }
        made.ask(kind, column, vec![item.clone()]);
        Real {
            made,
            kind,
            column,
            item,
        }
    };
    data.as_array().unwrap().iter().map(read).collect()
}

/// The same file as a program from before UTF-8 writes it: only such a file can have no place for a letter.
fn in_an_old_alphabet(table: &Table) -> Table {
    let text = str::from_utf8(&table.data).unwrap();
    let alphabets = [1252, 1256].map(Alphabet::Windows).into_iter();
    let mut written = alphabets.filter_map(|letters| Some((letters, encode(text, letters).ok()?)));
    let (letters, data) = written.next().unwrap();
    let how = Open::First {
        system: None,
        letters: Some(letters),
        separator: Some(','),
    };
    Table::open(data, how, &Limits::default()).unwrap()
}

/// The page of the first question, when none was answered before.
fn page_of(made: &Made, w: Words) -> Page {
    made.look(|facts| {
        asking::page(w, facts, &asks(&made.outcome), 0, 0, false).expect("there is a question")
    })
}

fn said(page: &Page) -> Vec<String> {
    page.lines.iter().map(|line| unframed(&line.text)).collect()
}

#[test]
fn every_question_of_the_engine_can_be_asked_in_both_languages() {
    let real = real_questions();
    let kinds: HashSet<Kind> = real.iter().map(|real| real.kind).collect();
    assert_eq!(kinds.len(), KINDS.len(), "a kind of question is missing");
    for real in &real {
        for lang in Lang::ALL {
            let what = format!("{} {:?}", lang.name(), real.item);
            let page = page_of(&real.made, Words(lang));
            checks::check(&what, &page);
            let is_suggested = real.item.suggested.is_some();
            assert_eq!(page.main, is_suggested.then_some(id::ANSWER), "{what}");
            // every answer of the engine, and "type it again" behind them
            assert_eq!(page.answers.len(), real.item.options.len() + 1, "{what}");
            for answer in &page.answers {
                assert!(!answer.text.is_empty(), "{what}: {answer:?}");
            }
        }
    }
}

/// One question as a person reads it, with a star at the suggested answer.
fn as_read(page: &Page) -> String {
    let lines = page.lines.iter().map(|line| line.text.clone());
    let answers = page.answers.iter().map(|answer| {
        let mark = if page.main == Some(answer.id) {
            '*'
        } else {
            '-'
        };
        let note = [" | ", &answer.note].concat();
        let note = note.strip_suffix(" | ").unwrap_or(&note);
        format!("{mark} {}{note}", answer.text)
    });
    let same = page.tick.iter().map(|tick| format!("[ ] {}", tick.text));
    let all = [page.headline.clone()].into_iter().chain(lines);
    let all: Vec<String> = all.chain(answers).chain(same).collect();
    unframed(&all.join("\n"))
}

/// `data/questions.txt` has every question with all its answers in both languages, to be read by people. Who has changed a word or a rule sees here which
/// questions are other ones now, and keeps them after reading: `KEEP=1 cargo test --test asking`.
#[test]
fn every_question_is_as_it_was_read_and_kept() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/questions.txt");
    let mut now = String::new();
    for (number, mut real) in (1..).zip(real_questions()) {
        // the engine asks about a moved column when three of its cells are other ones, and rows below the list often come together
        if [Kind::Alone, Kind::LooseRow].contains(&real.kind) {
            let further = |behind: usize| Item {
                row: real.item.row.map(|row| row + behind),
                old_row: real.item.old_row.map(|row| row + behind),
                ..real.item.clone()
            };
            let items = &mut real.made.outcome.questions[0].items;
            items.extend([1, 2].map(further));
        }
        let (kind, item) = (real.kind.code(), &real.item);
        now += &format!(
            "==== {number}. {kind}: {:?} -> {:?}\n\n",
            item.old, item.now
        );
        for lang in Lang::ALL {
            now += &as_read(&page_of(&real.made, Words(lang)));
            now += "\n\n";
        }
    }
    if std::env::var_os("KEEP").is_some() {
        std::fs::write(path, &now).unwrap();
    }
    let kept = std::fs::read_to_string(path).unwrap();
    let (now, kept) = (now.split("==== "), kept.split("==== "));
    assert_eq!(now.clone().count(), kept.clone().count());
    for (now, kept) in now.zip(kept) {
        assert_eq!(now, kept);
    }
}

/// What a person reads on an answer is what the engine writes for it.
#[test]
fn every_answer_says_what_it_writes() {
    let mut checked = 0;
    for real in real_questions() {
        let page = page_of(&real.made, EN);
        let (kind, column, item) = (real.kind, real.column, &real.item);
        let is_about_a_cell = asks(&real.made.outcome)[0].about == About::Cell;
        let mut options: Vec<_> = item.options.iter().collect();
        if is_about_a_cell && item.suggested.is_none() {
            options.sort_by_key(|(choice, _)| *choice != Choice::Empty); // "Leave it empty" stands on top
        }
        for (place, (choice, text)) in options.into_iter().enumerate() {
            let pressed = page.answers[place].id;
            let given = real
                .made
                .look(|facts| asking::answers(facts, &asks(&real.made.outcome), 0, pressed, false));
            let given = &given[..];
            assert_eq!(given.len(), 1, "{item:?}");
            assert_eq!((given[0].kind, given[0].column), (kind, column));
            assert_eq!(given[0].row, item.row);
            assert_eq!(given[0].reply, Reply::Choice(*choice), "{item:?}");

            if is_about_a_cell && !text.is_empty() {
                let answer = &page.answers[place].text;
                let [_, short] = short_pair(item.old.as_deref().unwrap_or_default(), text);
                let shows_it = answer.contains(&isolated(&short));
                let says_it = kind == Kind::Hidden && !answer.contains(char::is_numeric);
                assert!(shows_it || says_it, "{answer} does not say {text}");
                checked += 1;
            }
        }
        let again = page.answers.last().unwrap().id;
        let given = real
            .made
            .look(|facts| asking::answers(facts, &asks(&real.made.outcome), 0, again, false));
        assert!(given.is_empty(), "to type it again answers nothing");
    }
    assert!(checked > 100, "only {checked} answers with a value");
}

#[test]
fn a_question_names_its_place_and_both_values() {
    let mut made = Made::new("products.csv", &csv_with(20, 6, Some(11), 4, "14.00"));
    made.name = Some(2);
    let typed = keep_or(12, "14.00", Choice::Form, "2026-05-14");
    made.ask(Kind::Date, PRICE, vec![typed]);
    let page = page_of(&made, EN);
    let title = unframed(&page.title);
    assert_eq!(
        title, "products.csv - NoMangle",
        "one question needs no count"
    );
    let place = "Row 12, v11.2, column c5";
    let values = ["In the file: 14.00", "In Excel now: 2026-05-14"];
    assert_eq!(said(&page)[..3], [place, values[0], values[1]]);
    assert_eq!(page.tick, None);
    let again = &page.answers[2].note;
    assert!(unframed(again).starts_with("Cell E12."), "{again}");

    made.name = None;
    let page = page_of(&made, EN);
    assert_eq!(said(&page)[0], "Row 12, column c5", "a file without names");

    let new = item(21, None, "2026-05-14", &[(Choice::Form, "2026-05-14")]);
    let page = page_of(&one_question(Kind::Date, PRICE, vec![new]), EN);
    assert_eq!(said(&page)[..2], ["New row 21, column c5", values[1]]);
}

/// A file with article numbers and names: people know the name.
#[test]
fn a_row_is_named_as_people_call_it() {
    let place = |without: &str| {
        let csv = csv_with(20, 6, None, 0, "").replace(without, "");
        let mut made = Made::new("products.csv", &csv);
        (made.name, made.called) = (Some(0), Some(1));
        made.ask(Kind::Word, PRICE, vec![keep_or(12, "a", Choice::New, "b")]);
        said(&page_of(&made, EN)).remove(0)
    };
    assert_eq!(place("no such text"), "Row 12, v11.1, column c5");
    let no_name = place("v11.1");
    assert_eq!(no_name, "Row 12, v11.0, column c5", "the number then");
}

/// The fifth column.
const PRICE: Option<Col> = Some(Col::Old(4));

fn one_question(kind: Kind, column: Option<Col>, items: Vec<Item>) -> Made {
    let mut made = Made::new("orders.csv", &csv_with(20, 6, None, 0, ""));
    made.name = Some(2);
    made.ask(kind, column, items);
    made
}

/// The answers to one of the open questions, as rows of Excel with what was said.
fn answered(made: &Made, at: usize, pressed: u16, same: bool) -> Vec<(usize, Reply)> {
    let given = made.look(|facts| asking::answers(facts, &asks(&made.outcome), at, pressed, same));
    let given = given.into_iter();
    given
        .map(|one| (one.row.map_or(0, |row| row + 1), one.reply))
        .collect()
}

/// `14`, `46380` and `47` in a column of prices, each with an invisible sign in front. The middle one can be a day: whoever ticks the box has not seen that.
#[test]
fn the_same_answer_is_only_for_the_same_question() {
    let price = |row, now, form| {
        let options = [
            (Choice::Form, form),
            (Choice::Keep, "1.00"),
            (Choice::New, now),
        ];
        item(row, Some("1.00"), now, &options)
    };
    let day = "\u{200f}46380";
    let options = [
        (Choice::Keep, "1.00"),
        (Choice::New, day),
        (Choice::Form, "46380.00"),
    ];
    let items = vec![
        price(5, "\u{200f}14", "14.00"),
        item(9, Some("1.00"), day, &options),
        price(12, "\u{200f}47", "47.00"),
    ];
    let mut made = one_question(Kind::Hidden, PRICE, items);
    // the same words in another column are another question
    let other = vec![price(5, "\u{200f}14", "14.00")];
    made.ask(Kind::Hidden, Some(Col::Old(5)), other);

    let boxes: Vec<Option<String>> = (0..4)
        .map(|at| {
            let asks = asks(&made.outcome);
            let page = made.look(|facts| asking::page(EN, facts, &asks, at, 2, false));
            let page = page.unwrap();
            assert_eq!(page.title, format!("Question {} of 6", at + 3));
            page.tick.map(|tick| tick.text)
        })
        .collect();
    let one =
        Some("Do the same for the others in this column (1), each with its own value".to_owned());
    assert_eq!(boxes, [one.clone(), None, one, None]);

    let form = Reply::Choice(Choice::Form);
    assert_eq!(answered(&made, 0, id::ANSWER, false), [(5, form.clone())]);
    let both = [(5, form.clone()), (12, form)];
    assert_eq!(answered(&made, 0, id::ANSWER, true), both);
    // to type one of them again does not answer the others either
    assert_eq!(answered(&made, 0, id::ANSWER + 3, true), []);
    assert_eq!(answered(&made, 7, id::ANSWER, true), [], "no such question");
}

#[test]
fn what_differs_in_one_point_is_asked_by_itself() {
    let options = [(Choice::Keep, "a"), (Choice::New, "b")];
    let usual = item(3, Some("a"), "b", &options);
    let same = |other: Item| {
        let made = one_question(Kind::Word, PRICE, vec![usual.clone(), other]);
        page_of(&made, EN).tick.is_some()
    };
    assert!(same(item(
        4,
        Some("c"),
        "d",
        &[(Choice::Keep, "c"), (Choice::New, "d")]
    )));
    let nothing_suggested = Item {
        suggested: None,
        ..item(4, Some("a"), "b", &options)
    };
    assert!(!same(nothing_suggested));
    let mut turned = options;
    turned.reverse();
    assert!(!same(item(4, Some("a"), "b", &turned)), "in another order");
    let more = [options[0], options[1], (Choice::Form, "B")];
    assert!(!same(item(4, Some("a"), "b", &more)), "one answer more");
}

/// The person has written 14.00 over the opened 13.50. A question about this cell means the file as it is now, and not as it was opened.
#[test]
fn to_keep_means_what_stands_in_the_file_now() {
    let mut made = Made::new("products.csv", &csv_with(20, 6, Some(4), 4, "14.00"));
    let typed = keep_or(5, "13.50", Choice::Form, "2026-05-14");
    made.ask(Kind::Date, PRICE, vec![typed]);
    let page = page_of(&made, EN);
    assert_eq!(said(&page)[1], "In the file: 14.00");
    assert_eq!(unframed(&page.answers[0].text), "Keep 14.00");
    let now = Reply::Text("14.00".into());
    assert_eq!(answered(&made, 0, id::ANSWER, false), [(5, now)]);

    // the row was removed and that is written: there is nothing to keep, only something to write
    made.sources[4] = None;
    let page = page_of(&made, EN);
    let answer = &page.answers[0];
    assert_eq!(unframed(&answer.text), "Write 13.50");
    assert!(answer.note.contains("go into the CSV"));
    let kept = Reply::Choice(Choice::Keep);
    assert_eq!(answered(&made, 0, id::ANSWER, false), [(5, kept)]);
}

#[test]
fn an_old_row_that_nobody_has_seen_since_is_no_answer() {
    let choices = [(Choice::Out, ""), (Choice::Empty, ""), (Choice::Keep, "")];
    let emptied = item(7, Some("v6.0,v6.1"), ",", &choices);
    let mut made = one_question(Kind::EmptiedRow, None, vec![emptied]);
    let answers = |made: &Made| {
        let page = page_of(made, EN);
        let answers = page.answers.iter();
        answers
            .map(|answer| unframed(&answer.text))
            .collect::<Vec<_>>()
    };
    let all = [
        "Remove the row",
        "Write an empty row",
        "Keep the old row",
        "Take it back in Excel",
    ];
    assert_eq!(answers(&made), all);
    // another price was written into this row after the CSV was opened
    let price = (6, ColName::Old(4), "9.00".to_owned(), "v6.4".to_owned());
    made.since.changed.push(price);
    assert_eq!(answers(&made), [all[0], all[1], all[3]]);
    assert_eq!(
        answered(&made, 0, id::ANSWER + 2, false),
        [],
        "this is `type it again` now"
    );

    // the same when "keep" is suggested: then nothing is
    let moved = [(Choice::Keep, ""), (Choice::Out, ""), (Choice::Empty, "")];
    let moved = item(7, Some("v6.0"), "", &moved);
    let mut made = one_question(Kind::EmptiedRow, None, vec![moved]);
    let page = page_of(&made, EN);
    assert_eq!(page.main, Some(id::ANSWER));
    assert!(
        said(&page).last().is_some_and(|why| why.contains("moved")),
        "{page:?}"
    );
    made.sources[6] = None;
    assert_eq!(page_of(&made, EN).main, None);
}

/// A row is also another one when something stands in a column that was added in Excel and written.
#[test]
fn a_new_column_makes_a_row_another_one() {
    let mut made = Made::new("orders.csv", &csv_with(20, 7, Some(3), 6, ""));
    made.columns[6] = ColName::New("note".into());
    let another = |made: &Made, row: usize| made.look(|facts| facts.is_another_row_now(row - 1));
    assert!(!another(&made, 4), "nothing stands there");
    assert!(another(&made, 5));
    made.sources[3] = None;
    assert!(another(&made, 4), "it is gone");
}

#[test]
fn a_column_that_moved_alone_is_one_question() {
    let moved = |row| keep_or(row, "a", Choice::New, "b");
    let mut items: Vec<Item> = (2..=19).map(moved).collect();
    // an answer that a cell does not offer would leave its question open for ever
    items.push(item(
        20,
        Some("a"),
        "b",
        &[(Choice::New, "b"), (Choice::Empty, "")],
    ));
    let made = one_question(Kind::Alone, PRICE, items);
    let page = page_of(&made, EN);
    assert_eq!(page.name, "ask-alone");
    assert_eq!(page.title, "Question 1 of 2");
    assert!(said(&page)[0].starts_with("19 values"), "{page:?}");
    let all: Vec<(usize, Reply)> = (2..=19)
        .map(|row| (row, Reply::Choice(Choice::New)))
        .collect();
    assert_eq!(answered(&made, 0, id::ANSWER + 1, false), all);

    let second = made.look(|facts| asking::page(EN, facts, &asks(&made.outcome), 1, 0, false));
    let second = second.unwrap();
    assert_eq!((second.name, &second.tick), ("ask", &None));
    assert_eq!(said(&second)[0], "Row 20, v19.2, column c5");
}

#[test]
fn an_answered_question_is_not_asked_again() {
    let mut made = one_question(
        Kind::Word,
        PRICE,
        vec![
            keep_or(3, "a", Choice::New, "b"),
            keep_or(4, "a", Choice::New, "b"),
        ],
    );
    made.outcome.questions[0].items[0].reply = Some(Reply::Choice(Choice::Keep));
    let asks = asks(&made.outcome);
    assert_eq!(asks.len(), 1);
    assert_eq!(asks[0].first.row, Some(3));
}

#[test]
fn what_nobody_sees_is_seen_on_the_answers() {
    let made = one_question(
        Kind::Word,
        PRICE,
        vec![keep_or(3, "x\u{200f}", Choice::New, " a\tb&<a>")],
    );
    let page = page_of(&made, EN);
    let said = said(&page);
    assert_eq!(said[2], "In Excel now: ·a→b&<a>");
    assert_eq!(unframed(&page.answers[1].text), "Write ·a→b&<a>");
    assert_eq!(
        unframed(&page.answers[0].text),
        "Keep v2.4",
        "from the file"
    );
}

/// The alphabet of the file does not have every letter. The question names the one that is missing, and not the whole word.
#[test]
fn a_letter_that_the_file_cannot_hold_is_named() {
    let mut made = one_question(
        Kind::Letters,
        PRICE,
        vec![item(3, Some("v2.4"), "Zażółć", &[(Choice::Keep, "v2.4")])],
    );
    let how = Open::First {
        system: None,
        letters: Some(Alphabet::Windows(1252)),
        separator: Some(','),
    };
    made.disk = Table::open(made.disk.data.clone(), how, &Limits::default()).unwrap();
    let page = page_of(&made, EN);
    assert_eq!(
        unframed(&page.headline),
        "The encoding of the file has no ż"
    );
    assert!(said(&page)[3].contains("Windows-1252"), "{page:?}");
}

/// A question about a new row below these values, with the form of the column as its first answer.
fn below(values: &[&str], kind: Kind, now: &str, form: &str) -> Page {
    let rows = (1..)
        .zip(values)
        .map(|(number, value)| format!("A{number},{value}\n"));
    let csv = "no,value\n".to_owned() + &rows.collect::<String>();
    let mut made = Made::new("orders.csv", &csv);
    let options = [(Choice::Form, form), (Choice::New, now)];
    let new = item(values.len() + 2, None, now, &options);
    made.ask(kind, Some(Col::Old(1)), vec![new]);
    page_of(&made, EN)
}

/// Excel makes a day of `14-5`. Is it a mistake, or is this a column of days? The file knows it.
#[test]
fn a_day_among_days_is_another_question_than_a_day_among_prices() {
    let (prices, days) = (["1.25", "0.41"], ["2026-01-03", "2026-02-11"]);
    let (times, own_form) = (["08:30", "10:15"], ["24/12/2026", "03/01/2026"]);
    let (day, moment) = ("2026-12-24", "2026-12-24 12:30");
    let raw = "2026-12-24T12:30:00"; // as it stands in a workbook
    for (values, now, form, is_usual) in [
        (prices, day, day, false),
        (prices, raw, moment, false),
        (prices, "12:30", "12:30", false),
        (["12", "8"], "12:30", "12:30", false),
        (["ab:cd", "no:12"], "12:30", "12:30", false),
        (days, "1930-01-05", "1930-01-05", true),
        (days, raw, moment, true),
        (days, "12:30", "12:30", false),
        (times, "08:45", "08:45", true),
        (times, day, day, false),
        (own_form, "2026-01-05", "05/01/2026", true),
    ] {
        let page = below(&values, Kind::Date, now, form);
        let (head, note) = match is_usual {
            true => ("q.date.head.form", "a.form.note"),
            false => ("q.date.head", "a.new.note.date"),
        };
        assert_eq!(page.headline, EN.t(head, &[]), "{form} below {values:?}");
        assert_eq!(
            page.answers[0].note,
            EN.t(note, &[]),
            "{form} below {values:?}"
        );
        // a number that can be a day, and an old result of a formula
        for kind in [Kind::MaybeDate, Kind::Stale] {
            let page = below(&values, kind, "46380", form);
            assert_eq!(
                page.answers[0].note,
                EN.t(note, &[]),
                "{form} below {values:?}"
            );
        }
    }
}

/// "Written like the others in this column" stands only where it is true.
#[test]
fn an_answer_says_where_its_form_comes_from() {
    let note = |values: &[&str], kind, now, form| {
        let page = below(values, kind, now, form);
        page.answers[0].note.clone()
    };
    let is = |key: &str| EN.t(key, &[]);
    let prices = ["1.25", "0.41"];
    let percents = note(&["100%", "25%"], Kind::Percent, "0.5", "50%");
    assert_eq!(percents, is("a.form.note"));
    let percent = note(&prices, Kind::Percent, "0.05", "5%");
    assert_eq!(percent, is("a.new.note"));
    let zeros = note(&["007", "00123"], Kind::Form, "42", "00042");
    assert_eq!(zeros, is("a.form.note.cell"));
    let round = note(&prices, Kind::Decimals, "2.345", "2.35");
    assert_eq!(round, is("a.form.note.round"));
}

/// The sentences that depend on more than the kind.
#[test]
fn the_words_fit_the_case() {
    let left = [(Choice::New, "5.25"), (Choice::Keep, "1.00")];
    let left = item(3, Some("1.00"), "5.25", &left);
    let page = page_of(&one_question(Kind::Date, PRICE, vec![left]), EN);
    assert_eq!(page.headline, "Excel still shows this number as a date");

    // should the number of a row ever be missing: a headline without it, and not an empty one
    let nowhere = Item {
        row: None,
        ..item(3, None, "x", &[(Choice::Out, ""), (Choice::New, "")])
    };
    let page = page_of(&one_question(Kind::LooseRow, None, vec![nowhere]), EN);
    assert_eq!(page.headline, EN.t("q.loose-row.note", &[]));

    let gone = Item {
        row: None,
        ..item(1, Some(""), "gone", &[(Choice::Top, ""), (Choice::New, "")])
    };
    let mut moved = gone.clone();
    moved.now = "moved".into();
    let head = |item| unframed(&page_of(&one_question(Kind::Head, None, vec![item]), EN).headline);
    assert_ne!(head(gone), head(moved));
}

/// "Without them" is only true when nothing else is changed: `13.5` becomes `13.50` in a column with two decimals, and then the answer says that.
#[test]
fn a_clean_text_is_not_promised_when_more_is_changed() {
    let answers = |now: &str, form: &str| {
        let options = [
            (Choice::Form, form),
            (Choice::Keep, "v2.4"),
            (Choice::New, now),
        ];
        let asked = item(3, Some("v2.4"), now, &options);
        let page = page_of(&one_question(Kind::Hidden, PRICE, vec![asked]), EN);
        [0, 2].map(|at: usize| unframed(&page.answers[at].text))
    };
    let with = "Write it with them";
    assert_eq!(
        answers("\u{200f}Olive\u{a0}", "Olive"),
        ["Write it without them", with]
    );
    assert_eq!(answers("\u{200f}13.5", "13.50"), ["Write 13.50", with]);
    // a wide space is still there, now at the beginning
    let [form, _] = answers("\u{200f}\u{a0}Olive", "\u{a0}Olive");
    assert!(form.ends_with("Olive"), "{form}");
}
