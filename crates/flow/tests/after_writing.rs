//! The save after a writing, in words. Now the CSV on the disk is not the one that the workbook was made from, and everything that the
//! window says is about the one on the disk. The 584 saves of file 17 are in `second_save.rs`; here stands one short story for each rule.

mod checks;
mod fake;
mod office;
mod real;
mod window;
mod work;

use nomangle_flow::page::id;
use nomangle_flow::session::Act;
use nomangle_flow::texts::unframed;
use serde_json::{Value, json};

use fake::Pc;
use office::{Office, SHOP, pc_with, price};
use real::common; // `real::excel` looks for it here
use window::Window;
use work::{CSV, WORKBOOK, files_of, folder_of};

/// Olive oil costs 3.50, and that is written.
fn shop_with_a_written_price() -> Office {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, price("3.5"))]);
    office.writes();
    assert_eq!(office.text(CSV), dearer());
    office
}

fn dearer() -> String {
    SHOP.replace("3.00", "3.50")
}

/// Sorted by the name: milk, oil, bread.
fn sorted() -> Vec<Value> {
    [1, 3, 2, 4].map(|row| json!(row)).into()
}

const SORTED: &str =
    "no,name,price\r\n0418,Oat milk,4.00\r\n0417,Olive oil,3.00\r\n0419,Rye bread,5.00\r\n";

/// The next morning. She opens the CSV again and goes on with the old workbook, when she is asked.
fn next_morning(pc: &Pc) -> Office {
    pc.switch_on();
    pc.clock("2026-12-27T08:00:00");
    let mut window = Window::open(pc.start(), CSV, None);
    if window.page.name == "again" {
        window.press(id::ANSWER);
    }
    Office::of(pc, CSV, window)
}

/// The date that Excel makes of 3.5 in some countries.
fn a_date() -> Value {
    json!(["n", "46145", "date"])
}

// ---- what stands in the CSV now

#[test]
fn keep_means_what_stands_in_the_csv_now() {
    let mut office = shop_with_a_written_price();
    office.types(&[(2, 3, a_date())]);
    assert_eq!(
        office.name(),
        "back",
        "without an answer 3.00 would stand there"
    );
    assert!(!office.window.has(id::MAIN));
    let first = "A value that you have already written is not clear any more. Please answer first: otherwise the CSV would get the value from before.";
    assert_eq!(office.window.lines(), [first]);

    office.window.press(id::DECIDE);
    let answers = &office.window.page.answers;
    assert_eq!(unframed(&answers[0].text), "Keep 3.50");
    assert_eq!(office.window.page.main, Some(id::ANSWER));
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "same");
    assert_eq!(office.text(CSV), dearer());
}

/// The other way: an open question about another row takes nothing back, so what is clear may be written.
#[test]
fn a_question_about_something_else_does_not_stop_the_writing() {
    let mut office = shop_with_a_written_price();
    office.types(&[(2, 3, price("3.5")), (3, 3, a_date()), (4, 3, price("6"))]);
    assert_eq!(office.name(), "unclear");
    office.writes();
    assert_eq!(office.text(CSV), dearer().replace("5.00", "6.00"));
    assert!(office.says("Questions still open: 1."));
}

/// A new row is written, and then one value in it is not clear any more. The row would go out of the CSV without a word.
#[test]
fn a_written_row_does_not_go_out_because_of_a_question() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let row = |price: Value| json!([null, {"1": ["s", "0420"], "2": ["s", "Salt"], "3": price}]);
    let sheet = |price: Value| [json!(1), json!(2), json!(3), json!(4), row(price)];
    office.makes(&sheet(price("1.5")));
    office.writes();
    let with_salt = format!("{SHOP}0420,Salt,1.50\r\n");
    assert_eq!(office.text(CSV), with_salt);

    office.makes(&sheet(a_date()));
    assert_eq!(office.name(), "back");
    assert!(!office.window.has(id::MAIN));
    office.window.press(id::HARMLESS);
    office.makes(&sheet(price("1.75")));
    // nobody can know a row again that was added in Excel, except by what stands in it
    let list = [
        "5 | Salt | new row | – | 0420, 1.75",
        " | Salt | row removed | 0420, 1.50 | –",
    ];
    assert_eq!(office.list(), list);
    office.writes();
    assert_eq!(office.text(CSV), with_salt.replace("1.50", "1.75"));
}

