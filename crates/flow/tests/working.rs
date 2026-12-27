//! The window beside Excel, from the first save to the end, played with the real engine.

mod checks;
mod fake;
mod office;
mod real;
mod window;
mod work;

use nomangle_flow::page::id;
use nomangle_flow::session::{Act, Event};
use nomangle_flow::world::Trouble;
use serde_json::json;

use fake::{Break, EXCEL, HOME, Hold};
use office::{Office, SHOP, pc_with, price, typed};
use real::common;
use window::Window;
use work::{CHANGED_OUTSIDE, CSV, WORKBOOK, folder_of};

fn shop() -> Office {
    Office::open(&pc_with(SHOP), CSV)
}

/// Olive oil costs 3.50 now, and the list says so.
fn shop_with_a_new_price() -> Office {
    let mut office = shop();
    office.types(&[(2, 3, price("3.5"))]);
    office
}

const DEARER: &str = "2 | Olive oil | price | 3.00 | 3.50";

// ---- a save

#[test]
fn a_save_without_a_change_says_only_that() {
    let mut office = shop();
    office.types(&[]);
    assert_eq!(office.name(), "same");
    assert_eq!(office.window.acts, [], "for this the window does not come");
    assert_eq!(office.log(), ["opened rows=4 columns=3", "nothing"]);
    office.window.press(id::MINIMISE);
    assert_eq!(office.window.acts, [Act::Minimise]);
}

#[test]
fn a_save_shows_what_is_new_and_writes_nothing() {
    let mut office = shop_with_a_new_price();
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.window.acts, [Act::Appear]);
    assert_eq!(office.list(), [DEARER]);
    assert_eq!(
        office.log().last().unwrap(),
        "changes changed=1 added=0 removed=0 unclear=0"
    );
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "waiting");
    assert_eq!(office.window.acts, [Act::BackToExcel]);
    assert_eq!(office.text(CSV), SHOP);
}

#[test]
fn a_click_on_write_writes_exactly_the_list() {
    let mut office = shop_with_a_new_price();
    office.writes();
    assert_eq!(office.text(CSV), SHOP.replace("3.00", "3.50"));
    assert_eq!(office.name(), "written");
    assert_eq!(office.window.acts, [Act::BackToExcel]);
    assert!(office.says("You can go on in Excel."));
    assert_eq!(office.log().last().unwrap(), "written");
    assert_eq!(
        office.window.is_ticked(),
        None,
        "she has pressed the button herself"
    );

    office.window.press(id::SHOW_IN_FOLDER);
    assert_eq!(office.window.acts, [Act::ShowInFolder(CSV.into())]);
    office.closes_excel();
    assert_eq!(office.window.end, Some(0));
    assert!(
        office.pc.read(WORKBOOK).is_some(),
        "it was saved, so it is kept until the next start"
    );
}

/// The list is always about the file as it stands on the disk now, and not about the one of this morning.
#[test]
fn after_a_writing_only_what_is_new_since_then_is_shown() {
    let mut office = shop_with_a_new_price();
    office.writes();
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.name(), "same", "that stands in the file already");
    office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
    assert_eq!(office.list(), ["4 | Rye bread | price | 5.00 | 6.00"]);
    office.window.press(id::HARMLESS);
    office.types(&[]);
    assert_eq!(
        office.list(),
        ["2 | Olive oil | price | 3.50 | 3.00 | back to the first value"]
    );
    office.writes();
    assert_eq!(office.text(CSV), SHOP);
}

/// "A click belongs to what the person has seen." The list was made anew while her finger went down.
#[test]
fn a_click_for_an_older_list_does_nothing() {
    let mut office = shop_with_a_new_price();
    let seen = office.window.page.turn;
    office.types(&[(2, 3, price("9.99"))]);
    office.window.on(Event::Press(seen, id::MAIN));
    assert_eq!(office.text(CSV), SHOP);
    assert_eq!(
        office.list(),
        ["2 | Olive oil | price | 3.00 | 9.99"],
        "the new list stands there"
    );
    office.writes();
    assert_eq!(office.text(CSV), SHOP.replace("3.00", "9.99"));
}

