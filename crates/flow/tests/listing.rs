//! The list of changes with made-up facts: what stands in which group, what is said about it, and what the button may do.

mod checks;
mod made;

use made::{Made, item, keep_or};
use nomangle_core::{
    AddedRow, Choice, Col, ColName, ColumnSummary, Item, Kind, LookAt, Notice, Step, Waiting,
};
use nomangle_flow::asking::asks;
use nomangle_flow::listing::Listing;
use nomangle_flow::numbers::Numbers;
use nomangle_flow::order::RowOrder;
use nomangle_flow::page::{ColumnKind, Page, RowKind, Tone, id};
use nomangle_flow::texts::{Words, unframed};
use nomangle_flow::world::Lang;

const EN: Words = Words(Lang::En);
const NAME: Col = Col::Old(0);
const PRICE: Col = Col::Old(1);
const STOCK: Col = Col::Old(2);

/// `n2,p2,s2` in the second row of Excel, and so on.
fn shop(rows: usize) -> Made {
    let lines = (2..=rows).map(|row| format!("n{row},p{row},s{row}\n"));
    let mut made = Made::new(
        "shop.csv",
        &("Name,Price,Stock\n".to_owned() + &lines.collect::<String>()),
    );
    made.name = Some(0);
    made
}

/// What the person has set in the window.
#[derive(Clone, Copy, Default)]
struct Set<'a> {
    always: bool,
    search: &'a str,
    is_first: bool,
}

/// Everything that a window gets from one list.
struct Seen {
    page: Page,
    /// The question behind every line.
    opens: Vec<Option<usize>>,
    copy: String,
    numbers: Numbers,
    is_plain: bool,
}

fn made_with(made: &Made, w: Words, set: Set<'_>) -> Seen {
    let asks = asks(&made.outcome);
    let listing = made.look(|facts| Listing::new(w, facts, &asks, set.is_first));
    let page = listing.page(set.always, set.search);
    checks::check("the list", &page);
    let lines = page.list.as_ref().map_or(0, |list| list.rows.len());
    assert_eq!(listing.question(set.search, Some(lines)), None);
    Seen {
        page,
        opens: (0..lines)
            .map(|line| listing.question(set.search, Some(line)))
            .collect(),
        copy: listing.copied(),
        numbers: listing.news.numbers,
        is_plain: listing.is_plain,
    }
}

fn listed(made: &Made) -> Seen {
    made_with(made, Words(Lang::Ar), Set::default());
    made_with(made, EN, Set::default())
}

/// The lines as a person reads them, with `|` between the cells.
fn read(page: &Page) -> Vec<String> {
    let rows = page.list.iter().flat_map(|list| &list.rows);
    let line = |cells: Vec<&str>| cells.join("|");
    rows.map(|row| line(row.cells.iter().map(|cell| &*cell.text).collect()))
        .collect()
}

fn said(page: &Page) -> Vec<String> {
    page.lines.iter().map(|line| unframed(&line.text)).collect()
}

fn button(page: &Page) -> (&str, bool) {
    (&page.buttons[0].text, page.buttons[0].enabled)
}

/// The button that writes. While a question is open it stands behind the one that leads there, and without anything clear it is not there.
fn writing(page: &Page) -> Option<(&str, bool)> {
    let button = page.buttons.iter().find(|button| button.id == id::MAIN)?;
    Some((&button.text, button.enabled))
}

#[test]
fn a_few_changes_need_no_heading_and_no_note() {
    let mut made = shop(1200);
    made.change(1042, PRICE, "1.00");
    made.change(3, STOCK, "");
    let listing = listed(&made);
    assert_eq!(
        unframed(&listing.page.headline),
        "shop.csv: 2 cells changed"
    );
    // in the order of the sheet, and a number as Excel shows it
    assert_eq!(
        read(&listing.page),
        ["3|n3|Stock|s3|(empty)", "1042|n1042|Price|p1042|1.00"]
    );
    assert_eq!(button(&listing.page), ("&Write 2 changes", true));
    assert!(listing.is_plain);
    assert_eq!((listing.page.lines.len(), listing.page.width), (1, 660));
    let columns = listing.page.list.unwrap().columns;
    let kinds: Vec<ColumnKind> = columns.iter().map(|column| column.kind).collect();
    use ColumnKind::{New, Number, Plain};
    assert_eq!(kinds, [Number, Plain, Plain, Plain, New]);
}