/// What goes is what stands in the file now. The name that the opened CSV had stands nowhere any more.
#[test]
fn a_removed_row_has_the_name_that_she_gave_it() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let renamed = json!([3, {"2": ["s", "Soy milk"]}]);
    office.makes(&[json!(1), json!(2), renamed, json!(4)]);
    office.writes();
    office.makes(&[json!(1), json!(2), json!(4)]);
    let list = ["3 | Soy milk | row removed | 0418, 4.00 | –"];
    assert_eq!(office.list(), list);

    // as long as it has no name in the file, it is the one that was opened
    let nameless = json!([3, {"2": null}]);
    office.makes(&[json!(1), json!(2), nameless, json!(4)]);
    office.writes();
    office.makes(&[json!(1), json!(2), json!(4)]);
    assert_eq!(
        office.list(),
        ["3 | Oat milk | row removed | 0418, 4.00 | –"]
    );
}

/// Two new columns with the same title. The second one goes out again, and not the first.
#[test]
fn two_new_columns_with_one_title_are_told_apart() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let with = |columns: &[(&str, &str)]| -> Vec<Value> {
        let rows = (1..=4).map(|row| {
            let cells = columns.iter().map(|(place, value)| {
                let text = if row == 1 { "note" } else { value };
                ((*place).to_owned(), json!(["s", text]))
            });
            json!([row, cells.collect::<serde_json::Map<_, _>>()])
        });
        rows.collect()
    };
    office.makes(&with(&[("4", "one"), ("5", "two")]));
    assert_eq!(office.name(), "unclear");
    let both_go_in = |office: &mut Office| {
        office.window.press(id::DECIDE);
        for letter in ["D", "E"] {
            let head = format!("There is a new column: {letter}");
            assert_eq!(office.window.headline(), head);
            office.window.press(id::ANSWER + 1);
        }
    };
    both_go_in(&mut office);
    office.writes();
    let both = "no,name,price,note,note\r\n0417,Olive oil,3.00,one,two\r\n\
        0418,Oat milk,4.00,one,two\r\n0419,Rye bread,5.00,one,two\r\n";
    assert_eq!(office.text(CSV), both);

    // nobody can say which of the two an answer was for, so it does not count for the next save. And without one, both would go out of the file
    office.makes(&with(&[("4", "one"), ("5", "three")]));
    assert_eq!(office.name(), "back");
    assert!(!office.window.has(id::MAIN));
    both_go_in(&mut office);
    let list = [
        "2 | Olive oil | E | two | three",
        "3 | Oat milk | E | two | three",
        "4 | Rye bread | E | two | three",
    ];
    assert_eq!(office.list(), list);
    office.writes();
    assert_eq!(office.text(CSV), both.replace("two", "three"));
}

// ---- answers

/// She has said once that this column goes into the CSV. Nobody asks her twice: not after the next save, and not tomorrow.
#[test]
fn an_answer_counts_for_every_later_save() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let kept = [(2, 3, a_date())];
    office.types(&kept);
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "same");

    office.types(&[kept[0].clone(), (4, 3, price("6"))]);
    assert_eq!(office.name(), "changed-3", "{:?}", office.list());
    assert_eq!(office.list(), ["4 | Rye bread | price | 5.00 | 6.00"]);
    office.window.close();
    office.closes_excel();
    office.window.press(id::HARMLESS);
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));

    let office = next_morning(&office.pc);
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.list(), ["4 | Rye bread | price | 5.00 | 6.00"]);
}