/// She presses "Write" twice. The second click falls on the next page, and there this number is no button any more.
#[test]
fn two_clicks_at_once_write_once() {
    let mut office = shop_with_a_new_price();
    let seen = office.window.page.turn;
    office.window.on(Event::Press(seen, id::MAIN));
    office.window.on(Event::Press(seen, id::MAIN));
    let written = office
        .log()
        .iter()
        .filter(|line| *line == "written")
        .count();
    assert_eq!((office.name(), written), ("written", 1));
}

/// Every button that writes and every answer has a number that takes nothing in the first half second of a page: `MAIN`, or one from `ANSWER` on. The window
/// looks at nothing else, so no other number may ever write.
#[test]
fn only_the_numbers_that_wait_can_write() {
    let mut office = shop_with_a_new_price();
    for id in office.window.controls() {
        if id == id::MAIN {
            continue;
        }
        let mut other = shop_with_a_new_price();
        other.window.press(id);
        assert_eq!(other.text(CSV), SHOP, "{id} in the list");
    }
    office.writes();
    for id in office.window.controls() {
        let mut other = shop_with_a_new_price();
        other.writes();
        let written = other.text(CSV);
        other.window.press(id);
        assert_eq!(other.text(CSV), written, "{id} in the window behind it");
    }
}

// ---- a save that cannot be compared

#[test]
fn half_a_file_is_not_compared_with_anything() {
    let mut office = shop();
    let workbook = typed(&office.table(), &[(2, 3, price("3.5"))]);
    office.saves(workbook[..workbook.len() / 2].into());
    assert_eq!(office.name(), "cannot-locked");
    assert_eq!(office.window.acts, [Act::Appear]);
    assert!(office.says("Excel did not finish saving. Save again in Excel."));
    assert_eq!(office.text(CSV), SHOP);
    // Excel has finished in the meantime
    office.saves_unheard(&workbook);
    office.window.press(id::MAIN);
    assert_eq!(office.list(), [DEARER]);
}

#[test]
fn a_column_is_never_removed() {
    let mut office = shop();
    let table = office.table();
    let sheet: Vec<_> = (1..=4).map(|row| json!(row)).collect();
    let without_prices = real::excel::after_work(&table, &sheet, &[Some(0), Some(1), None]);
    office.saves(without_prices);
    assert!(office.says("The column price is missing. NoMangle never removes a column."));
    assert!(office.says("The CSV was not touched, and your work is still in the Excel file."));
    assert!(!office.window.has(id::MAIN), "trying again changes nothing");
    assert_eq!(office.log().last().unwrap(), "stopped why=column-deleted");
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "waiting");
    assert_eq!(office.window.acts, [Act::BackToExcel]);
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.list(), [DEARER]);
}

/// She has given the workbook a password, or has saved it in the old format of Excel: both begin with the same signs. The CSV waits for the next save.
#[test]
fn a_workbook_with_a_password_is_not_read() {
    let mut office = shop();
    office.saves(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1 and more".into());
    let why = "The Excel file has a password now, or it was saved in another format than .xlsx.";
    assert!(office.says(why), "{:?}", office.window.lines());
    assert_eq!(office.log().last().unwrap(), "stopped why=not-xlsx");
    assert_eq!(office.text(CSV), SHOP);
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "waiting");
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.list(), [DEARER]);
}

/// Our own notes were deleted while Excel was open. What is new cannot be said any more, so nothing is written.
#[test]
fn without_our_notes_nothing_is_compared() {
    let mut office = shop();
    office.pc.write(folder_of(CSV).join("note.json"), "{");
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.name(), "cannot-locked");
    assert!(
        office.says("NoMangle cannot"),
        "{:?}",
        office.window.lines()
    );
    assert_eq!(office.text(CSV), SHOP);
}

// ---- the end

#[test]
fn a_workbook_that_nobody_has_saved_goes_with_the_window() {
    let mut office = shop();
    office.closes_excel();
    assert_eq!(office.window.end, Some(0));
    assert_eq!(office.pc.read(WORKBOOK), None);
    let left = office.pc.list(HOME);
    assert!(!left.iter().any(|name| name.ends_with(".xlsx")), "{left:?}");
}

