//! The save after a writing (`vectors/17-second-save.jsonl.gz`): what the list says against the CSV on the disk, and when the button is grey.

mod checks;
mod fake;
mod office;
mod real;
mod window;
mod work;

use std::sync::{Arc, LazyLock};
use std::thread;

use nomangle_core::*;
use nomangle_flow::folder::{Finished, Rows};
use nomangle_flow::listing::Listing;
use nomangle_flow::order::has_the_same_rows;
use nomangle_flow::page::{self, id};
use nomangle_flow::session::{Act, Event};
use nomangle_flow::texts::Words;
use nomangle_flow::world::Lang;
use serde_json::{Value, json};

use fake::Pc;
use office::Office;
use real::{Save, Seen, common};
use window::Window;
use work::{CSV, PRICE};

/// What came out of one save, and what the window says about it.
struct Said {
    csv: Option<Vec<u8>>,
    rows: Option<Rows>,
    /// Cells, rows and columns: how many of each the list counts.
    numbers: [usize; 5],
    can_be_written: bool,
    questions: usize,
    /// The whole list, as it is copied.
    list: String,
    has_moved: bool,
    has_the_same_rows: bool,
}

/// The three ways of the file: no answer, every suggested one, and only that the new columns go in.
fn say_in(way: &str, save: &Save) -> Said {
    let nothing = Answers::Given(&[]);
    match way {
        "clear" => save.look(nothing, Rest::Stay, say),
        "suggested" => save.look(Answers::Suggested, Rest::Wait, say),
        _ => {
            let answers = save.look(nothing, Rest::Stay, |seen| new_columns_go_in(seen.outcome));
            save.look(Answers::Given(&answers), Rest::Stay, say)
        }
    }
}

fn new_columns_go_in(outcome: &Outcome) -> Vec<Answer> {
    let questions = outcome.questions.iter();
    let columns = questions.filter(|question| question.kind == Kind::Column);
    let answer = |question: &Question| Answer {
        kind: Kind::Column,
        column: question.column,
        row: None,
        reply: Reply::Choice(Choice::In),
    };
    columns.map(answer).collect()
}

fn say(seen: Seen<'_>) -> Said {
    let list = Listing::new(Words(Lang::En), seen.facts, seen.asks, false);
    let numbers = list.news.numbers;
    let page = list.page(false, "");
    let mut buttons = page.buttons.iter();
    let new = seen.outcome.csv.as_deref();
    Said {
        csv: seen.outcome.csv.clone(),
        rows: seen.rows,
        numbers: [
            numbers.cells,
            numbers.added,
            numbers.removed,
            numbers.columns_in,
            numbers.columns_out,
        ],
        can_be_written: buttons.any(|button| button.id == id::MAIN && button.enabled),
        questions: seen.asks.len(),
        list: list.copied(),
        has_moved: seen.facts.moved().is_some(),
        has_the_same_rows: new.is_some_and(|new| has_the_same_rows(seen.table, new)),
    }
}

/// One save of the file, and what came out of it.
struct Played {
    what: String,
    way: &'static str,
    save: Arc<Save>,
    /// What must come out.
    want: Value,
    said: Said,
}

impl Played {
    /// Something that is written already would go back, only because a question is open.
    fn takes_back(&self) -> bool {
        self.want["takes back"] == true
    }

    /// What is new against the disk: how many cells, rows and columns.
    fn numbers(&self) -> [usize; 5] {
        ["changed", "added", "removed", "columns in", "columns out"]
            .map(|name| self.want[name].as_array().unwrap().len())
    }

    /// The title of a column on the disk, or its letter when it has none or another one has the same.
    fn title(&self, name: &str) -> String {
        let columns = &self.save.rows.columns;
        let place = columns.iter().position(|column| match column {
            ColName::Old(column) => name == (column + 1).to_string(),
            ColName::New(title) => name.strip_prefix("new ") == Some(title),
        });
        let place = place.unwrap();
        let first = String::from_utf8_lossy(&self.save.disk);
        let titles: Vec<&str> = first.lines().next().unwrap().split(',').collect();
        let title = titles.get(place).filter(|title| !title.is_empty());
        let is_the_only_one = |title: &&&str| titles.iter().filter(|one| one == title).count() == 1;
        let title = title.filter(is_the_only_one);
        title.map_or_else(|| column_letters(place), |title| title.to_string())
    }
}