/// The same place, another value: that is another question.
#[test]
fn an_answer_does_not_count_for_another_value() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, a_date())]);
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "same");
    office.types(&[(2, 3, json!(["n", "46146", "date"]))]);
    assert_eq!(office.name(), "unclear");
}

/// In between she has typed a price there. So the old answer is of no use any more: this time the same date can be right.
#[test]
fn an_answer_goes_with_its_question() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, a_date())]);
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "same");
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.name(), "changed-3");
    office.types(&[(2, 3, a_date())]);
    assert_eq!(office.name(), "unclear");
}

/// The values of a new column all wait for an answer, and the rest is written: so the file has an empty column now. Our note about her answers gets lost, she is
/// asked about the column once more, and this time it shall stay out. The list says that, although not one value goes with it.
#[test]
fn an_empty_new_column_does_not_go_out_in_silence() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let cells = [
        (1, 4, json!(["s", "day"])),
        (2, 4, a_date()),
        (3, 4, a_date()),
        (4, 3, price("6")),
    ];
    office.types(&cells);
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER + 1);
    office.window.press(id::HARMLESS);
    office.writes();
    let with_the_column = "no,name,price,day\r\n0417,Olive oil,3.00,\r\n\
        0418,Oat milk,4.00,\r\n0419,Rye bread,6.00,\r\n";
    assert_eq!(office.text(CSV), with_the_column);

    office.pc.delete(folder_of(CSV).join("answers.json"));
    office.types(&cells);
    assert_eq!(office.name(), "back");
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER);
    let headline = "products.csv: 1 column removed";
    assert_eq!(office.window.headline(), headline);
    assert_eq!(office.text(CSV), with_the_column);
    office.writes();
    assert_eq!(office.text(CSV), SHOP.replace("5.00", "6.00"));
}

// ---- whose CSV is it?

/// A row is removed and written. Then she begins anew from the CSV, and brings back the very first version. Nobody knows any more which of its rows is which
/// one in this workbook, so nothing is written over it.
#[test]
fn a_csv_whose_rows_nobody_knows_is_not_written_over() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.makes(&[json!(1), json!(3), json!(4)]);
    assert_eq!(office.list().len(), 1);
    office.writes();
    let without_oil = SHOP.replace("0417,Olive oil,3.00\r\n", "");
    assert_eq!(office.text(CSV), without_oil);
    office.closes_excel();
    assert_eq!(office.window.end, Some(0));

    let mut office = next_morning(&office.pc);
    assert_eq!(office.opened, without_oil.as_bytes(), "a new workbook");
    office.types(&[(2, 3, price("4.5"))]);
    office.writes();
    office.window.press(id::UNDO);
    let oldest = office.window.page.choices.len() - 1;
    office.window.choose(oldest);
    office.writes();
    assert_eq!((office.name(), office.text(CSV)), ("undone", SHOP.into()));

    office.types(&[(2, 3, price("4.5"))]);
    assert_eq!(office.name(), "conflict");
    assert_eq!(office.text(CSV), SHOP);
    // her work goes into a second file, and the first one stays
    office.window.press(id::ANSWER);
    let second = "C:/Users/Sara/Documents/products (my changes).csv";
    assert_eq!(office.text(second), without_oil.replace("4.00", "4.50"));
    assert_eq!(office.text(CSV), SHOP);
}

