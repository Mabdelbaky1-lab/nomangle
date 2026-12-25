//! Every question that the real engine asks about the workbooks in `vectors/`: the window for it, and that each answer writes what it says.

mod real;

use std::collections::{BTreeMap, BTreeSet};

use nomangle_core::*;
use nomangle_flow::asking::{self, Ask};
use nomangle_flow::page::{Page, id};
use nomangle_flow::texts::{Words, unframed};
use nomangle_flow::world::Lang;

use real::{Read, Seen};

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