/// After a save the window comes by itself. Who does not see it hears first that this is the list.
#[test]
fn a_screen_reader_says_that_the_changes_are_here() {
    let mut made = shop(10);
    made.change(3, STOCK, "");
    let said = listed(&made).page.said();
    let said: Vec<&str> = said.split("\r\n").collect();
    assert_eq!(said[0], "Your changes are here: 1 cell changed");
    assert_eq!(said.len(), 2, "and what stands above the list");
}

#[test]
fn from_31_changes_on_there_are_sums_and_a_box_to_search_in() {
    let long = |cells: usize| {
        let mut made = shop(100);
        for row in 2..cells + 2 {
            made.change(row, PRICE, "1.00");
        }
        let sum = |column, count| ColumnSummary {
            up: count,
            ..sum_of(column, count)
        };
        made.sums = vec![
            sum(NAME, 4),
            sum(STOCK, 3),
            sum(PRICE, 9),
            sum(Col::Old(3), 5),
            sum(PRICE, 7),
        ];
        listed(&made).page
    };
    let short = long(30);
    assert_eq!((short.name, short.lines.len()), ("changed-3", 1));
    assert_eq!(short.list.unwrap().search, None);

    let long = long(31);
    assert_eq!((long.name, long.width), ("changed-300", 760));
    // the three columns with the most changes. Three changes need no sum
    assert_eq!(said(&long)[1..], ["Price: 9 up", "Price: 7 up", "D: 5 up"]);
    assert!(long.lines[1..].iter().all(|line| line.tone == Tone::Strong));
    let list = long.list.unwrap();
    assert_eq!(list.search.as_deref(), Some("Find in the list"));
    assert_eq!(list.rows.len(), 31, "never cut");

    // four changes in one column are no few any more
    let mut made = shop(100);
    for row in 2..=40 {
        made.change(row, PRICE, "1.00");
    }
    made.sums = vec![sum_of(NAME, 3), sum_of(STOCK, 4)];
    assert_eq!(said(&listed(&made).page)[1..], ["Stock: 4 changed"]);
    // and what goes back by itself is in the sums too, but it is not hers
    made.since.takes_back = true;
    assert_eq!(said(&listed(&made).page).len(), 1);

    // a sum counts cells, and so do the changes that need one
    let mut made = shop(9);
    made.change(3, PRICE, "1");
    made.sums = vec![sum_of(PRICE, 9)];
    for row in 10..45 {
        made.add(row, &["n", "p", "s"], &[]);
    }
    let rows = listed(&made).page;
    assert_eq!((rows.name, rows.lines.len()), ("changed-3", 1));
    assert!(rows.list.unwrap().search.is_some());
}

fn sum_of(column: Col, count: usize) -> ColumnSummary {
    ColumnSummary {
        column,
        count,
        look: vec![],
        filled: 0,
        emptied: 0,
        up: 0,
        down: 0,
        step: None,
        same: vec![],
        part: None,
        examples: vec![],
    }
}

#[test]
fn a_sum_says_what_the_changes_have_in_common() {
    let said_about = |sum: ColumnSummary| {
        let mut made = shop(50);
        for row in 2..42 {
            made.change(row, PRICE, "1.00");
        }
        made.sums = vec![sum];
        said(&listed(&made).page)[1].clone()
    };
    let usual = || sum_of(PRICE, 40);
    let text = str::to_owned;
    let same = vec![(text("5.00"), text("5.50"), 1030), (text("6"), text(""), 4)];
    for (sum, words) in [
        (usual(), "Price: 40 changed"),
        (
            ColumnSummary {
                up: 40,
                step: Some(Step::Amount(text("0.50"), 40)),
                ..usual()
            },
            "Price: 40 up, all by +0.50",
        ),
        (
            ColumnSummary {
                down: 38,
                step: Some(Step::Percent(text("-2.5"), 30)),
                filled: 2,
                ..usual()
            },
            "Price: 38 down, most by -2.5%, were empty: 2",
        ),
        (
            ColumnSummary {
                part: Some((text("GmbH"), text("AG"), 40)),
                ..usual()
            },
            "Price: “GmbH” became “AG”: 40",
        ),
        // up and down would say the same once more
        (
            ColumnSummary {
                up: 40,
                same,
                ..usual()
            },
            "Price: 5.00 → 5.50: 1,030, 6 → (empty): 4",
        ),
    ] {
        assert_eq!(said_about(sum), words);
    }
}