/// Our note about the rows is damaged, or it speaks of rows that are not there. The CSV is ours, but which of its rows is which?
#[test]
fn without_the_note_about_the_rows_nothing_is_written() {
    let changed = |note: &str, change: fn(&mut Value)| {
        let mut note: Value = serde_json::from_str(note).unwrap();
        change(&mut note);
        note.to_string()
    };
    let damages: [&dyn Fn(&str) -> String; 4] = [
        &|note| note[..note.len() / 2].to_owned(),
        &|note| {
            changed(note, |note| {
                assert!(note["lines"].is_array());
                note["lines"] = json!([[0, 4_000_000_000_u64]]);
            })
        },
        // a column is missing in the note
        &|note| {
            changed(note, |note| {
                note["columns"].as_array_mut().unwrap().pop().unwrap();
            })
        },
        // an older program has written it, and by its rules the numbers can mean something else
        &|note| {
            changed(note, |note| {
                assert!(note["rules"].is_number());
                note["rules"] = json!(0);
            })
        },
    ];
    for damage in damages {
        let mut office = shop_with_a_written_price();
        let notes = files_of(&office.pc, CSV).into_iter();
        let notes: Vec<String> = notes.filter(|name| name.starts_with("rows-")).collect();
        assert!(!notes.is_empty());
        for name in notes {
            let path = folder_of(CSV).join(name);
            let note = damage(&office.text(&path));
            office.pc.write(path, note);
        }
        office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
        assert_eq!(office.name(), "conflict");
        assert_eq!(office.text(CSV), dearer());
    }
}

/// Undo changes the CSV and not the workbook. So the next save shows all of it once more, and she can write it again.
#[test]
fn after_undo_the_next_save_shows_everything_again() {
    let mut office = shop_with_a_written_price();
    office.window.press(id::UNDO);
    office.writes();
    assert_eq!((office.name(), office.text(CSV)), ("undone", SHOP.into()));
    assert_eq!(
        office.window.acts,
        [],
        "the next step is in our window or in Excel"
    );
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.list(), ["2 | Olive oil | price | 3.00 | 3.50"]);
    office.writes();
    assert_eq!(office.text(CSV), dearer());

    // the same when she closes Excel and comes back tomorrow
    office.window.press(id::UNDO);
    office.writes();
    office.closes_excel();
    assert_eq!(office.name(), "changed-3");
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "close-unwritten");
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));
    let office = next_morning(&office.pc);
    assert_eq!(office.list(), ["2 | Olive oil | price | 3.00 | 3.50"]);
}

/// Undo of Undo, and so on. A version that stands in the CSV already is not offered.
#[test]
fn every_undo_can_be_undone() {
    let mut office = shop_with_a_written_price();
    let rounds = [(1, SHOP.to_owned()), (1, dearer()), (2, SHOP.to_owned())];
    for (versions, csv) in rounds {
        office.window.press(id::UNDO);
        assert_eq!(office.window.page.choices.len(), versions);
        office.writes();
        assert_eq!((office.name(), office.text(CSV)), ("undone", csv));
    }
}

// ---- the order of the rows

/// Sorting changes nothing in the file, and the window says so also when nothing else is new.
#[test]
fn sorting_is_no_change_until_she_wants_it() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.makes(&sorted());
    assert_eq!(office.name(), "same");
    let keeps =
        "You sorted the list by name. The file keeps its old order. Write the new order too";
    assert!(office.says(keeps), "{:?}", office.window.lines());

    office.window.press(id::ORDER);
    assert_eq!(office.name(), "sorted");
    assert_eq!(office.window.rows().len(), 0, "no value is another one");
    assert!(office.says("The rows are written in the new order. Keep the old order"));
    office.window.press(id::ORDER);
    assert_eq!(office.name(), "same", "she has thought again");
    assert!(office.says(keeps));

    office.window.press(id::ORDER);
    office.writes();
    assert_eq!(office.text(CSV), SORTED);
    assert_eq!(office.name(), "written");
}

/// She has sorted and saved, and looks for an answer. From then on she knows how it is, and the window stays where it is.
#[test]
fn the_window_comes_once_to_say_that_the_file_keeps_its_order() {
    let quiet: [Act; 0] = [];
    let backwards = [1, 4, 3, 2].map(|row| json!(row));
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.makes(&sorted());
    assert_eq!(office.name(), "same");
    assert_eq!(office.window.acts, [Act::Appear]);
    office.makes(&backwards);
    assert_eq!(office.name(), "same");
    assert_eq!(office.window.acts, quiet);

    let mut office = Office::open(&pc_with(SHOP), CSV);
    let dearer_bread = json!([4, {"3": price("6")}]);
    office.makes(&[json!(1), json!(3), json!(2), dearer_bread.clone()]);
    office.writes();
    office.makes(&[json!(1), json!(2), dearer_bread, json!(3)]);
    assert_eq!(office.name(), "same");
    assert_eq!(office.window.acts, quiet, "the list has said it before");
}