/// People save and close in one go. The list stays, and it is asked about once.
#[test]
fn a_list_does_not_go_away_with_excel() {
    let mut office = shop_with_a_new_price();
    office.closes_excel();
    assert_eq!((office.window.end, office.name()), (None, "changed-3"));
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "close-unwritten");
    assert_eq!(
        office.window.headline(),
        "Not in the CSV yet: 1 cell changed"
    );
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));
    assert_eq!(office.text(CSV), SHOP);
    assert!(office.pc.read(WORKBOOK).is_some());

    let again = Window::open(office.pc.start(), CSV, None);
    assert_eq!(again.page.name, "again", "the work waits for her");
}

#[test]
fn what_is_not_written_is_asked_about_when_excel_closes() {
    let mut office = shop_with_a_new_price();
    office.window.press(id::HARMLESS);
    office.closes_excel();
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.window.acts, [Act::Appear]);
    office.writes();
    assert_eq!(office.name(), "written");
    assert_eq!(office.window.acts, [], "there is no Excel to go back to");
    assert!(!office.says("You can go on in Excel."));
    assert_eq!(office.text(CSV), SHOP.replace("3.00", "3.50"));
    office.window.close();
    assert_eq!(office.window.end, Some(0));
}

/// The last save and the closing came so fast that nobody has told us of the save. Such a look can take long, and the window says what it does.
#[test]
fn the_bytes_are_looked_at_once_more_when_excel_closes() {
    let mut office = shop();
    let workbook = typed(&office.table(), &[(2, 3, price("3.5"))]);
    office.saves_unheard(&workbook);
    let busy = office.window.session.busy(&Event::Closed);
    assert_eq!(busy.map(|page| page.name), Some("comparing"));
    office.closes_excel();
    assert_eq!(office.name(), "changed-3");
    office.window.press(id::HARMLESS);
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));

    let mut office = shop_with_a_new_price();
    office.writes();
    let workbook = typed(&office.table(), &[(2, 3, price("3.5"))]);
    office.saves_unheard(&workbook);
    office.closes_excel();
    assert_eq!(
        office.window.end,
        Some(0),
        "she has saved, and nothing is new"
    );
}

/// Windows tells us three seconds later that Excel has closed it, and she is faster. That click looks at the workbook too.
#[test]
fn the_bytes_are_looked_at_once_more_when_she_closes_both() {
    let busy = |office: &Office| {
        let page = &office.window.page;
        let busy = (office.window.session).busy(&Event::Press(page.turn, page.close));
        busy.map(|page| page.name)
    };
    let mut office = shop();
    assert_eq!(busy(&office), None, "Excel has it, so she is only asked");
    let workbook = typed(&office.table(), &[(2, 3, price("3.5"))]);
    office.saves_unheard(&workbook);
    office.pc.close(WORKBOOK);
    assert_eq!(busy(&office), Some("comparing"));
    office.window.close();
    assert_eq!(office.name(), "changed-3");

    // and also when one more window lies over it
    let mut office = shop_with_a_new_price();
    office.writes();
    office.window.press(id::UNDO);
    assert_eq!(busy(&office), None);
    office.pc.close(WORKBOOK);
    assert_eq!(busy(&office), Some("comparing"));
    office.window.close();
    assert_eq!(office.window.end, Some(0));
}

#[test]
fn our_window_does_not_go_unasked_while_excel_has_the_file() {
    let mut office = shop_with_a_new_price();
    office.window.press(id::HARMLESS);
    for _ in 0..2 {
        office.window.close();
        assert_eq!(office.name(), "close-early");
        office.window.press(id::HARMLESS);
        assert_eq!((office.window.end, office.name()), (None, "waiting"));
    }
    office.window.close();
    office.window.press(id::ANSWER);
    assert_eq!(office.window.end, Some(4), "this price is in no CSV");

    // when everything is written, or nothing was new, nothing is lost
    let mut written = shop_with_a_new_price();
    written.writes();
    let mut same = shop();
    same.types(&[]);
    for (mut office, name) in [(written, "written"), (same, "same")] {
        assert_eq!(office.name(), name);
        office.window.close();
        assert_eq!(office.name(), "close-early");
        office.window.press(id::ANSWER);
        assert_eq!(office.window.end, Some(0));
    }
}

