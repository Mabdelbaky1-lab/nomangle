//! What a person can still see and change after she has answered, written, or put a list away. And what the window says then: never more than is true.

mod checks;
mod fake;
mod office;
mod real;
mod window;
mod work;

use nomangle_flow::page::id;
use nomangle_flow::session::{Act, Event};
use nomangle_flow::texts::unframed;
use nomangle_flow::world::Lang;
use serde_json::{Value, json};

use fake::Pc;
use office::{Office, SHOP, pc_with, price};
use real::common; // `real::excel` looks for it here
use window::Window;
use work::{CSV, FOREIGN};

/// The date that Excel makes of 3.5 in some countries.
fn a_date() -> Value {
    json!(["n", "46145", "date"])
}

fn dearer() -> String {
    SHOP.replace("3.00", "3.50")
}

/// Excel has made a date of a price, and she has said "Keep 3.00".
fn with_an_answer() -> Office {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, a_date())]);
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER);
    office
}

fn buttons(office: &Office) -> Vec<String> {
    let buttons = office.window.page.buttons.iter();
    buttons.map(|button| button.text.replace('&', "")).collect()
}

// ---- an answer is not for ever

#[test]
fn an_answer_that_keeps_something_out_of_the_csv_is_told_and_can_be_changed() {
    let mut office = with_an_answer();
    assert_eq!(office.window.headline(), "products.csv: nothing new");
    let held = "Everything from Excel is in the CSV, except what you decided otherwise: 1. Change an answer";
    assert_eq!(office.window.lines(), [held]);

    // she types the same thing once more and saves. The window comes and says what is so
    office.types(&[(2, 3, a_date())]);
    assert_eq!(office.window.lines(), [held]);
    assert_eq!(office.window.acts, [Act::Appear]);
    office.types(&[(2, 3, a_date())]);
    assert_eq!(office.window.acts, [], "it was said a moment ago");

    office.window.press(id::ANSWERS);
    assert_eq!(office.name(), "decided");
    let line = "2 | Olive oil | price | 3.00 | 2026-05-03 | Keep 3.00";
    let shown = office.list().concat().replace('\u{200e}', "");
    assert_eq!(shown, line);
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "same");

    office.window.press(id::ANSWERS);
    office.window.select(0);
    office.window.press(id::LIST);
    assert_eq!(office.name(), "ask");
    office.window.press(id::ANSWER + 1);
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.list(), ["2 | Olive oil | price | 3.00 | 2026-05-03"]);
    assert!(office.window.has(id::ANSWERS), "there it stands too");
    office.writes();
    assert_eq!(office.text(CSV), SHOP.replace("3.00", "2026-05-03"));
}

/// She opens it again and goes away without a new answer. Then it is an open question, and nothing was written.
#[test]
fn a_question_that_is_asked_again_is_open_until_she_answers() {
    let mut office = with_an_answer();
    office.window.press(id::ANSWERS);
    office.window.press(id::MAIN);
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.headline(), "products.csv: 1 question");
    office.types(&[(2, 3, a_date())]);
    assert_eq!(office.name(), "unclear", "the old answer is forgotten");
    assert_eq!(office.text(CSV), SHOP);
}

/// "Leave it out of the CSV" was said once, and since then she has typed more into this column.
#[test]
fn a_column_that_was_left_out_can_still_come_in() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let colour = |more: &str| {
        let text = |text: &str| json!(["s", text]);
        [
            (1, 4, text("colour")),
            (2, 4, text("green")),
            (3, 4, text(more)),
        ]
    };
    office.types(&colour("white"));
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER);
    assert!(
        office.says("Everything from Excel is in the CSV, except what you decided otherwise: 1.")
    );
    office.types(&colour("grey"));
    office.window.press(id::ANSWERS);
    assert_eq!(
        office.list(),
        [" |  | colour | – |  | Leave it out of the CSV"]
    );
    office.window.press(id::MAIN);
    office.window.press(id::ANSWER + 1);
    office.writes();
    let with_colours = "no,name,price,colour\r\n0417,Olive oil,3.00,green\r\n\
        0418,Oat milk,4.00,grey\r\n0419,Rye bread,5.00,\r\n";
    assert_eq!(office.text(CSV), with_colours);
}