#[test]
fn what_nobody_would_expect_stands_in_front() {
    let mut made = shop(50);
    made.change(2, PRICE, "9.00");
    made.change(9, PRICE, "0").look = vec![LookAt::Zero, LookAt::High(3)];
    made.add(20, &["n51", "", "7"], &[LookAt::Twice]);
    made.add(21, &["n52", "1", "2"], &[]);
    let listing = listed(&made);
    assert_eq!(
        read(&listing.page),
        [
            "Look at these first (2)",
            "9|n9|Price|p9|0|is 0 now, 3 times as high",
            "20|n51|new row|–|7|exists twice now",
            "All other changes (2)",
            "2|n2|Price|p2|9.00|",
            "21|n52|new row|–|1, 2|",
        ]
    );
    assert!(!listing.is_plain, "somebody has to look at it");
    let kinds: Vec<RowKind> = listing
        .page
        .list
        .unwrap()
        .rows
        .iter()
        .map(|row| row.kind)
        .collect();
    assert_eq!(
        kinds[..4],
        [RowKind::Group, RowKind::Look, RowKind::Look, RowKind::Group]
    );
    // every reason has its words
    let mut made = shop(9);
    use LookAt::*;
    let all = [
        Title,
        Empty,
        Twice,
        Zero,
        Sign,
        High(2),
        Low(100),
        Length,
        Year,
        Space,
        Edge,
        Break,
        Hidden,
    ];
    made.change(2, PRICE, "x").look = all.to_vec();
    let notes = read(&listed(&made).page)[0]
        .split('|')
        .next_back()
        .unwrap()
        .to_owned();
    assert_eq!(notes.split(", ").count(), all.len(), "{notes}");
    assert!(
        notes.contains("2 times as high, only 1/100 of the old value"),
        "{notes}"
    );
}

/// Half a row is a wrong row: what is clear in it waits too, directly below its question, and is not counted.
#[test]
fn what_waits_stands_below_its_question() {
    let mut made = shop(50);
    let date = |row| keep_or(row, "5", Choice::Form, "2026-05-14");
    made.ask(Kind::Date, Some(PRICE), vec![date(12), date(19)]);
    made.wait(19, STOCK, "30");
    made.wait(12, STOCK, "31");
    made.wait(12, NAME, "tea");
    let new_row = item(51, None, "#N/A", &[(Choice::Empty, "")]);
    made.ask(Kind::Error, Some(PRICE), vec![new_row]);
    // rows without a question of their own: one of them may have taken the place of the row that is gone
    made.outcome.waiting.extend([
        new_rows(52, 1, ["other", "", "8"]),
        new_rows(53, 3, ["", "", ""]),
        new_rows(51, 1, ["new", "", "8"]),
        Waiting::Removed {
            old_row: 29,
            cells: vec![],
        },
    ]);
    made.change(2, PRICE, "9.00");
    let listing = listed(&made);
    assert_eq!(
        read(&listing.page),
        [
            "Questions (3)",
            "12|n12|Price|p12|2026-05-14|Excel made a date of it",
            "12|n12|Stock|s12|31|waits for your answer",
            "12||Name|n12|tea|waits for your answer",
            "19|n19|Price|p19|2026-05-14|Excel made a date of it",
            "19|n19|Stock|s19|30|waits for your answer",
            "51||Price|–|#N/A|an Excel error",
            "51||new row|–|new, 8|waits for your answer",
            "52||new row|–|other, 8|waits for your answer",
            "53||new row|–|(empty)|waits for your answer",
            "54||new row|–|(empty)|waits for your answer",
            "55||new row|–|(empty)|waits for your answer",
            "30|n30|row removed|p30, s30|–|waits for your answer",
            "All other changes (1)",
            "2|n2|Price|p2|9.00|",
        ]
    );
    let first = [
        None,
        Some(0),
        Some(0),
        Some(0),
        Some(1),
        Some(1),
        Some(2),
        Some(2),
    ];
    assert_eq!(listing.opens[..8], first, "Enter opens the question");
    assert_eq!(listing.opens[8..], [None; 7]);
    assert_eq!(listing.page.list.as_ref().unwrap().selected, Some(1));
    assert_eq!(button(&listing.page), ("An&swer 3 questions", true));
    assert_eq!(writing(&listing.page), Some(("&Write 1 change", true)));
    let headline = unframed(&listing.page.headline);
    assert_eq!(headline, "shop.csv: 1 cell changed, 3 questions");
    assert!(!listing.is_plain);
}