#[test]
fn with_the_old_order_only_the_price_is_new() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let dearer_bread = json!([4, {"3": price("6")}]);
    office.makes(&[json!(1), json!(3), json!(2), dearer_bread]);
    assert_eq!(office.name(), "sorted");
    let marked = |office: &Office| office.window.page.list.clone().unwrap().selected;
    office.window.select(0);
    office.window.press(id::COPY);
    assert_eq!(marked(&office), Some(0));
    office.window.press(id::ORDER);
    assert_eq!(marked(&office), None, "that is another list");
    office.window.press(id::ORDER);
    office.writes();
    assert_eq!(office.text(CSV), SHOP.replace("5.00", "6.00"));
}

/// She asks for the new order and then answers a question. The second click does not take back the first one.
#[test]
fn an_answer_leaves_the_order_as_she_wants_it() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let bread = json!([4, {"3": a_date()}]);
    office.makes(&[json!(1), json!(3), json!(2), bread]);
    office.window.press(id::ORDER);
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "sorted");
    assert!(office.says("The rows are written in the new order."));
    office.writes();
    assert_eq!(office.text(CSV), SORTED);
}

/// Nobody remembers for her which order she wanted. It stands in the file, and there it is read.
#[test]
fn the_order_is_the_one_of_the_file() {
    let with_bread_for = |number: &str| {
        let bread = json!([4, {"3": price(number)}]);
        [json!(1), json!(3), json!(2), bread]
    };
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.makes(&sorted());
    office.window.press(id::ORDER);
    office.writes();
    assert_eq!(office.text(CSV), SORTED);
    office.makes(&with_bread_for("6"));
    office.closes_excel();
    office.window.press(id::HARMLESS);
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));

    // she goes on, and one line of the file becomes another one
    let mut office = next_morning(&office.pc);
    assert_eq!(office.list(), ["4 | Rye bread | price | 5.00 | 6.00"]);
    let calm = "Nothing is written yet. Everything else in the file stays exactly as it is.";
    assert_eq!(office.window.lines(), [calm], "the order is no news");
    office.writes();
    assert_eq!(office.text(CSV), SORTED.replace("5.00", "6.00"));

    // now with Undo in between: the old order stands in the file again, and with it the link
    office.window.press(id::UNDO);
    let oldest = office.window.page.choices.len() - 1;
    office.window.choose(oldest);
    office.writes();
    assert_eq!(office.text(CSV), SHOP);
    office.closes_excel();
    office.window.press(id::HARMLESS);
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));
    let mut office = next_morning(&office.pc);
    assert!(office.window.has(id::ORDER), "{:?}", office.window.lines());
    office.writes();
    assert_eq!(office.text(CSV), SHOP.replace("5.00", "6.00"));
}

/// The new order was written, and the next workbook is made from that file. For it this order is the old one.
#[test]
fn a_new_workbook_begins_with_the_order_of_the_file() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.makes(&sorted());
    office.window.press(id::ORDER);
    office.writes();
    office.closes_excel();
    assert_eq!(office.window.end, Some(0));
    let mut office = next_morning(&office.pc);
    assert_eq!(office.opened, SORTED.as_bytes());
    office.types(&[]);
    assert_eq!(office.name(), "same");
    assert!(!office.window.has(id::ORDER));
    office.makes(&[json!(1), json!(3), json!(2), json!(4)]);
    assert!(office.window.has(id::ORDER));
}

// ---- a row that was added in Excel, and its place