/// Every save of the file, each in up to three ways.
static SAVES: LazyLock<Vec<Played>> = LazyLock::new(|| {
    let ways = |case: Value| {
        let save = Arc::new(Save::second(&case));
        let play = |way| {
            Some(Played {
                want: case.get(way)?.clone(),
                what: format!("{} ({way})", case["name"]),
                said: say_in(way, &save),
                save: Arc::clone(&save),
                way,
            })
        };
        let ways = ["clear", "suggested", "answered"].into_iter();
        ways.filter_map(play).collect::<Vec<Played>>()
    };
    common::lines("17-second-save.jsonl.gz")
        .flat_map(ways)
        .collect()
});

#[test]
fn the_list_counts_and_names_what_is_new_against_the_disk() {
    let mut cells = 0;
    for save in SAVES.iter() {
        let (said, want, what) = (&save.said, &save.want, &save.what);
        let csv = said.csv.clone().map(|csv| String::from_utf8(csv).unwrap());
        assert_eq!(csv.as_deref(), want["new"].as_str(), "{what}");
        if save.takes_back() {
            continue;
        }
        assert_eq!(said.numbers, save.numbers(), "{what}");
        let value = |text: &Value| match text.as_str().unwrap() {
            "" => "(empty)".to_owned(),
            text => text.to_owned(),
        };
        for change in want["changed"].as_array().unwrap() {
            let column = save.title(change[1].as_str().unwrap());
            let line = [&column, &value(&change[2]), &value(&change[3])];
            let line = line.map(|cell| format!("\t{cell}")).concat();
            assert!(
                said.list.contains(&line),
                "{what}: {line:?} in {}",
                said.list
            );
            cells += 1;
        }
    }
    assert!(cells > 500, "{cells}");
}

/// A row waits for an answer, and by that alone something would go back that is written already.
#[test]
fn nothing_is_written_while_something_would_go_back() {
    let (mut grey, mut told) = (0, 0);
    for save in SAVES.iter() {
        let (said, what, new) = (&save.said, &save.what, save.numbers());
        if !save.takes_back() {
            let is_new = new.iter().any(|n| *n > 0);
            let is_only_moved = said.has_moved && said.questions == 0;
            assert_eq!(said.can_be_written, is_new || is_only_moved, "{what}");
            continue;
        }
        assert!(!said.can_be_written, "{what}");
        let mut both = said.numbers.iter().zip(new);
        assert!(both.all(|(told, new)| *told <= new), "{what}: {new:?}");
        grey += 1;
        told += usize::from(said.numbers.iter().any(|n| *n > 0));
    }
    assert!(grey > 100, "{grey}");
    assert!(told > 0, "what she has done herself is told all the same");
}

/// Only then is nothing in the file that the list does not show.
#[test]
fn an_empty_list_with_other_bytes_is_only_another_order() {
    let (mut same, mut moved) = (0, 0);
    for save in SAVES.iter() {
        let (said, what) = (&save.said, &save.what);
        if save.takes_back() || said.numbers != [0; 5] {
            continue;
        }
        let Some(csv) = &said.csv else { continue };
        let is_same = *csv == save.save.disk;
        assert_eq!(save.want["nothing changed"], is_same, "{what}");
        assert!(
            is_same || said.has_moved || said.has_the_same_rows,
            "{what}"
        );
        same += usize::from(is_same);
        moved += usize::from(!is_same);
    }
    assert!(same > 200 && moved > 0, "{same} and {moved}");
}