/// Two questions in one row: what is clear beside them stands there once.
#[test]
fn what_waits_for_two_answers_stands_below_the_first_question() {
    let mut made = shop(9);
    let date = keep_or(3, "5", Choice::Form, "2026-05-14");
    made.ask(Kind::Date, Some(PRICE), vec![date]);
    let zeros = keep_or(3, "7", Choice::Form, "007");
    made.ask(Kind::Zeros, Some(STOCK), vec![zeros]);
    made.wait(3, NAME, "tea");
    assert_eq!(listed(&made).opens, [Some(0), Some(0), Some(1)]);
}

#[test]
fn what_is_in_the_file_already_does_not_wait() {
    let mut made = shop(50);
    let date = keep_or(12, "5", Choice::Form, "2026-05-14");
    made.ask(Kind::Date, Some(PRICE), vec![date]);
    made.wait(12, STOCK, "s12"); // written before: the CSV has it
    made.sources[39] = None; // an added row that was written before
    let written = ["n40", "p40", "s40"];
    made.outcome.waiting.push(new_rows(61, 1, written));
    let gone = Waiting::Removed {
        old_row: 39,
        cells: vec![],
    };
    made.outcome.waiting.push(gone);
    assert_eq!(read(&listed(&made).page).len(), 1, "only the question");

    // the same row once more is another one, and the file does not have it. And a copy of an old row is a new one
    made.outcome.waiting.push(new_rows(62, 1, written));
    let old = ["n5", "p5", "s5"];
    made.outcome.waiting.push(new_rows(63, 1, old));
    let lines = read(&listed(&made).page);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[1].starts_with("62||new row|"), "{lines:?}");
    assert!(lines[2].starts_with("63||new row|"), "{lines:?}");
}

/// `row`: its number in Excel. Only empty rows wait together.
fn new_rows(row: usize, count: usize, cells: [&str; 3]) -> Waiting {
    Waiting::Added(AddedRow {
        row: row - 1,
        cells: cells.map(str::to_owned).to_vec(),
        count,
        look: vec![],
        strange: vec![],
    })
}

#[test]
fn a_question_without_anything_clear_writes_nothing() {
    let mut made = shop(9);
    let options = [(Choice::Out, ""), (Choice::In, "")];
    let column = Item {
        row: None,
        old_row: None,
        ..item(1, None, "note (3)", &options)
    };
    made.added_columns = vec![(3, "note".into())];
    made.ask(Kind::Column, Some(Col::New(3)), vec![column]);
    let page = listed(&made).page;
    assert_eq!(read(&page), ["||note|–||a new column"]);
    assert_eq!(button(&page), ("An&swer 1 question", true));
    assert_eq!(writing(&page), None);
}

/// What a question about a whole row shows in the list.
#[test]
fn a_question_about_a_row_shows_the_row() {
    let row = |kind, item: Item| {
        let mut made = shop(9);
        made.ask(kind, None, vec![item]);
        read(&listed(&made).page).remove(0)
    };
    let choices = [(Choice::Out, ""), (Choice::New, "")];
    let new = |now: &str| item(12, None, now, &choices);
    let old = |now: &str| item(5, Some("n5,p5,s5"), now, &choices);
    for (kind, item, line) in [
        (
            Kind::ShiftedRow,
            old("p5,s5,"),
            "5|n5||n5,p5,s5|p5,s5,|its cells moved sideways",
        ),
        (
            Kind::EmptiedRow,
            old(",,"),
            "5|n5||n5,p5,s5|(empty)|the whole row is empty now",
        ),
        (
            Kind::BlankRow,
            new(",,"),
            "12||new row|–|(empty)|an empty new row",
        ),
        (
            Kind::TotalRow,
            new(",,99"),
            "12||new row|–|99|a row with a total",
        ),
    ] {
        assert_eq!(row(kind, item), line);
    }
}

