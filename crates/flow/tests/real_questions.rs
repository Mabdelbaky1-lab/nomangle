//! Every question that the real engine asks about the workbooks in `vectors/`: the window for it, and that each answer writes what it says.

mod real;

use std::collections::{BTreeMap, BTreeSet};

use nomangle_core::*;
use nomangle_flow::asking::{self, Ask};
use nomangle_flow::page::{Page, id};
use nomangle_flow::texts::{Words, unframed};
use nomangle_flow::world::Lang;
use serde_json::{Value, json};

use real::{Read, Save, Seen, common};

/// The windows of one question, and what each of its answers says to the engine.
struct Asked {
    kind: Kind,
    column: Option<Col>,
    pages: [Page; 2],
    /// The cells and rows that it is about: their row in the sheet.
    rows: Vec<Option<usize>>,
    /// For each answer: what goes to the engine, and what it writes into the first cell.
    answers: Vec<(Vec<Answer>, Option<String>)>,
}

fn asked(seen: Seen<'_>) -> Vec<Asked> {
    let asks = seen.asks.iter().enumerate();
    let asked = |(at, ask): (usize, &Ask<'_>)| {
        let page = |lang| asking::page(Words(lang), seen.facts, seen.asks, at, 0, false).unwrap();
        let pages = [page(Lang::En), page(Lang::Ar)];
        let answer = |number: u16| {
            let given = asking::answers(seen.facts, seen.asks, at, id::ANSWER + number, false);
            let writes = given.first().and_then(|given| match &given.reply {
                Reply::Text(text) => Some(text.clone()),
                Reply::Choice(choice) => {
                    let mut options = ask.first.options.iter();
                    let option = options.find(|(offered, _)| offered == choice);
                    option.map(|(_, text)| text.clone())
                }
            });
            (given, writes)
        };
        Asked {
            kind: ask.question.kind,
            column: ask.question.column,
            rows: ask.items().map(|item| item.row).collect(),
            answers: (0..pages[0].answers.len() as u16).map(answer).collect(),
            pages,
        }
    };
    asks.map(asked).collect()
}

#[test]
fn every_answer_writes_what_it_says() {
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    let mut answers = 0;
    for (name, save) in real::saves() {
        save.read(|read| {
            let open = read.result(Answers::Given(&[]), Rest::Stay);
            for asked in read.look(&open, asked) {
                *kinds.entry(asked.kind.code()).or_default() += 1;
                check_the_window(&asked, &name);
                answers += asked.answers.len();
                for (number, answer) in asked.answers.iter().enumerate() {
                    check_the_answer(read, &asked, number, answer, &name);
                }
            }
        });
    }
    println!("{answers} answers, {kinds:?}");
    assert!(answers > 1000, "{answers}");
}

fn check_the_window(asked: &Asked, name: &str) {
    let what = format!("{name}: {:?}", asked.kind);
    for page in &asked.pages {
        let is_whole = !page.headline.is_empty() && !page.headline.contains(['{', '}']);
        assert!(is_whole, "{what}: {}", page.headline);
        let words: Vec<&str> = page.answers.iter().map(|answer| &*answer.text).collect();
        assert!(
            words.len() >= 2 && !words.contains(&""),
            "{what}: {words:?}"
        );
        let different: BTreeSet<&&str> = words.iter().collect();
        assert_eq!(different.len(), words.len(), "{what}: {words:?}");
    }
}

/// For a cell the words of the answer hold the very text that goes into the CSV.
fn check_the_words(asked: &Asked, number: usize, writes: &str, what: &str) {
    let is_about_a_cell = asked.rows.len() == 1 && asked.column.is_some();
    if !is_about_a_cell || matches!(asked.kind, Kind::Hidden | Kind::Alone | Kind::Column) {
        return;
    }
    for page in &asked.pages {
        let words = unframed(&page.answers[number].text);
        let text = visible(writes);
        let is_said = match text.chars().count() {
            0 => [
                "Write nothing here",
                "Keep it empty",
                "تركها فارغة",
                "إبقاؤها فارغة",
            ]
            .contains(&&*words),
            1..=57 => words.contains(&text),
            _ => words.contains("..."),
        };
        assert!(is_said, "{what}: {words:?} for {writes:?}");
    }
}

fn check_the_answer(
    read: &Read<'_>,
    asked: &Asked,
    number: usize,
    (given, writes): &(Vec<Answer>, Option<String>),
    name: &str,
) {
    let is_last = number + 1 == asked.answers.len();
    let text = unframed(&asked.pages[0].answers[number].text);
    let what = format!("{name}: {:?}, {text}", asked.kind);
    assert_eq!(given.is_empty(), is_last, "{what}");
    if is_last {
        return;
    }
    let outcome = read.result(Answers::Given(given), Rest::Stay);
    let mut questions = outcome.questions.iter();
    let same =
        questions.find(|question| question.kind == asked.kind && question.column == asked.column);
    let items = same.iter().flat_map(|question| &question.items);
    let items: Vec<&Item> = items
        .filter(|item| asked.rows.contains(&item.row))
        .collect();
    assert!(!items.is_empty(), "{what}");
    for item in &items {
        assert!(item.reply.is_some(), "{what}: still open");
    }
    let first = items.iter().find(|item| item.row == asked.rows[0]).unwrap();
    assert_eq!(&first.text, writes, "{what}");
    if let Some(writes) = writes {
        check_the_words(asked, number, writes, &what);
    }
}