/// On some servers Windows does not say who has a file open. Then the window stays, and never says that Excel is closed.
#[test]
fn when_windows_does_not_know_who_has_the_file_the_window_stays() {
    let mut office = shop();
    office.pc.set(|settings| settings.knows_who_holds = false);
    office.window.close();
    assert_eq!(office.name(), "close-early");
}

/// She closes Excel while the question stands there. That was what it asked for.
#[test]
fn the_question_about_closing_goes_with_excel() {
    let mut office = shop();
    office.window.close();
    office.closes_excel();
    assert_eq!(office.window.end, Some(0));

    let mut office = shop_with_a_new_price();
    office.window.press(id::HARMLESS);
    office.window.close();
    office.closes_excel();
    assert_eq!(office.name(), "changed-3");

    // nobody can look into the workbook just now, and that is what the window has to say
    let mut office = shop();
    office.window.close();
    let error = Break::Error(Trouble::Network);
    office.pc.at("read products.csv.xlsx", error);
    office.closes_excel();
    assert_eq!((office.name(), office.window.end), ("cannot-locked", None));
}

/// She reads the list of what Excel alone would have done, and closes Excel behind it. Nothing is taken out of her hands.
#[test]
fn a_window_that_she_reads_stays_until_she_closes_it() {
    let mut office = Office::open(&pc_with("no,code\n0417,00012\n"), CSV);
    office.window.press(id::DAMAGE);
    office.closes_excel();
    assert_eq!((office.window.end, office.name()), (None, "damage"));
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(0));
}

/// She closes the workbook and opens it again at once. There is nothing to ask, so our window does not come to the front.
#[test]
fn a_workbook_that_is_open_again_is_not_closed() {
    let mut office = shop_with_a_new_price();
    office.window.press(id::HARMLESS);
    office.window.on(Event::Closed); // and Excel has it
    assert_eq!((office.name(), office.window.end), ("waiting", None));
    assert_eq!(office.window.acts, []);
}

/// Excel opens the same file once more while our window still asks. Then it is as before.
#[test]
fn excel_can_come_back() {
    let mut office = shop_with_a_new_price();
    office.closes_excel();
    office.pc.open(WORKBOOK, EXCEL, Hold::Firm);
    office.window.on(Event::Look);
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "waiting");
    office.types(&[(2, 3, price("3.75"))]);
    assert_eq!(office.list(), ["2 | Olive oil | price | 3.00 | 3.75"]);
}

// ---- "Always write"

/// The box in the list writes nothing: it holds from the next save on.
#[test]
fn with_the_box_ticked_plain_changes_are_written_without_a_click() {
    let mut office = shop_with_a_new_price();
    office.window.tick();
    assert_eq!(office.window.is_ticked(), Some(true));
    assert_eq!(office.text(CSV), SHOP);
    office.window.press(id::HARMLESS);
    assert_eq!(office.text(CSV), SHOP);

    office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
    let both = SHOP.replace("3.00", "3.50").replace("5.00", "6.00");
    assert_eq!(office.text(CSV), both);
    assert_eq!(office.name(), "written");
    assert_eq!(office.window.headline(), "products.csv: 2 changes written");
    assert_eq!(office.window.acts, [Act::Appear], "she sees it at once");
    assert_eq!(office.window.is_ticked(), Some(true));
    assert!(office.window.has(id::UNDO));

    // and there the box can be cleared
    office.window.tick();
    assert_eq!(office.window.is_ticked(), Some(false));
    office.types(&[(4, 3, price("6"))]);
    assert_eq!(office.text(CSV), both, "from now on she is asked again");
    assert_eq!(office.name(), "changed-3");
}

#[test]
fn the_box_is_remembered_for_this_csv_only() {
    let pc = pc_with(SHOP);
    let other = "C:/Users/Sara/Documents/staff.csv";
    pc.write(other, SHOP);
    let mut office = Office::open(&pc, CSV);
    office.types(&[(2, 3, price("3.5"))]);
    office.window.tick();
    office.writes();
    office.closes_excel();

    let mut office = Office::open(&pc, CSV);
    office.types(&[(4, 3, price("6"))]);
    assert_eq!(office.name(), "written");
    let mut office = Office::open(&pc, other);
    office.types(&[(4, 3, price("6"))]);
    assert_eq!(office.name(), "changed-3");
}

