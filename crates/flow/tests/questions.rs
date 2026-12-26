//! The questions in the window. Nobody decides for the person, no click counts twice, and an answer is never lost.

mod checks;
mod fake;
mod office;
mod real;
mod window;
mod work;

use nomangle_flow::page::{RowKind, id};
use nomangle_flow::session::{Act, Event};
use nomangle_flow::texts::unframed;
use serde_json::{Value, json};

use office::{Office, pc_with, price};
use real::common; // `real::excel` looks for it here
use work::CSV;

const PRICES: &str = "no,name,price\r\n0417,Olive oil,3.00\r\n0418,Oat milk,4.00\r\n\
    0419,Rye bread,5.00\r\n0420,Salt,6.50\r\n0421,Honey,7.25\r\n";

fn date(day: &str) -> Value {
    json!(["n", day, "date"])
}

/// Excel has made a date of three prices, and one more price is clear.
fn three_questions() -> Office {
    let mut office = Office::open(&pc_with(PRICES), CSV);
    office.types(&[
        (2, 3, date("46145")),
        (3, 3, date("46176")),
        (4, 3, price("5.5")),
        (5, 3, date("46207")),
    ]);
    assert_eq!(office.name(), "unclear");
    office
}

fn answers(office: &Office) -> Vec<String> {
    let answers = office.window.page.answers.iter();
    answers.map(|answer| unframed(&answer.text)).collect()
}

/// The number of the button that says this.
fn answer(office: &Office, text: &str) -> u16 {
    let said = answers(office);
    let at = said.iter().position(|answer| answer == text);
    office.window.page.answers[at.unwrap_or_else(|| panic!("{said:?}"))].id
}

/// "Question 1 of 3" stands in the title.
fn title(office: &Office) -> String {
    unframed(&office.window.page.title)
}

#[test]
fn the_questions_come_one_after_the_other_and_then_the_list() {
    let mut office = three_questions();
    let asks = "Nothing is written yet. What is not clear stays as it was until you decide.";
    assert_eq!(office.window.lines(), [asks]);
    office.window.press(id::DECIDE);
    for (at, keep) in ["Keep 3.00", "Keep 4.00", "Keep 6.50"].iter().enumerate() {
        assert_eq!(office.name(), "ask");
        assert!(
            title(&office).contains(&format!("Question {} of 3", at + 1)),
            "{}",
            title(&office)
        );
        assert_eq!(answers(&office)[0], *keep);
        office.window.press(id::ANSWER);
        assert_eq!(office.text(CSV), PRICES, "an answer writes nothing");
    }
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.list(), ["4 | Rye bread | price | 5.00 | 5.50"]);
    office.writes();
    assert_eq!(office.text(CSV), PRICES.replace("5.00", "5.50"));
}

/// Esc leaves them, and what she has said until then counts.
#[test]
fn whoever_leaves_the_questions_keeps_the_answers() {
    let mut office = three_questions();
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER);
    assert!(title(&office).contains("Question 2 of 3"));
    office.window.close();
    assert_eq!(office.name(), "unclear");
    assert!(
        office.window.headline().ends_with("2 questions"),
        "{}",
        office.window.headline()
    );
    // and the next time they begin with the first one that is still open
    office.window.press(id::DECIDE);
    assert!(
        title(&office).contains("Question 1 of 2"),
        "{}",
        title(&office)
    );
    assert_eq!(answers(&office)[0], "Keep 4.00");
}

/// What is clear can be written while questions are open, and the written window counts them. When she closes Excel they come back.
#[test]
fn the_clear_ones_can_be_written_without_an_answer() {
    let mut office = three_questions();
    office.writes();
    assert_eq!(office.text(CSV), PRICES.replace("5.00", "5.50"));
    assert!(office.says("Questions still open: 3. There the file stays as it was."));
    office.closes_excel();
    assert_eq!((office.name(), office.window.end), ("unclear", None));
    assert_eq!(office.window.acts, [Act::Appear]);
    assert_eq!(office.window.headline(), "products.csv: 3 questions");
}

/// Two clicks at once: the second one falls on the next question, which she has not read.
#[test]
fn two_clicks_at_once_answer_one_question() {
    let mut office = three_questions();
    office.window.press(id::DECIDE);
    let seen = office.window.page.turn;
    office.window.on(Event::Press(seen, id::ANSWER));
    office.window.on(Event::Press(seen, id::ANSWER));
    assert!(title(&office).contains("Question 2 of 3"));
    assert_eq!(answers(&office)[0], "Keep 4.00");
}