#[test]
fn a_column_that_moved_alone_is_one_line() {
    let mut made = shop(80);
    let moved = |row: usize| keep_or(row, "", Choice::New, "1.00");
    made.ask(Kind::Alone, Some(PRICE), (2..=80).map(moved).collect());
    let page = listed(&made).page;
    let list = page.list.as_ref().unwrap();
    assert_eq!(list.rows.len(), 1);
    let cells = &list.rows[0].cells;
    assert_eq!(
        [&*cells[0].text, &cells[1].text, &cells[2].text],
        ["", "", "Price"]
    );
    assert!(cells[3].text.starts_with("p2, p3, p4") && cells[3].text.ends_with("..."));
    let whole = cells[3].whole.as_deref().unwrap();
    assert!(whole.ends_with(", ...") && whole.len() < 230, "{whole}");
    assert_eq!(cells[4].text, "1.00", "each value once");
    assert_eq!(unframed(&page.headline), "shop.csv: 1 question");
}

#[test]
fn a_change_that_was_taken_back_is_a_change() {
    let mut made = shop(50);
    made.change_back(3, PRICE, "0").look = vec![LookAt::Zero];
    // removed and written, and now the row is back
    let back = made.outcome.lines[3].source;
    made.sources[3] = None;
    made.since.added.push(3);
    let listing = listed(&made);
    let restored = "back to the first value";
    assert_eq!(back, Some(3));
    assert_eq!(
        read(&listing.page),
        [
            format!("3|n3|Price|p3|0|{restored}"),
            format!("4|n4|new row|–|p4, s4|{restored}")
        ]
    );
    assert!(listing.is_plain, "she has seen this value before");
    // with another price it is not the old row
    let mut change = made.changed[0].1.clone();
    change.old_row = 3;
    made.outcome.changed.push(change);
    assert_eq!(read(&listed(&made).page)[1], "4|n4|new row|–|p4, s4|");

    // the titles were removed, and her answer puts them on top again: the sheet does not have them
    let mut made = shop(9);
    made.change(3, PRICE, "1");
    made.sources[0] = None;
    made.outcome.lines[0].row = None;
    made.since.added.push(0);
    let titles = format!("1||new row|–|Name, Price, Stock|{restored}");
    assert_eq!(read(&listed(&made).page), [&titles, "3|n3|Price|p3|1|"]);
}

/// The CSV that was opened does not have this column, so there is nothing to go back to.
#[test]
fn a_change_in_a_column_that_was_added_is_an_ordinary_one() {
    let mut made = shop(9);
    made.columns[2] = ColName::New("Remark".into());
    made.added_columns = vec![(2, "Remark".into())];
    made.change_back(3, Col::New(2), "sold");
    assert_eq!(read(&listed(&made).page), ["3|n3|Remark|s3|sold"]);
}

#[test]
fn rows_and_columns_that_go_are_changes_too() {
    let mut made = shop(9);
    made.remove(7);
    // added in Excel and written before, and now it is gone: the sheet has no number for it
    made.sources[8] = None;
    made.since.removed.push(8);
    made.columns[2] = ColName::New("Remark".into());
    made.since.columns_out.push(ColName::New("Remark".into()));
    // the row below has its number now
    made.change(8, PRICE, "1").row = 6;
    let page = listed(&made).page;
    assert_eq!(
        read(&page),
        [
            "||Remark|s2, s3, s4, s5, s6, s7, s8, s9|–|goes out of the CSV again",
            "7|n8|Price|p8|1|",
            "7|n7|row removed|p7, s7|–|",
            "|n9|row removed|p9, s9|–|",
        ]
    );
    let headline = unframed(&page.headline);
    assert_eq!(
        headline,
        "shop.csv: 1 cell changed, 2 rows removed, 1 column removed"
    );
    assert_eq!(page.name, "columns");
    assert_eq!(button(&page), ("&Write 4 changes", true));

    // a column and a row of hers without anything in them
    let mut made = Made::new("shop.csv", "Name,Price,\nn2,p2,\n,,\n");
    (made.name, made.sources[2]) = (Some(0), None);
    made.columns[2] = ColName::New(String::new());
    made.since.columns_out.push(ColName::New(String::new()));
    made.since.removed.push(2);
    let lines = [
        "||(empty)|(empty)|–|goes out of the CSV again",
        "||row removed|(empty)|–|",
    ];
    assert_eq!(read(&listed(&made).page), lines);
}