/// The box shows what the next save will do, also when it could not be changed, or when Windows says so and has done it all the same.
#[test]
fn a_box_that_cannot_be_kept_shows_what_holds() {
    let no = [
        (Break::Error(Trouble::InUse), false),
        (Break::Done(Trouble::InUse), true),
    ];
    for (way, is_done) in no {
        for (was, wish) in [(false, true), (true, false), (true, true)] {
            let mut office = shop_with_a_new_price();
            if was {
                office.window.tick();
            }
            office.pc.at("over file.json", way);
            office.window.on(Event::Tick(office.window.page.turn, wish));
            let holds = if is_done { wish } else { was };
            assert_eq!(
                office.window.is_ticked(),
                Some(holds),
                "{was} {wish} {way:?}"
            );
            let why = "NoMangle cannot write into its own folder: ";
            assert!(office.says(why), "{:?}", office.window.lines());

            office.types(&[(4, 3, price("6"))]);
            assert_eq!(office.name() == "written", holds, "{was} {wish} {way:?}");
        }
    }
}

/// A question, a value that looks wrong, a warning: whatever needs a person is never written by itself.
#[test]
fn what_needs_a_person_is_shown_also_with_the_box_ticked() {
    let a_date = json!(["n", "46156", "date"]);
    let dates_and_more = [
        ("a question", vec![(2, 3, a_date)]),
        ("an emptied cell", vec![(2, 3, json!(null))]),
        (
            "a price that is a hundred times as high",
            vec![(2, 3, price("300"))],
        ),
    ];
    for (what, cells) in dates_and_more {
        let mut office = shop_with_a_new_price();
        office.window.tick();
        office.writes();
        let written = office.text(CSV);
        office.types(&cells);
        assert_ne!(office.name(), "written", "{what}");
        assert_eq!(office.text(CSV), written, "{what}");
    }
}

/// "Not now" is for these changes. When Excel closes, they are not written behind her back.
#[test]
fn not_now_counts_also_with_the_box_ticked() {
    let mut office = shop_with_a_new_price();
    office.window.tick();
    office.window.press(id::HARMLESS);
    office.closes_excel();
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.text(CSV), SHOP);
}

/// She has taken it back, and in the workbook it still stands. The next save shows it and does not write it again by itself.
#[test]
fn what_was_taken_back_is_not_written_again_by_itself() {
    let mut office = shop_with_a_new_price();
    office.window.tick();
    office.writes();
    office.window.press(id::UNDO);
    assert_eq!(office.name(), "undo");
    office.writes();
    assert_eq!((office.name(), office.text(CSV)), ("undone", SHOP.into()));
    office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.text(CSV), SHOP);

    // the same when she closes Excel right behind it
    let mut office = shop_with_a_new_price();
    office.window.tick();
    office.writes();
    office.window.press(id::UNDO);
    office.writes();
    office.closes_excel();
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.text(CSV), SHOP);
}

// ---- small things in the list

#[test]
fn the_list_can_be_copied_and_searched() {
    let rows: String = (1..=40).map(|n| format!("A{n},Item {n},1.00\n")).collect();
    let mut office = Office::open(&pc_with(&format!("no,name,price\n{rows}")), CSV);
    let cells: Vec<_> = (2..=41).map(|row| (row, 3, price("2"))).collect();
    office.types(&cells);
    assert_eq!(office.name(), "changed-300");
    let all = office.window.rows().len();
    office.window.select(5);
    office.window.press(id::COPY);
    let [Act::Copy(copied)] = &office.window.acts[..] else {
        panic!("{:?}", office.window.acts);
    };
    let copied = copied.clone();
    assert!(copied.lines().count() > 40, "{copied}");

    // two letters, typed faster than the list is made: both carry the number of the page that stood there
    let marked = |office: &Office| office.window.page.list.clone().unwrap().selected;
    assert_eq!(marked(&office), Some(5));
    let seen = office.window.page.turn;
    office.window.on(Event::Search(seen, "Item 4".into()));
    assert_eq!(marked(&office), None, "another line stands there now");
    office.window.on(Event::Search(seen, "Item 40".into()));
    let found = office.window.rows().len();
    assert!(found < all, "{found} of {all}");
    assert!(office.list().iter().any(|line| line.contains("Item 40")));
    assert!(!office.list().iter().any(|line| line.contains("Item 4 ")));
    assert_eq!(searched(&office), "Item 40");
    office.window.press(id::COPY);
    assert_eq!(office.window.acts, [Act::Copy(copied)], "always all of it");

    // the next save is another list, and it begins with all its lines
    office.types(&cells);
    assert_eq!((office.window.rows().len(), &*searched(&office)), (all, ""));
    office.window.on(Event::Search(seen, "Item 7".into()));
    assert_eq!(office.window.rows().len(), all, "that letter came too late");

    // her text can still stand in the box. The window sees that the list does not fit it, and says it once more
    let now = office.window.page.turn;
    office.window.on(Event::Search(now, "Item 40".into()));
    assert_eq!(
        (office.window.rows().len(), &*searched(&office)),
        (found, "Item 40")
    );

    // a space more finds the same lines, so a press that is on its way still counts
    let now = office.window.page.turn;
    office.window.on(Event::Search(now, "Item 40 ".into()));
    assert_eq!(
        (office.window.page.turn, &*searched(&office)),
        (now, "Item 40 ")
    );
}