/// A CSV with these values in its second column, and in Excel this cell was typed over the last one.
fn typed_over(values: &str, cell: Value) -> Save {
    let values: Vec<&str> = values.split(' ').collect();
    let rows = (1..).zip(&values);
    let rows = rows.map(|(number, value)| format!("A{number},\"{value}\"\n"));
    let csv = "no,value\n".to_owned() + &rows.collect::<String>();
    let last = values.len() + 1;
    let mut sheet: Vec<Value> = (1..last).map(|row| json!(row)).collect();
    sheet.push(json!([last, {"2": cell}]));
    Save::worked(&csv, &sheet, &[0, 1])
}

/// What the window of the only question says about it.
fn said_about(save: &Save, kind: Kind) -> Vec<String> {
    save.look(Answers::Given(&[]), Rest::Stay, |seen| {
        let kinds: Vec<Kind> = seen.asks.iter().map(|ask| ask.question.kind).collect();
        assert_eq!(kinds, [kind]);
        let page = asking::page(Words(Lang::En), seen.facts, seen.asks, 0, 0, false);
        let lines = page.unwrap().lines;
        lines.iter().map(|line| unframed(&line.text)).collect()
    })
}

/// When it is the name that is not clear, it stands below, and the number says which row it is.
#[test]
fn a_name_is_not_said_twice() {
    let csv = "No,Name,Price\n417,Olive oil,3.00\n418,Oat milk,4.00\n419,Rye bread,5.00\n";
    let lookup = json!([2, {"2": ["e", "#N/A"]}]);
    let save = Save::worked(csv, &[json!(1), lookup, json!(3), json!(4)], &[0, 1, 2]);
    let said = said_about(&save, Kind::Error);
    assert_eq!(said[0], "Row 2, 417, column Name");
}

/// She has made room with an empty column in front. The window says where the cell stands now, and not where it stands in the file.
#[test]
fn the_cell_to_type_into_is_the_one_in_the_sheet() {
    let csv = "no,price\nA1,3.00\nA2,4.00\n";
    let sheet = [json!(1), json!(2), json!([3, {"3": ["s", "?"]}])];
    let save = Save::worked(csv, &sheet, &[1, 2]);
    save.look(Answers::Given(&[]), Rest::Stay, |seen| {
        let page = asking::page(Words(Lang::En), seen.facts, seen.asks, 0, 0, false);
        let again = page.unwrap().answers.pop().unwrap();
        assert!(unframed(&again.note).starts_with("Cell C3. "), "{again:?}");
    });
}

/// Texts and numbers that were typed over the last of these values, and the reason that the window gives for its question.
#[test]
fn a_reason_is_true_for_the_column_that_it_names() {
    let text = |typed: &str| json!(["s", typed]);
    let number = |typed: &str| json!(["n", typed]);
    let numbers_or_dates = "All other values there are numbers or dates.";
    let different = "The other values there look different.";
    let zeros = "Other values in this column have 3 digits.";
    let comma = "Other numbers in this column have a comma.";
    let far = "It is more than ten times as large as the largest value in this column so far.";
    for (values, cell, kind, why) in [
        ("4.19 0.34 53.94", text("n/a"), Kind::Word, numbers_or_dates),
        (
            "24/12/2026 31/12/2026",
            text("soon"),
            Kind::Word,
            numbers_or_dates,
        ),
        (
            "(12.50) 80.00 75.25",
            number("-80"),
            Kind::Word,
            numbers_or_dates,
        ),
        ("4.19 0.34 - 53.94 0.35", text("?"), Kind::Word, different),
        ("more more less", number("5"), Kind::Word, different),
        ("0x1F 0x2A 0x3B", number("0"), Kind::Word, different),
        ("007 012 1234", number("9"), Kind::Zeros, zeros),
        (
            "1,234.50 900.00 2,500.00",
            number("1500000"),
            Kind::Comma,
            comma,
        ),
        ("5.00 12.50 7.10", number("-1250"), Kind::Far, far),
    ] {
        let lines = said_about(&typed_over(values, cell), kind);
        assert_eq!(lines.last().map(String::as_str), Some(why), "{values}");
    }
}

/// The engine does not say how many decimals it has expected, so the window counts them in the file. In a column of words the engine asks because the cell
/// shows fewer, and then nothing is said that is no reason.
#[test]
fn the_most_decimals_are_those_of_the_file() {
    let codes = "007 1E5 1.125 A-7";
    for (values, typed, most) in [
        ("12.50 0.99 7.00 1.25", "13.505", Some(2)),
        ("2 10 1 3", "2.5", Some(0)),
        // no zeros are added here, so the shorter answer is only "14"
        ("1.5 2.25 3.125 4", "14.00049", Some(3)),
        (codes, "13.4567", Some(3)),
        (codes, "13.456", None),
        ("good 12.5 bad x", "13.456", Some(1)),
    ] {
        let save = typed_over(values, json!(["n", typed, "", 2]));
        let mut said = said_about(&save, Kind::Decimals);
        said.retain(|line| line.contains("decimals"));
        let most =
            most.map(|most: usize| format!("The most decimals in this column so far: {most}."));
        assert_eq!(said, Vec::from_iter(most), "{typed} below {values}");
    }
}