const INVOICES: &str = "invoice,what,amount\r\n1001,Pen,2.50\r\n1001,Paper,4.00\r\n1002,Tea,3.00\r\n1002,Cup,6.50\r\n1003,Lamp,12.00\r\n";

fn ruler() -> Value {
    json!([null, {"1": ["n", "1001", "", 0], "2": ["s", "Ruler"], "3": price("1.75")}])
}

fn with_the_ruler() -> String {
    INVOICES.replace("4.00\r\n", "4.00\r\n1001,Ruler,1.75\r\n")
}

/// The line belongs to the invoice above it. It stays there when lines of another invoice change places, and also when the whole list is sorted.
#[test]
fn a_written_row_keeps_its_place_whatever_moves() {
    let tea = || json!([4, {"3": price("3.2")}]);
    let sorted = [
        json!(1),
        ruler(),
        json!(2),
        tea(),
        json!(3),
        json!(5),
        json!(6),
    ];
    let swapped = [
        json!(1),
        json!(2),
        json!(3),
        ruler(),
        json!(5),
        tea(),
        json!(6),
    ];
    for later in [swapped, sorted] {
        let mut office = Office::open(&pc_with(INVOICES), CSV);
        office.makes(&[
            json!(1),
            json!(2),
            json!(3),
            ruler(),
            json!(4),
            json!(5),
            json!(6),
        ]);
        office.writes();
        assert_eq!(office.text(CSV), with_the_ruler());
        office.makes(&later);
        assert_eq!(office.list().len(), 1, "{:?}", office.list());
        assert!(office.window.has(id::ORDER), "{:?}", office.window.lines());
        office.window.tick();
        office.writes();
        assert_eq!(office.text(CSV), with_the_ruler().replace("3.00", "3.20"));
    }
}

/// The same in one save: nothing of the invoice is in the file yet but the lines above.
#[test]
fn a_new_row_goes_below_the_row_above_it() {
    let mut office = Office::open(&pc_with(INVOICES), CSV);
    office.makes(&[
        json!(1),
        json!(2),
        json!(3),
        ruler(),
        json!(5),
        json!(4),
        json!(6),
    ]);
    assert_eq!(office.list(), ["4 | Ruler | new row | – | 1001, 1.75"]);
    office.writes();
    assert_eq!(office.text(CSV), with_the_ruler());
}

/// In a sorted sheet the row above can be any other one. So the new row goes to the end, and its line says it.
#[test]
fn a_new_row_in_a_sorted_sheet_goes_to_the_end_and_the_list_says_it() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let salt = json!([null, {"1": ["s", "0420"], "2": ["s", "Salt"], "3": price("1.5")}]);
    let by_name = |row: Value| [json!(1), json!(4), json!(3), json!(2), row];
    office.makes(&by_name(salt.clone()));
    let line = "5 | Salt | new row | – | 0420, 1.50 | at the end of the file";
    assert_eq!(office.list(), [line]);
    office.writes();
    let with_salt = format!("{SHOP}0420,Salt,1.50\r\n");
    assert_eq!(office.text(CSV), with_salt);
    // in the order of Excel its place is the one that she sees
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.makes(&by_name(salt));
    office.window.press(id::ORDER);
    assert_eq!(office.list(), ["5 | Salt | new row | – | 0420, 1.50"]);
}

/// Two rows were added and written, and then only these two change places. There is nothing to write and nothing to report, and she can still have the new order.
#[test]
fn rows_that_were_added_can_change_places() {
    let row =
        |no: &str, name: &str| json!([null, {"1": ["s", no], "2": ["s", name], "3": price("1.5")}]);
    let (salt, tea) = (|| row("0420", "Salt"), || row("0421", "Tea"));
    let sheet =
        |two: [Value; 2]| -> Vec<Value> { (1..=4).map(|row| json!(row)).chain(two).collect() };
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.makes(&sheet([salt(), tea()]));
    office.writes();
    let both = format!("{SHOP}0420,Salt,1.50\r\n0421,Tea,1.50\r\n");
    assert_eq!(office.text(CSV), both);

    office.makes(&sheet([tea(), salt()]));
    assert_eq!(office.name(), "same", "{:?}", office.window.lines());
    assert!(office.says("In Excel the rows are in a new order. The file keeps its old order."));
    office.window.press(id::ORDER);
    assert_eq!(
        office.window.headline(),
        "products.csv: rows in a new order"
    );
    office.writes();
    let turned = format!("{SHOP}0421,Tea,1.50\r\n0420,Salt,1.50\r\n");
    assert_eq!(office.text(CSV), turned);
    office.makes(&sheet([tea(), salt()]));
    assert_eq!(office.name(), "same");
    assert!(!office.window.has(id::ORDER));
}