#[test]
fn a_new_column_is_one_line() {
    let mut made = shop(9);
    made.add_column(3, "", &[(2, "b"), (3, "a"), (4, "b")]);
    made.add_column(4, "Note", &[]);
    let page = listed(&made).page;
    let lines = ["||D|–|b, a|new column", "||Note|–|(empty)|new column"];
    assert_eq!(read(&page), lines);
    assert_eq!(page.list.unwrap().rows[0].kind, RowKind::Summary);
}

/// This file has no titles, and its first row is empty. What is typed beside the empty row goes into the file, so the list has to say it.
#[test]
fn without_titles_a_new_column_begins_with_the_first_row() {
    let mut made = Made::new("rows.csv", ",\n1,2\n3,4\n5,6\n");
    assert_eq!((made.disk.titles, made.disk.head), (false, Some(0)));
    made.add_column(2, "", &[(1, "7"), (2, "8")]);
    assert_eq!(read(&listed(&made).page), ["|C|–|7, 8|new column"]);
    made.add(5, &["9", "10", "11"], &[]);
    let new = made.outcome.lines.last_mut().unwrap();
    new.origins = [Col::Old(0), Col::Old(1), Col::New(2)].into();
    let lines = ["|C|–|7, 8, 11|new column", "5|new row|–|9, 10, 11|"];
    assert_eq!(read(&listed(&made).page), lines);
}

/// An open question lets its row stand as it was opened. What would go back by that alone is not her work, and nothing may be written.
#[test]
fn what_goes_back_only_because_of_a_question_is_not_hers() {
    let mut made = shop(50);
    let date = keep_or(12, "5", Choice::Form, "2026-05-14");
    made.ask(Kind::Date, Some(PRICE), vec![date]);
    made.change_back(12, STOCK, "9"); // written before
    made.change(3, PRICE, "1");
    made.since.columns_out.push(ColName::New("Remark".into()));
    made.sources[49] = None;
    made.since.removed.extend([5, 49]);
    // it was removed and that is written, and now it would come back with its question
    made.since.added.push(11);
    made.since.takes_back = true;
    let listing = listed(&made);
    assert_eq!(
        read(&listing.page),
        [
            "Questions (1)",
            "12|n12|Price|p12|2026-05-14|Excel made a date of it",
            "All other changes (2)",
            "3|n3|Price|p3|1|",
            "6|n6|row removed|p6, s6|–|",
        ]
    );
    assert_eq!(listing.page.name, "back");
    assert_eq!(button(&listing.page), ("An&swer 1 question", true));
    assert_eq!(writing(&listing.page), Some(("&Write 2 changes", false)));
    assert!(said(&listing.page)[0].contains("Please answer first"));
    assert_eq!(listing.numbers.all(), 2);
    // without that rule all of it is hers
    made.since.takes_back = false;
    assert_eq!(listed(&made).numbers.all(), 6);

    // and it is never written without a click
    let mut made = shop(9);
    made.change(3, PRICE, "1");
    assert!(listed(&made).is_plain);
    made.since.takes_back = true;
    assert!(!listed(&made).is_plain);
}