/// The answer was about 13.3333, and the formula shows something else now.
#[test]
fn an_answer_about_a_formula_is_only_about_its_result() {
    let row = |result: &str| {
        let formula = json!(["n", result, "", null, "Rates!B2*3"]);
        json!([null, {"1": ["s", "0420"], "2": ["s", "Salt"], "3": formula}])
    };
    let sheet = |result: &str| [json!(1), json!(2), json!(3), json!(4), row(result)];
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.makes(&sheet("13.3333"));
    assert_eq!(office.name(), "unclear", "{:?}", office.list());
    office.window.press(id::DECIDE);
    let answers = &office.window.page.answers;
    let empty = answers
        .iter()
        .find(|answer| answer.text == "Leave it empty");
    let empty = empty.unwrap().id;
    office.window.press(empty);
    office.writes();
    assert_eq!(office.text(CSV), format!("{SHOP}0420,Salt,\r\n"));
    office.makes(&sheet("13.3333"));
    assert_eq!(office.name(), "same");
    office.makes(&sheet("7.1234"));
    assert!(
        ["unclear", "back"].contains(&office.name()),
        "{}",
        office.name()
    );
}

/// With the box ticked, "Type it again" is for all of them, and the box is not ticked by itself for the next question.
#[test]
fn the_box_counts_for_one_answer_only() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let dates = [(2, 3, a_date()), (3, 3, a_date()), (4, 3, a_date())];
    office.types(&dates);
    office.window.press(id::DECIDE);
    let again = office.window.page.answers.last().unwrap().id;
    office.window.press(again);
    assert_eq!(office.window.is_ticked(), Some(false));
    office.window.press(id::HARMLESS);

    office.window.press(id::DECIDE);
    office.window.tick();
    office.window.press(again);
    assert_eq!(office.name(), "unclear", "she types all three again");
    assert_eq!(office.window.headline(), "products.csv: 3 questions");
}

// ---- after a writing

/// Ctrl+S out of habit. It must not sound as if her work was lost.
#[test]
fn a_second_save_after_a_writing_does_not_say_that_nothing_has_changed() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, price("3.5"))]);
    office.writes();
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.window.headline(), "products.csv: nothing new");
    let all = "Everything from Excel is in the CSV already.";
    assert_eq!(office.window.lines(), [all]);
}

#[test]
fn the_written_window_leads_to_the_open_questions() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, a_date()), (4, 3, price("6"))]);
    office.writes();
    assert_eq!(buttons(&office), ["Answer 1 question", "Undo", "Minimise"]);
    assert_eq!(office.window.page.main, Some(id::DECIDE));
    office.window.press(id::DECIDE);
    assert_eq!(office.name(), "ask");
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "same");
    assert_eq!(office.text(CSV), SHOP.replace("5.00", "6.00"));
}

/// The first row ends before the note. What stands beside it in the new column was left empty after everything else was written, so nothing is new. With an empty field more at its
/// end the CSV would have other bytes and the list nothing to say, and she would read "Please report it".
#[test]
fn a_short_row_stays_short_when_its_new_field_is_left_empty() {
    let csv = "no,name,price,note\r\n1,Tea,4.50\r\n2,Salt,1.20,new\r\n3,Soap,2.00,old\r\n";
    let mut office = Office::open(&pc_with(csv), CSV);
    let text = |text: &str| json!(["s", text]);
    let cells = [
        (1, 5, text("shelf")),
        (2, 5, json!(["e", "#N/A"])),
        (3, 5, text("A2")),
    ];
    office.types(&cells);
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER + 1);
    office.window.press(id::HARMLESS);
    office.writes();
    let new =
        "no,name,price,note,shelf\r\n1,Tea,4.50\r\n2,Salt,1.20,new,A2\r\n3,Soap,2.00,old,\r\n";
    assert_eq!(office.text(CSV), new);
    office.window.press(id::DECIDE);
    assert_eq!(office.name(), "ask");
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "same");
    assert_eq!(office.text(CSV), new);
}