/// "Type it again in Excel" decides nothing. The question stays open, and the next one comes.
#[test]
fn typing_it_again_in_excel_leaves_the_question_open() {
    let mut office = three_questions();
    office.window.press(id::DECIDE);
    let again = answer(&office, "Type it again in Excel");
    office.window.press(again);
    assert_eq!(answers(&office)[0], "Keep 4.00");
    office.window.press(id::ANSWER);
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "unclear");
    assert!(office.window.headline().ends_with("1 question"));

    // she types it, and there is no question any more
    office.types(&[
        (2, 3, price("3.4")),
        (3, 3, date("46176")),
        (4, 3, price("5.5")),
        (5, 3, date("46207")),
    ]);
    let list = [
        "2 | Olive oil | price | 3.00 | 3.40",
        "4 | Rye bread | price | 5.00 | 5.50",
    ];
    assert_eq!(office.list(), list);
}

/// She saves while a question stands there. The list is made again, her answers still count, and a click for the old question does nothing.
#[test]
fn a_save_takes_the_question_away_but_not_the_answers() {
    let mut office = three_questions();
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER);
    let seen = office.window.page.turn;
    office.types(&[(2, 3, date("46145")), (3, 3, date("46176"))]);
    office.window.on(Event::Press(seen, id::ANSWER));
    assert_eq!(office.name(), "unclear");
    assert_eq!(office.window.acts, []);
    assert!(
        office.window.headline().ends_with("1 question"),
        "{}",
        office.window.headline()
    );
}

/// A double click or Enter on a question opens this one. On a change, and on a heading, it does nothing.
#[test]
fn a_question_in_the_list_opens_by_itself() {
    let mut office = three_questions();
    let list = office.window.page.list.clone().unwrap();
    assert_eq!(list.selected, Some(1), "the first question");
    office.window.press(id::LIST);
    assert_eq!(answers(&office)[0], "Keep 3.00");
    office.window.close();

    let second = 2;
    assert_eq!(list.rows[second].kind, RowKind::Unclear);
    office.window.select(second);
    assert_eq!(office.window.page.list.as_ref().unwrap().rows, list.rows);
    office.window.press(id::LIST);
    assert_eq!(answers(&office)[0], "Keep 4.00");
    office.window.close();

    for (line, row) in list.rows.iter().enumerate() {
        if row.kind == RowKind::Unclear {
            continue;
        }
        office.window.select(line);
        office.window.press(id::LIST);
        assert_eq!(office.name(), "unclear", "{row:?}");
    }
}

/// The selected line belongs to the list that she has seen. In a new one the first question is selected again.
#[test]
fn a_new_list_does_not_open_the_old_line() {
    let mut office = three_questions();
    let old = office.window.page.turn;
    office.window.select(3);
    office.types(&[(5, 3, date("46207")), (6, 3, price("8"))]);
    office.window.on(Event::Select(old, 3));
    office.window.on(Event::Press(old, id::LIST));
    assert_eq!(
        office.name(),
        "unclear",
        "that double click was for the old list"
    );
    office.window.press(id::LIST);
    assert_eq!(answers(&office)[0], "Keep 6.50");
}

/// Equal questions can be answered together. An invisible sign stands before three numbers, and one of them can be a day: that one is asked by itself.
#[test]
fn only_equal_questions_are_answered_together() {
    let mut office = Office::open(&pc_with(PRICES), CSV);
    let hidden = |number: &str| json!(["s", format!("\u{200e}{number}")]);
    office.types(&[
        (2, 3, hidden("14")),
        (3, 3, hidden("46380")),
        (4, 3, hidden("47")),
    ]);
    office.window.press(id::DECIDE);
    let first = answers(&office);
    let tick = office.window.page.tick.clone().expect("a box");
    assert!(unframed(&tick.text).contains("(1)"), "{}", tick.text);
    assert!(!tick.on);
    office.window.tick();
    assert_eq!(office.window.is_ticked(), Some(true));
    let pressed = office.window.page.main.expect("one is suggested");
    office.window.press(pressed);

    assert!(
        title(&office).contains("Question 3 of 3"),
        "{}",
        title(&office)
    );
    assert_eq!(answers(&office)[0], "Keep 4.00", "it can be a day");
    assert_ne!(answers(&office), first);
    assert_eq!(office.window.page.tick, None);
    office.window.press(id::ANSWER);
    let list = [
        "2 | Olive oil | price | 3.00 | 14.00",
        "4 | Rye bread | price | 5.00 | 47.00",
    ];
    assert_eq!(office.list(), list);
}