#[test]
fn the_order_is_written_only_when_somebody_says_so() {
    let mut made = shop(9);
    made.outcome.moved = 5;
    made.outcome.moved_by = Some((1, false));
    made.outcome.lines.swap(2, 5);
    made.since.moves_rows = true;
    made.change(3, PRICE, "1");
    let line = |made: &Made| {
        let page = listed(made).page;
        assert_eq!(page.name, "sorted");
        let link = page.lines[1].link.as_ref().map(|(id, _)| *id);
        (said(&page)[1].clone(), link)
    };
    let order = Some(id::ORDER);
    let (words, link) = line(&made);
    assert!(
        words.starts_with("You sorted the list by Price."),
        "{words}"
    );
    assert_eq!(link, order);
    made.outcome.moved_by = None;
    let (words, link) = line(&made);
    assert!(
        words.starts_with("In Excel the rows are in a new order."),
        "{words}"
    );
    assert_eq!(link, order);
    made.order = RowOrder::Chosen;
    let both = "The rows are written in the new order. Keep the old order";
    assert_eq!(line(&made), (both.into(), order));
    // the file has a new order, and Excel another one: there is no way back but Undo
    made.order = RowOrder::InTheFile;
    let alone = "The rows are written in the new order.";
    assert_eq!(line(&made), (alone.into(), None));
    // the file has this order already: nothing to say
    made.sources.swap(2, 5);
    made.since.moves_rows = false;
    assert_eq!(listed(&made).page.lines.len(), 1);
}

#[test]
fn only_the_order_can_be_new() {
    let mut made = shop(9);
    made.outcome.moved = 5;
    made.outcome.lines.swap(2, 5);
    made.since.moves_rows = true;
    made.order = RowOrder::Chosen;
    let page = listed(&made).page;
    assert_eq!(unframed(&page.headline), "shop.csv: rows in a new order");
    assert_eq!(button(&page), ("&Write the new order", true));
    assert_eq!(page.list, None);
    assert!(
        page.small.iter().all(|line| line.link.is_none()),
        "nothing to copy"
    );
    // beside a change or a question it is only one line more
    made.change(3, PRICE, "1");
    let page = listed(&made).page;
    assert_eq!(unframed(&page.headline), "shop.csv: 1 cell changed");
    assert_eq!(button(&page), ("&Write 1 change", true));
    (made.changed, made.since.changed) = (vec![], vec![]);
    let date = keep_or(3, "5", Choice::Form, "2026-05-14");
    made.ask(Kind::Date, Some(PRICE), vec![date]);
    let page = listed(&made).page;
    assert_eq!(unframed(&page.headline), "shop.csv: 1 question");
    assert_eq!(button(&page), ("An&swer 1 question", true));
    assert_eq!(writing(&page), None);

    let mut made = shop(9);
    made.added_columns = vec![(3, "b".into()), (4, "a".into())];
    let two = ["a", "b"].map(|title| ColName::New(title.into()));
    made.columns.extend(two);
    let page = listed(&made).page;
    assert_eq!(unframed(&page.headline), "shop.csv: columns in a new order");
    assert_eq!(button(&page), ("&Write the new order", true));
}

#[test]
fn a_file_without_names_has_no_empty_column() {
    let mut made = shop(9);
    made.name = None;
    made.change(3, PRICE, "1");
    let list = listed(&made).page.list.unwrap();
    let titles: Vec<&str> = list.columns.iter().map(|column| &*column.title).collect();
    assert_eq!(titles, ["Row", "Column", "In the file", "New"]);
    made.change(4, PRICE, "0").look = vec![LookAt::Zero];
    let page = listed(&made).page;
    assert_eq!(read(&page)[1], "4|Price|p4|0|is 0 now");
}

/// The rows have numbers of their own, and beside them the names that people use.
#[test]
fn a_row_is_named_as_people_call_it() {
    let mut made = Made::new(
        "shop.csv",
        "No,Name,Price\n417,Olive,3.00\n418,,4.00\n419,Milk,5.00\n",
    );
    (made.name, made.called) = (Some(0), Some(1));
    made.change(2, Col::Old(2), "3.50");
    made.change(3, Col::Old(2), "4.50");
    let lines = read(&listed(&made).page);
    let expected = ["2|Olive|Price|3.00|3.50", "3|418|Price|4.00|4.50"];
    assert_eq!(lines, expected, "the second one has no name");
}