// ---- after "Not now"

/// One of the changes is ten times too high. The window goes on saying that there is something, and the list comes back with it.
#[test]
fn a_list_that_was_put_away_can_be_had_again() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, price("30")), (4, 3, price("6"))]);
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "waiting");
    assert!(office.says("Not in the CSV yet: 2 cells changed. Show the list"));
    office.window.press(id::UNWRITTEN);
    assert_eq!(office.name(), "changed-3");
    assert!(office.list().concat().contains("10 times as high"));

    // and when she closes Excel, it is the list that comes, and not only its numbers
    office.window.press(id::HARMLESS);
    office.closes_excel();
    assert_eq!((office.name(), office.window.end), ("changed-3", None));
    assert!(office.list().concat().contains("10 times as high"));
    office.window.press(id::HARMLESS);
    assert_eq!(buttons(&office), ["Write 2 changes", "Close, go on later"]);
}

/// Who only hears the window learns that something stands on top, before Enter writes it.
#[test]
fn a_warning_is_heard_too() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, price("30")), (4, 3, price("6"))]);
    let said = unframed(&office.window.page.said());
    assert!(
        said.starts_with("Your changes are here: 2 cells changed, 1 to look at first"),
        "{said}"
    );
    office.types(&[(2, 3, a_date()), (3, 3, a_date())]);
    office.window.press(id::DECIDE);
    let said = unframed(&office.window.page.said());
    assert!(
        said.ends_with("Do the same for the others in this column (1), each with its own value"),
        "{said}"
    );
}

// ---- "Always write"

/// The box was ticked weeks ago. The window says what happens at the next save, and there the tick can be taken out.
#[test]
fn with_the_box_ticked_nobody_is_told_that_nothing_goes_into_the_csv() {
    let pc = pc_with(SHOP);
    for lang in Lang::ALL {
        let mut office = Office::open_in(&pc, CSV, Some(lang));
        assert_eq!(office.window.is_ticked(), None);
        let calm = office.window.lines()[0].clone();
        let cells = office.table();
        let other = if cells.text_at(1, 2) == "3.00" {
            "3.5"
        } else {
            "3"
        };
        office.types(&[(2, 3, price(other))]);
        office.window.tick();
        office.writes();
        office.closes_excel();

        let mut office = Office::open_in(&pc, CSV, Some(lang));
        assert_ne!(office.window.lines()[0], calm);
        assert_eq!(office.window.is_ticked(), Some(true));
        office.window.tick();
        assert_eq!(office.window.lines()[0], calm);
        office.window.close();
        office.closes_excel();
    }
}

// ---- two files

/// The second file is no sum of both, and whoever takes it for that loses the work of a colleague.
#[test]
fn a_second_file_says_what_it_does_not_have() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, price("3.5"))]);
    office.pc.write(CSV, SHOP.replace("5.00", "9.00"));
    office.writes();
    assert_eq!(office.name(), "conflict");
    let note = unframed(&office.window.page.answers[0].note);
    assert_eq!(
        note,
        "products (my changes).csv, in the same folder. The changes of the other person are not in it."
    );
    office.window.press(id::ANSWER);
    assert!(office.says("This file is new"));
    assert!(office.window.lines()[0].ends_with("Neither file has both."));
}