/// She leaves the first question open and answers the second one for all that are like it. The third one is another question, and it still comes.
#[test]
fn an_answer_for_all_counts_for_those_before_it_too() {
    let mut office = Office::open(&pc_with(PRICES), CSV);
    let hidden = |number: &str| json!(["s", format!("\u{200e}{number}")]);
    office.types(&[
        (2, 3, hidden("14")),
        (3, 3, hidden("47")),
        (4, 3, hidden("46380")),
    ]);
    office.window.press(id::DECIDE);
    office
        .window
        .press(answer(&office, "Type it again in Excel"));
    assert!(title(&office).contains("Question 2 of 3"));
    office.window.tick();
    let pressed = office.window.page.main.expect("one is suggested");
    office.window.press(pressed);
    assert_eq!(office.name(), "ask");
    assert_eq!(answers(&office)[0], "Keep 5.00");
}

/// The box is for this question. The next one begins without it.
#[test]
fn the_box_for_the_others_does_not_stay_ticked() {
    let mut office = three_questions();
    office.window.press(id::DECIDE);
    let has_a_box = office.window.page.tick.is_some();
    if has_a_box {
        office.window.tick();
        office.window.tick();
    }
    office.window.press(id::ANSWER);
    assert!(title(&office).contains("Question 2 of 3"));
    assert_ne!(office.window.is_ticked(), Some(true));
}

/// A clear change stands in the same row as an open question. It waits, and the list says so.
#[test]
fn a_change_in_a_row_with_a_question_waits_for_it() {
    let csv =
        "no,name,shelf,stock,price\r\n0417,Olive oil,A2,12,3.00\r\n0418,Oat milk,B1,7,4.00\r\n";
    let stock = || (2, 4, json!(["n", "9"]));
    let clear = || (3, 5, price("5.5"));
    let mut office = Office::open(&pc_with(csv), CSV);
    office.types(&[stock(), (2, 5, date("46145")), clear()]);
    let list = [
        "Questions (1)",
        "2 | Olive oil | price | 3.00 | 2026-05-03 | Excel made a date of it",
        "2 | Olive oil | stock | 12 | 9 | waits for your answer",
        "All other changes (1)",
        "3 | Oat milk | price | 4.00 | 5.50 | ",
    ];
    assert_eq!(office.list(), list);
    office.writes();
    let clear_one = csv.replace("4.00", "5.50");
    assert_eq!(office.text(CSV), clear_one);

    // with the answer it comes too
    office.types(&[stock(), (2, 5, date("46145")), clear()]);
    office.window.press(id::DECIDE);
    let keep = answer(&office, "Keep 3.00");
    office.window.press(keep);
    assert_eq!(office.list(), ["2 | Olive oil | stock | 12 | 9"]);
    office.writes();
    assert_eq!(office.text(CSV), clear_one.replace(",12,", ",9,"));
}

/// Too much of a row is new: then the old price could belong to another product. It is not offered, and nothing is suggested in its place.
#[test]
fn an_old_value_is_only_offered_for_its_own_row() {
    let mut office = Office::open(&pc_with(PRICES), CSV);
    office.types(&[(2, 2, json!(["s", "Vinegar"])), (2, 3, date("46145"))]);
    office.window.press(id::DECIDE);
    let said = answers(&office);
    assert!(
        !said.iter().any(|answer| answer.starts_with("Keep")),
        "{said:?}"
    );
    assert_eq!(said[0], "Leave it empty", "{said:?}");
    assert_eq!(office.window.page.main, None, "nothing is blue");
}

/// 5-5 in the price of a new row: Excel makes 46145 or so of it, and there is no old price to keep. The day number must not stand on top. Somebody at a real PC
/// looked for "Keep" there and did not find it.
#[test]
fn a_new_row_gets_the_safe_answer_first() {
    for price in [json!(["n", "46147", "", 2]), date("46147")] {
        let mut office = Office::open(&pc_with(PRICES), CSV);
        let rows = PRICES.lines().count();
        let mut sheet: Vec<Value> = (1..=rows).map(|row| json!(row)).collect();
        sheet.push(json!([null, {"1": ["s", "0422"], "2": ["s", "Vinegar"], "3": price}]));
        office.makes(&sheet);
        office.window.press(id::DECIDE);
        let said = answers(&office);
        assert_eq!(said[0], "Leave it empty", "{said:?}");
        assert!(
            said.iter().any(|one| one.contains("2026-05-05")),
            "{said:?}"
        );
        assert_eq!(said.last().unwrap(), "Type it again in Excel");
        assert_eq!(office.window.page.main, None, "nothing is blue");
        office.window.press(id::ANSWER);
        office.writes();
        assert_eq!(office.text(CSV), format!("{PRICES}0422,Vinegar,\r\n"));
    }
}