/// The rows have numbers of their own, but a person knows the words beside them. The list says these, also for a row that the sheet does not have any more.
#[test]
fn a_row_is_named_as_people_call_it() {
    let csv = "No,Name,Price\n417,Olive oil,3.00\n418,Oat milk,4.00\n419,Rye bread,5.00\n";
    let dearer = json!([2, {"3": ["n", "3.5"]}]);
    let juice = json!([null, {"1": ["n", "420"], "2": ["s", "Apple juice"], "3": ["n", "2.5"]}]);
    let first = Save::worked(csv, &[json!(1), dearer, json!(4), juice], &[0, 1, 2]);
    let said = say_in("clear", &first);
    let list = [
        "Row\tName\tColumn\tIn the file\tNew",
        "2\tOlive oil\tPrice\t3.00\t3.50",
        "3\tOat milk\trow removed\t418, 4.00\t–",
        "4\tApple juice\tnew row\t–\t420, 2.50",
    ];
    assert_eq!(said.list.lines().collect::<Vec<_>>(), list);

    // she takes both back, and gives the bread another name
    let bread = json!([4, {"2": ["s", "Corn bread"]}]);
    let second = Save::worked(csv, &[json!(1), json!(2), json!(3), bread], &[0, 1, 2]);
    let second = Save {
        workbook: second.workbook,
        ..first.after(&said.csv.unwrap(), &said.rows.unwrap())
    };
    let list = [
        "Row\tName\tColumn\tIn the file\tNew\tNote",
        "2\tOlive oil\tPrice\t3.50\t3.00\tback to the first value",
        "3\tOat milk\tnew row\t–\t418, 4.00\tback to the first value",
        "4\t419\tName\tRye bread\tCorn bread\t",
        "\tApple juice\trow removed\t420, 2.50\t–\t",
    ];
    let said = say_in("clear", &second).list;
    assert_eq!(said.lines().collect::<Vec<_>>(), list);
}

/// What is kept beside the new CSV says about each of its rows and columns which one it is: she saves once more, and nothing is new.
#[test]
fn after_the_writing_nothing_is_new() {
    let mut written = 0;
    for played in SAVES.iter().filter(|played| !played.takes_back()) {
        written += usize::from(is_quiet(
            &played.save,
            played.way,
            &played.said,
            &played.what,
        ));
    }
    assert!(written > 900, "{written}");
}

#[test]
fn after_a_first_writing_nothing_is_new() {
    let mut written = 0;
    let first = real::saves().filter(|(name, _)| !name.starts_with("17"));
    for (name, save) in first {
        for way in ["clear", "suggested"] {
            let said = say_in(way, &save);
            written += usize::from(is_quiet(&save, way, &said, &format!("{name} ({way})")));
        }
    }
    assert!(written > 500, "{written}");
}

/// `false`: there was nothing to write, because every question has to be answered first.
fn is_quiet(save: &Save, way: &str, said: &Said, what: &str) -> bool {
    let (Some(csv), Some(rows)) = (&said.csv, &said.rows) else {
        return false;
    };
    let again = say_in(way, &save.after(csv, rows));
    assert!(again.csv.as_ref() == Some(csv), "{what}");
    assert_eq!(again.rows.as_ref(), Some(rows), "{what}");
    assert_eq!(again.numbers, [0; 5], "{what}");
    assert!(!again.has_moved && !again.can_be_written, "{what}");
    true
}

// ---- the same through the window

/// She has written once, has closed our window, and opens the CSV again while Excel still has the workbook. So everything that we know of the first writing
/// comes from the disk.
fn after_the_first_writing(save: &Save) -> Office {
    let pc = Pc::new();
    pc.write(CSV, &save.csv);
    Office::open(&pc, CSV).closes_early();
    let rows = Rows {
        sha256: work::sha256(&save.disk),
        ..save.rows.clone()
    };
    pc.run(|world| {
        let mut folder = work::take(&world, CSV).unwrap();
        folder.load(&world).unwrap();
        let finished = Finished {
            data: &save.disk,
            rows: &rows,
            did: PRICE,
        };
        folder.write(&world, &finished).unwrap();
    });
    Office::of(&pc, CSV, Window::open(pc.start(), CSV, None))
}

/// She answers one question after the other, as this way of the file does it.
fn decide(office: &mut Office, way: &str) {
    if way == "clear" || !office.window.has(id::DECIDE) {
        return;
    }
    office.window.press(id::DECIDE);
    let mut asked = 0;
    while office.window.page.name.starts_with("ask") {
        let answers = &office.window.page.answers;
        // "Type it again in Excel" decides nothing
        let last = answers.last().unwrap().id;
        let is_added = |answer: &&page::Answer| answer.text == "Add it to the CSV";
        let pressed = match way {
            "suggested" => office.window.page.main,
            _ => answers.iter().find(is_added).map(|answer| answer.id),
        };
        office.window.press(pressed.unwrap_or(last));
        asked += 1;
        assert!(asked < 1000, "the questions come to no end");
    }
}