#[test]
fn a_search_looks_at_whole_cells_and_changes_no_number() {
    let mut made = shop(99);
    let long = format!("{}Olive", "x".repeat(70));
    for row in 2..=40 {
        made.change(row, PRICE, if row == 7 { &long } else { "9" });
    }
    made.change(41, STOCK, "0").look = vec![LookAt::Zero];
    let date = |row| keep_or(row, "5", Choice::Form, "2026-05-14");
    made.ask(Kind::Date, Some(STOCK), vec![date(50), date(60)]);
    let found = |search| {
        let set = Set {
            search,
            ..Set::default()
        };
        made_with(&made, EN, set)
    };
    assert_eq!(read(&found("").page).len(), 45);
    let olive = found(" oLIVE ");
    let lines = read(&olive.page);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], "All other changes (39)");
    assert_eq!(olive.opens, [None, None]);
    assert_eq!(read(&found("is 0").page)[0], "Look at these first (1)");
    let nothing = found("nothing like this").page.list.unwrap();
    assert!(
        nothing.rows.is_empty() && nothing.search.is_some(),
        "the box must stay"
    );
    assert_eq!(found("olive").copy, found("").copy);
    // Enter opens the question that stands there now, and not the one that stood there before
    assert_eq!(found("n60").opens, [None, Some(1)]);
}

#[test]
fn a_copied_list_is_a_table() {
    let mut made = shop(9);
    let long = "y".repeat(80);
    made.change(3, PRICE, "a\tb\r\nc\u{200f}");
    made.change(4, NAME, &long).look = vec![LookAt::Length];
    let copy = listed(&made).copy;
    let lines: Vec<&str> = copy.split("\r\n").collect();
    assert_eq!(lines[0], "Row\tName\tColumn\tIn the file\tNew\tNote");
    assert_eq!(lines[1], "Look at these first (1)");
    let whole = format!("4\t\tName\tn4\t{long}\tlonger or shorter than the others here");
    assert_eq!(lines[2], whole);
    assert_eq!(lines[4], "3\tn3\tPrice\tp3\ta→b⏎c<U+200F>\t");
    assert_eq!(lines[5..], [""]);
}

#[test]
fn notices_stand_below_the_list_and_warnings_above_it() {
    let mut made = shop(9);
    made.change(3, PRICE, "1");
    use Notice::*;
    made.outcome.notes = vec![
        Formulas(3),
        HiddenRows(1),
        OtherSheets(2),
        FirstQuotes(1),
        FirstBreaks(1),
        FirstLetters(1),
    ];
    made.outcome.warnings = vec![
        ManyRemoved(1200, 1500),
        MostChanged(9, 10),
        EqualRows(2),
        CopyDiffers("Sheet 2".into()),
    ];
    let listing = listed(&made);
    let (above, below) = (&listing.page.lines, &listing.page.small);
    assert_eq!((above.len(), below.len()), (5, 8));
    assert!(above[1..].iter().all(|line| line.tone == Tone::Warning));
    assert!(above[1].text.contains("1,200 of 1,500"), "{:?}", above[1]);
    assert!(above[4].text.contains("Sheet 2"));
    assert!(!listing.is_plain, "a warning is for a person");
    let is_copy = |line: Option<&nomangle_flow::page::Text>| {
        line.unwrap().link.as_ref().unwrap().0 == id::COPY
    };
    assert!(is_copy(below.last()));

    let set = Set {
        is_first: true,
        always: true,
        ..Set::default()
    };
    let page = made_with(&made, EN, set).page;
    assert!(page.small[7].text.contains("column widths") && is_copy(page.small.last()));
    assert!(page.tick.unwrap().on);
}

#[test]
fn nothing_can_be_written_while_there_is_no_new_file() {
    let mut made = shop(9);
    made.change(3, PRICE, "1");
    made.outcome.csv = None;
    assert!(!button(&listed(&made).page).1);
}

/// It would be a mistake in the program. Then nobody may be able to write what the window does not show.
#[test]
fn nothing_can_be_written_that_has_no_line() {
    let whole = || {
        let mut made = shop(9);
        made.change(3, PRICE, "1");
        made.add(10, &["n10", "1", "2"], &[]);
        made.remove(5);
        made
    };
    assert!(button(&listed(&whole()).page).1);
    let breaks: [fn(&mut Made); 3] = [
        |made| drop(made.changed.pop()),
        |made| made.since.added.push(99),
        |made| made.since.removed.push(99),
    ];
    for one in breaks {
        let mut made = whole();
        one(&mut made);
        let listing = listed(&made);
        assert!(!button(&listing.page).1);
        assert!(!listing.is_plain);
    }
}