fn searched(office: &Office) -> String {
    office.window.page.list.clone().unwrap().searched
}

/// The first list that a person sees says what it is. The second one does not say it again.
#[test]
fn the_list_is_explained_once() {
    let small = |office: &Office| {
        let small = office.window.page.small.iter();
        small.map(|line| line.text.clone()).collect::<Vec<_>>()
    };
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, price("3.5"))]);
    let first = small(&office);
    office.types(&[(2, 3, price("3.6"))]);
    let second = small(&office);
    assert_eq!(first.len(), second.len() + 1, "{first:?} {second:?}");
}

// ---- the look of the columns

/// She makes a column wider. The next export has the same titles, and its workbook looks like this one.
#[test]
fn the_look_of_the_columns_comes_back_and_can_be_forgotten() {
    let pc = pc_with(SHOP);
    let mut office = Office::open(&pc, CSV);
    let workbook = typed(&office.table(), &[]);
    let mut parts: serde_json::Value = common::parts_of(&workbook).into_iter().collect();
    let sheet = parts["xl/worksheets/sheet1.xml"].as_str().unwrap();
    let wide = "<cols><col min=\"2\" max=\"2\" width=\"40\" customWidth=\"1\"/>\
        <col min=\"3\" max=\"3\" width=\"9\" hidden=\"1\" customWidth=\"1\"/></cols><sheetData>";
    parts["xl/worksheets/sheet1.xml"] = json!(sheet.replacen("<sheetData>", wide, 1));
    office.saves(common::workbook(&parts));
    assert_eq!(office.name(), "same");
    office.closes_excel();

    let mut office = Office::open(&pc, CSV);
    let look = "The columns look as you left them last time, 1 of them hidden. Forget this";
    assert!(office.says(look), "{:?}", office.window.lines());
    office.window.press(id::PLAIN_LOOK);
    assert!(!office.says("The columns look as you left them"));
    // the workbook that is open still looks like that, and it is not kept again
    office.types(&[]);
    office.closes_excel();
    let office = Office::open(&pc, CSV);
    assert!(!office.says("The columns look as you left them"));
}

/// Somebody else opens the CSV and saves it. The person hears of it before she writes.
#[test]
fn a_change_from_outside_is_seen_within_two_seconds() {
    let mut office = shop();
    office.window.on(Event::Look);
    assert_eq!(office.window.acts, []);
    office.pc.write(CSV, work::FOREIGN);
    office.window.on(Event::Look);
    assert!(office.says(CHANGED_OUTSIDE));
    // the other one takes it back
    office.pc.write(CSV, SHOP);
    office.window.on(Event::Look);
    assert!(!office.says(CHANGED_OUTSIDE));
    // saving without a change writes the same bytes: that is no change
    office.pc.clock("2026-12-25T16:00:00");
    office.pc.write(CSV, SHOP);
    office.window.on(Event::Look);
    assert!(!office.says(CHANGED_OUTSIDE));
    office.pc.mark(CSV, |file| file.read_only = true);
    office.window.on(Event::Look);
    assert!(office.says("The CSV is write-protected"));
}