/// The same answers, found without our window. "Keep" is the value that stands on the disk now: the file means the first one there, because it is about the
/// engine alone.
fn answers_in(way: &str, save: &Save) -> Vec<Answer> {
    let disk = common::table(&save.disk).map_err(|why| why.code()).unwrap();
    let opened = common::table(&save.csv).map_err(|why| why.code()).unwrap();
    let lines = save.rows.lines();
    let line_of = |old: usize| lines.iter().position(|line| *line == Some(old));
    let is_another = |old: usize| {
        let same = |line| disk.texts(line).eq(opened.texts(old));
        !line_of(old).is_some_and(same)
    };
    let reply = |question: &Question, item: &Item| {
        let choice = match way {
            "suggested" => item.suggested?,
            _ => (question.kind == Kind::Column).then_some(Choice::In)?,
        };
        if choice != Choice::Keep {
            return Some(Reply::Choice(choice));
        }
        let Some(Col::Old(column)) = question.column else {
            let old = item.old_row?;
            return (!is_another(old)).then_some(Reply::Choice(choice));
        };
        let place = |name: &ColName| *name == ColName::Old(column);
        let place = save.rows.columns.iter().position(place).unwrap();
        let now = line_of(item.old_row?).map(|line| disk.text_at(line, place).into_owned());
        match now {
            Some(now) if Some(&now) != item.old.as_ref() => Some(Reply::Text(now)),
            _ => Some(Reply::Choice(choice)),
        }
    };
    if way == "clear" {
        return vec![]; // nobody answers anything
    }
    let mut given = vec![];
    loop {
        let more = save.look(Answers::Given(&given), Rest::Stay, |seen| {
            let mut more = vec![];
            for question in &seen.outcome.questions {
                let open = question.items.iter().filter(|item| item.reply.is_none());
                more.extend(open.filter_map(|item| {
                    Some(Answer {
                        kind: question.kind,
                        column: question.column,
                        row: item.row,
                        reply: reply(question, item)?,
                    })
                }));
            }
            more
        });
        if more.is_empty() {
            return given;
        }
        given.extend(more);
    }
}

/// What a save has become.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Became {
    Written,
    /// Nothing may be written before a question is answered.
    Grey,
    Same,
}

fn play(played: &Played) -> Became {
    let (save, what) = (&played.save, &played.what);
    let answers = answers_in(played.way, save);
    let said = save.look(Answers::Given(&answers), Rest::Stay, say);
    let mut office = after_the_first_writing(save);
    assert_eq!(office.pc.read(CSV).unwrap(), save.disk, "{what}");
    office.saves(save.workbook.clone());
    decide(&mut office, played.way);

    if office.name() == "same" {
        assert!(said.csv.as_ref() == Some(&save.disk), "{what}");
        assert_eq!((said.numbers, said.questions), ([0; 5], 0), "{what}");
        return Became::Same;
    }
    if office.window.has(id::COPY) {
        office.window.press(id::COPY);
        assert_eq!(office.window.acts, [Act::Copy(said.list)], "{what}");
    }
    assert_eq!(office.window.has(id::MAIN), said.can_be_written, "{what}");
    let turn = office.window.page.turn;
    office.window.on(Event::Press(turn, id::MAIN));
    let disk = office.pc.read(CSV).unwrap();
    if !said.can_be_written {
        assert!(disk == save.disk, "{what}");
        return Became::Grey;
    }
    assert_eq!(office.name(), "written", "{what}");
    assert!(Some(disk) == said.csv, "{what}");

    // she saves once more, and nothing is new
    office.saves(save.workbook.clone());
    assert!(!office.window.has(id::MAIN), "{what}: {}", office.name());
    Became::Written
}

/// The most dangerous place of the program. The window says exactly what the engine says, and a click writes exactly that.
#[test]
fn every_save_of_the_file_is_the_same_through_the_window() {
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let parts = SAVES.chunks(SAVES.len().div_ceil(threads));
    let became: Vec<Became> = thread::scope(|scope| {
        let play_all = |part: &'static [Played]| part.iter().map(play).collect::<Vec<Became>>();
        let parts: Vec<_> = parts
            .map(|part| scope.spawn(move || play_all(part)))
            .collect();
        parts
            .into_iter()
            .flat_map(|part| part.join().unwrap())
            .collect()
    });
    let count = |kind| became.iter().filter(|one| **one == kind).count();
    let counts = [Became::Written, Became::Grey, Became::Same].map(count);
    assert_eq!(counts, [701, 272, 202], "written, grey, the same");
}