/// She has once written the order of Excel, so the file follows it from then on. With "Always write" that is still nothing for a writing without a look.
#[test]
fn a_new_order_is_never_written_by_itself() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.makes(&sorted());
    office.window.press(id::ORDER);
    office.writes();
    assert_eq!(office.text(CSV), SORTED);
    let bread = json!([4, {"3": price("6")}]);
    office.makes(&[json!(1), json!(3), json!(2), bread.clone()]);
    office.window.tick();
    office.writes();
    office.makes(&[json!(1), bread, json!(2), json!(3)]);
    assert_eq!(
        office.window.headline(),
        "products.csv: rows in a new order"
    );
    assert_eq!(office.text(CSV), SORTED.replace("5.00", "6.00"));
}

// ---- going on

/// Everything that is new stands in the list as soon as the window is there, but it is never written by itself: also with the box ticked.
#[test]
fn going_on_shows_and_does_not_write() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, price("3.5"))]);
    office.window.tick();
    office.window.press(id::HARMLESS);
    office.closes_excel();
    office.window.press(id::HARMLESS);
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));

    let mut office = next_morning(&office.pc);
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.window.is_ticked(), Some(true));
    assert_eq!(office.text(CSV), SHOP);
    office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
    let both = dearer().replace("5.00", "6.00");
    assert_eq!((office.name(), office.text(CSV)), ("written", both));
}

/// The box is ticked, and she has saved something when our window was not there any more. Nobody has seen that yet.
#[test]
fn what_was_saved_without_us_is_shown_first() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, price("3.5"))]);
    office.window.tick();
    office.writes();
    office.closes_early();
    let both = [(2, 3, price("3.5")), (4, 3, price("6"))];
    office.saves_unheard(&office::typed(&office.table(), &both));
    office.pc.close(&office.workbook);

    let office = next_morning(&office.pc);
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.window.is_ticked(), Some(true));
    assert_eq!(office.text(CSV), dearer());
}

/// The box is ticked, and she saves the same thing once more after "Not now".
#[test]
fn saving_the_same_again_is_no_yes() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let workbook = office::typed(&office.table(), &[(2, 3, price("3.5"))]);
    office.saves(workbook.clone());
    office.window.tick();
    office.window.press(id::HARMLESS);
    office.saves(workbook);
    assert_eq!(
        (office.name(), office.text(CSV)),
        ("changed-3", SHOP.into())
    );
}

/// Our program was ended behind the writing, before it could note anything else. The CSV is right, and nothing is new.
#[test]
fn a_writing_that_was_cut_off_is_finished_by_the_next_start() {
    let pc = pc_with(SHOP);
    pc.run(|world| {
        let mut office = Office::of(&pc, CSV, Window::open(world, CSV, None));
        office.types(&[(2, 3, price("3.5"))]);
        pc.at("swap products.csv", fake::Break::After);
        office.writes();
    });
    assert_eq!(pc.read(CSV).unwrap(), dearer().as_bytes());
    let mut office = next_morning(&pc);
    let workbook = pc.read(WORKBOOK).unwrap();
    office.saves(workbook);
    assert_eq!(office.name(), "same", "{:?}", office.list());
    assert!(!office.window.acts.contains(&Act::Appear));
}