/// Somebody has put a file of gigabytes there. It cannot be ours, and nobody has to wait until it is read.
#[test]
fn a_file_that_is_too_large_to_be_ours_is_not_read() {
    let mut office = shop();
    let reads = |office: &Office| {
        let steps = office.pc.steps().into_iter();
        steps.filter(|step| step == "read products.csv").count()
    };
    let before = reads(&office);
    office.pc.write(CSV, work::FOREIGN);
    office
        .pc
        .mark(CSV, |file| file.size = Some((256 << 20) + 1));
    office.window.on(Event::Look);
    assert!(office.says(CHANGED_OUTSIDE));
    assert_eq!(reads(&office), before);
    office.pc.mark(CSV, |file| {
        file.size = None;
        file.exact += 1;
    });
    office.window.on(Event::Look);
    assert_eq!(reads(&office), before + 1);
}

/// Another program is just writing the CSV, and nobody can read it. Whether it is ours is said when it can be read again.
#[test]
fn a_csv_that_is_being_written_is_looked_at_again() {
    for (csv, is_ours) in [(SHOP.as_bytes(), true), (work::FOREIGN, false)] {
        let mut office = shop();
        office.pc.clock("2026-12-25T16:00:00");
        office.pc.write(CSV, csv);
        office.pc.open(CSV, "Access", Hold::Shut);
        office.window.on(Event::Look);
        assert!(!office.says(CHANGED_OUTSIDE));
        office.pc.close(CSV);
        office.window.on(Event::Look);
        assert_eq!(office.says(CHANGED_OUTSIDE), !is_ours);
    }
}

/// Each of these pages stands there until something happens. When nothing has happened, nothing is drawn.
#[test]
fn looking_changes_nothing_when_nothing_has_changed() {
    let mut pages = vec![shop(), shop_with_a_new_price()];
    let mut written = shop_with_a_new_price();
    written.writes();
    pages.push(written);
    for mut office in pages {
        let before = (office.window.page.clone(), work::everything(&office.pc));
        for _ in 0..3 {
            office.window.on(Event::Look);
            assert_eq!(office.window.acts, []);
        }
        let after = (office.window.page.clone(), work::everything(&office.pc));
        assert!(before == after, "{}", before.0.name);
    }
}

/// Every press, mark and tick carries the number of the page that she has seen. With the number of another page it does nothing, also when this page has the
/// same button, box or line.
#[test]
fn an_event_of_another_page_does_nothing() {
    let mut list = shop_with_a_new_price();
    list.window.tick();
    let mut asks = Office::open(&pc_with(SHOP), CSV);
    let day = |number: &str| json!(["s", format!("\u{200e}{number}")]);
    asks.types(&[(2, 3, day("14")), (3, 3, day("47"))]);
    asks.window.press(id::DECIDE);
    let mut undo = shop_with_a_new_price();
    undo.writes();
    undo.types(&[(2, 3, price("3.75"))]);
    undo.writes();
    undo.window.press(id::UNDO);

    let mut kinds = [0; 4];
    for mut office in [list, asks, undo] {
        let (page, all) = (office.window.page.clone(), work::everything(&office.pc));
        let numbers = (0..page.turn).chain([page.turn + 1, page.turn + 7]);
        for number in numbers {
            let presses = (0..100).filter(|id| page.offers(*id));
            let mut events: Vec<Event> = presses.map(|id| Event::Press(number, id)).collect();
            events.extend(page.tick.iter().map(|tick| Event::Tick(number, !tick.on)));
            events.extend(page.list.iter().map(|_| Event::Select(number, 0)));
            let choices = (0..page.choices.len()).filter(|line| *line != page.chosen);
            events.extend(choices.map(|line| Event::Choose(number, line)));
            for event in events {
                kinds[match event {
                    Event::Press(..) => 0,
                    Event::Tick(..) => 1,
                    Event::Select(..) => 2,
                    _ => 3,
                }] += 1;
                assert_eq!(office.window.session.busy(&event), None, "{event:?}");
                office.window.on(event);
                assert_eq!(
                    (&office.window.page, &*office.window.acts),
                    (&page, &[][..])
                );
            }
        }
        assert!(work::everything(&office.pc) == all, "{}", page.name);
    }
    assert!(kinds.iter().all(|count| *count > 0), "{kinds:?}");
}