/// Everything is answered with "Keep", and nothing else is new. Then there is nothing to write, and the window says so. She has decided, so nobody asks again.
#[test]
fn when_everything_is_kept_nothing_is_new() {
    let kept = || {
        let mut office = Office::open(&pc_with(PRICES), CSV);
        office.types(&[(2, 3, date("46145"))]);
        office.window.press(id::DECIDE);
        office.window.press(id::ANSWER);
        assert_eq!(office.name(), "same");
        office
    };
    let mut office = kept();
    office.window.press(id::MINIMISE);
    assert_eq!(office.window.acts, [Act::Minimise]);
    office.closes_excel();
    assert_eq!(office.window.end, Some(0));

    // she closes our window first
    let mut office = kept();
    office.closes_early();
    assert_eq!(office.window.end, Some(0));
}

/// She closes Excel in the middle of the questions. They stay, and afterwards the window asks once about what is not written.
#[test]
fn excel_can_be_closed_while_a_question_stands_there() {
    let mut office = three_questions();
    office.window.press(id::DECIDE);
    office.closes_excel();
    assert_eq!((office.name(), office.window.end), ("ask", None));
    for _ in 0..3 {
        office.window.press(id::ANSWER);
    }
    assert_eq!(office.name(), "changed-3");
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "close-unwritten");
    office.writes();
    assert_eq!(office.text(CSV), PRICES.replace("5.00", "5.50"));

    // only questions are open: there is nothing to write yet, so the list comes back, and she can still decide
    let mut office = Office::open(&pc_with(PRICES), CSV);
    office.types(&[(2, 3, date("46145"))]);
    office.window.press(id::HARMLESS);
    office.closes_excel();
    assert_eq!((office.name(), office.window.end), ("unclear", None));
    assert_eq!(office.window.acts, [Act::Appear]);
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "close-unwritten");
    assert!(!office.window.has(id::MAIN), "nothing is decided");
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));
}

/// Seen on a real PC: the list said "2 questions", and none of its buttons led to them.
#[test]
fn the_first_button_leads_to_the_questions() {
    let mut office = three_questions();
    let page = &office.window.page;
    assert_eq!(page.buttons[0].text, "An&swer 3 questions");
    assert_eq!([Some(page.buttons[0].id), page.main], [Some(id::DECIDE); 2]);
    office.window.press(id::DECIDE);
    for _ in 0..3 {
        assert_eq!(office.name(), "ask");
        office.window.press(id::ANSWER);
    }
    assert_eq!(office.window.page.main, Some(id::MAIN));
    assert!(!office.window.has(id::DECIDE), "nothing is open any more");
}

/// Excel is closed, and only a question is open: she can still answer it, and then it is written.
#[test]
fn a_question_can_be_answered_after_excel_is_closed() {
    let mut office = Office::open(&pc_with(PRICES), CSV);
    office.types(&[(2, 3, date("46145"))]);
    office.window.press(id::HARMLESS);
    office.closes_excel();
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "close-unwritten");
    let buttons = office.window.page.buttons.iter();
    let buttons: Vec<&str> = buttons.map(|button| &*button.text).collect();
    assert_eq!(buttons, ["An&swer 1 question", "&Close without writing"]);
    office.window.press(id::DECIDE);
    assert_eq!(office.name(), "ask");
    assert_eq!(answers(&office)[0], "Keep 3.00");
    office.window.press(id::ANSWER + 1);
    assert_eq!(office.name(), "changed-3");
    office.writes();
    assert_ne!(office.text(CSV), PRICES);
}

/// A picture in a cell reaches us as an error of Excel, and a new row shows what stands in it and no empty fields.
#[test]
fn a_picture_is_named_and_a_new_row_is_readable() {
    let mut office = Office::open(&pc_with(PRICES), CSV);
    office.types(&[(2, 2, json!(["e", "#VALUE!"]))]);
    office.window.press(id::DECIDE);
    let lines = office.window.lines();
    assert!(lines.last().unwrap().contains("picture"), "{lines:?}");

    let mut office = Office::open(&pc_with(PRICES), CSV);
    let rows = office.table().rows.len();
    let mut sheet: Vec<Value> = (1..=rows).map(|row| json!(row)).collect();
    sheet.extend([json!([null, {}]), json!([null, {"3": ["e", "#VALUE!"]}])]);
    office.makes(&sheet);
    let row = rows + 2;
    let line = format!("{row} |  | new row | – | #VALUE! | outside the list");
    assert!(office.list().contains(&line), "{:?}", office.list());
}

/// Without an answer nothing is written, whatever is pressed: every button of every question, one after the other.
#[test]
fn no_answer_writes_into_the_csv() {
    let mut office = three_questions();
    office.window.press(id::DECIDE);
    for id in office.window.controls() {
        let mut other = three_questions();
        other.window.press(id::DECIDE);
        other.window.press(id);
        assert_eq!(other.text(CSV), PRICES, "{id}");
    }
}