/// She has brought back a version from the first day, and the workbook is one from the second. Nobody else has done anything.
#[test]
fn her_own_undo_is_not_blamed_on_another_person() {
    let pc = pc_with(SHOP);
    let next_day = |pc: &Pc| {
        pc.clock("2026-12-26T09:00:00");
        Office::open(pc, CSV)
    };
    let mut office = Office::open(&pc, CSV);
    office.types(&[(2, 3, price("3.5"))]);
    office.writes();
    office.closes_excel();
    let mut office = next_day(&pc);
    assert_eq!(office.opened, dearer().as_bytes());
    office.types(&[(4, 3, price("6"))]);
    office.writes();
    office.window.press(id::UNDO);
    let oldest = office.window.page.choices.len() - 1;
    office.window.choose(oldest);
    office.writes();
    assert_eq!(office.text(CSV), SHOP);

    office.types(&[(4, 3, price("7"))]);
    assert_eq!(
        office.window.headline(),
        "products.csv is an older version now"
    );
    assert!(office.says("You brought it back yourself"));
    let note = unframed(&office.window.page.answers[0].note);
    assert_eq!(note, "products (my changes).csv, in the same folder");
    office.window.press(id::HARMLESS);
    assert!(
        !office.says(work::CHANGED_OUTSIDE),
        "{:?}",
        office.window.lines()
    );
    // and another program is still another program
    office.pc.write(CSV, FOREIGN);
    office.types(&[(4, 3, price("7"))]);
    assert_eq!(
        office.window.headline(),
        "products.csv was changed in the meantime"
    );
}

// ---- before anything is open

#[test]
fn a_file_that_does_not_call_itself_a_csv_is_not_accused_of_it() {
    let sentences = [
        (
            "prices.xlsx",
            "PK\u{3}\u{4}...",
            &[
                "This is an Excel file or a packed file. NoMangle is for CSV files.",
                "Excel opens this file itself and changes nothing in it.",
            ][..],
        ),
        (
            "offer.PDF",
            "%PDF-1.7",
            &["This is a PDF. NoMangle is for CSV files."],
        ),
        (
            "prices.csv",
            "PK\u{3}\u{4}...",
            &["This is an Excel file or a packed file, only its name ends with .csv."],
        ),
    ];
    for (name, data, said) in sentences {
        let pc = Pc::new();
        let path = format!("C:/Users/Sara/Documents/{name}");
        pc.write(&path, data);
        let window = Window::open(pc.start(), &path, None);
        assert_eq!(window.lines()[..said.len()], *said, "{name}");
    }
}

/// Whoever has no Excel learns it from the first window, and not after a file was chosen. And that a free program is enough.
#[test]
fn without_a_program_for_excel_files_the_first_window_says_so() {
    let needs = "This PC has no program for Excel files yet. NoMangle needs Microsoft Excel or LibreOffice (free).";
    for csv in [None, Some(SHOP)] {
        let pc = Pc::new();
        if let Some(csv) = csv {
            pc.write(CSV, csv);
            drop(Office::open(&pc, CSV));
            pc.switch_on();
        }
        assert!(!Window::start(&pc).lines().contains(&needs.into()));
        pc.set(|settings| settings.program = None);
        assert!(Window::start(&pc).lines().contains(&needs.into()));
    }
}

/// A new row has four values, and one of them is a phone number with a digit too few.
#[test]
fn a_warning_about_a_new_row_names_its_column() {
    let list = "code,name,phone\r\nA-1,Tea,0522000961\r\nA-2,Salt,0522000962\r\nA-3,Mint,0522000963\r\nA-4,Soap,0522000964\r\n";
    let mut office = Office::open(&pc_with(list), CSV);
    let row = json!([null, {"1": ["s", "A-5"], "2": ["s", "Figs"], "3": ["s", "052200096"]}]);
    office.makes(&[json!(1), json!(2), json!(3), json!(4), json!(5), row]);
    let line = office.list().concat();
    assert!(
        line.ends_with("phone: longer or shorter than the others here"),
        "{line}"
    );
    office.window.on(Event::Look);
}
