//! Something is in the way. Whatever it is, the CSV is as it was, the work is still in the workbook, and the window says both and offers
//! the way out.

mod checks;
mod fake;
mod office;
mod real;
mod window;
mod work;

use std::path::{Path, PathBuf};

use nomangle_flow::page::id;
use nomangle_flow::session::{Act, Event};
use nomangle_flow::texts::unframed;
use nomangle_flow::world::Trouble;
use serde_json::json;

use fake::{Break, HOME, Hold, Pc};
use office::{Office, SHOP, pc_with, price, typed};
use real::common; // `real::excel` looks for it here
use window::Window;
use work::{CHANGED_OUTSIDE, CSV, FOREIGN, files_of, folder_of};

const SECOND: &str = "C:/Users/Sara/Documents/products (my changes).csv";
const SAFE: &str = "The CSV was not touched, and your work is still in the Excel file.";

/// Olive oil costs 3.50 now. The list stands there, and nothing is written.
fn shop_with_a_new_price() -> Office {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.types(&[(2, 3, price("3.5"))]);
    office
}

fn dearer() -> String {
    SHOP.replace("3.00", "3.50")
}

/// She has saved one more price and does not want to write it yet. What does the window say while it waits?
fn while_it_waits(office: &mut Office) -> Vec<String> {
    office.types(&[(3, 3, price("4.25"))]);
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "waiting");
    let hers = "Not in the CSV yet: ";
    let lines = office.window.lines().into_iter();
    lines.filter(|line| !line.starts_with(hers)).collect()
}

// ---- somebody else has written the CSV

#[test]
fn a_csv_that_somebody_else_has_written_is_not_written_over() {
    let mut office = shop_with_a_new_price();
    office.pc.clock("2026-12-25T14:36:00");
    office.pc.write(CSV, FOREIGN);
    office.writes();
    assert_eq!(office.name(), "conflict");
    assert_eq!(
        office.window.headline(),
        "products.csv was changed in the meantime"
    );
    assert!(office.says("Another person or program wrote into the CSV at 14:36."));
    assert_eq!(office.pc.read(CSV).unwrap(), FOREIGN);
    assert_eq!(office.log().last().unwrap(), "stopped why=csv-changed");

    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "waiting");
    assert_eq!(office.window.acts, [Act::BackToExcel]);
    assert!(office.says(CHANGED_OUTSIDE));

    // the next save leads there again, and it is said when it was changed
    office.pc.clock("2026-12-26T09:00:00");
    office.types(&[(2, 3, price("3.6"))]);
    assert_eq!(office.name(), "conflict");
    assert_eq!(office.window.acts, [Act::Appear]);
    assert!(office.says("Another person or program wrote into the CSV yesterday at 14:36."));
}

/// The sooner she knows it, the less she does in a table that is old already. After that the window stays where it is.
#[test]
fn the_window_comes_once_when_somebody_else_has_written_the_csv() {
    let quiet: [Act; 0] = [];
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.pc.write(CSV, FOREIGN);
    office.window.on(Event::Look);
    assert!(office.says(CHANGED_OUTSIDE));
    assert_eq!(office.window.acts, [Act::Appear]);
    office.pc.write(CSV, SHOP.replace("5.00", "5.01"));
    office.window.on(Event::Look);
    assert!(office.says(CHANGED_OUTSIDE));
    assert_eq!(office.window.acts, quiet);
}

/// The other file has the same length and the same time, so Windows says nothing new about it. We have read it, and the window does not forget that.
#[test]
fn a_foreign_csv_that_looks_like_ours_is_said_too() {
    let mut office = shop_with_a_new_price();
    let ours = office.pc.about(CSV).unwrap();
    office.pc.write(CSV, SHOP.replace("5.00", "5.01"));
    office.pc.mark(CSV, |file| {
        (file.changed, file.exact) = (ours.changed, ours.exact);
    });
    office.window.on(Event::Look);
    office.writes();
    assert_eq!(office.name(), "conflict");
    office.window.press(id::HARMLESS);
    assert!(office.says(CHANGED_OUTSIDE));
}

/// "From then on everything belongs to the second file": the workbook, the headline, the list and every writing.
#[test]
fn a_second_file_takes_the_place_of_the_first() {
    let mut office = shop_with_a_new_price();
    office.pc.write(CSV, FOREIGN);
    office.writes();
    office.window.press(id::ANSWER);
    assert_eq!(office.text(SECOND), dearer());
    assert_eq!(office.name(), "written");
    assert_eq!(
        office.window.headline(),
        "products (my changes).csv: 1 change written"
    );
    assert_eq!(office.window.acts, [Act::BackToExcel]);
    // nothing stood there before, so nobody is promised a version from before
    assert!(office.says("This file is new, and from now on your changes go into it."));
    assert!(!office.window.has(id::UNDO));
    office.window.press(id::SHOW_IN_FOLDER);
    assert_eq!(office.window.acts, [Act::ShowInFolder(SECOND.into())]);

    // she goes on in the same workbook, and the list knows what the second file holds
    office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
    assert_eq!(office.list(), ["4 | Rye bread | price | 5.00 | 6.00"]);
    office.writes();
    assert_eq!(office.text(SECOND), dearer().replace("5.00", "6.00"));
    office.window.press(id::UNDO);
    office.writes();
    assert_eq!(office.text(SECOND), dearer());
    assert_eq!(office.pc.read(CSV).unwrap(), FOREIGN, "never touched again");

    // both files are free now, and the first one can be opened beside it
    office.types(&[(2, 3, price("3.5"))]);
    office.closes_excel();
    assert_eq!(office.window.end, Some(0));
    let first = Office::open(&office.pc, CSV);
    assert_eq!(first.opened, FOREIGN);
}

/// The first file is write-protected, or somebody else has written it. Of the second one neither is true.
#[test]
fn a_second_file_begins_without_the_trouble_of_the_first() {
    let troubles: [fn(&Pc); 2] = [
        |pc| pc.write(CSV, FOREIGN),
        |pc| pc.mark(CSV, |file| file.read_only = true),
    ];
    for trouble in troubles {
        let mut office = Office::open(&pc_with(SHOP), CSV);
        let first = office.window.lines();
        trouble(&office.pc);
        office.window.on(Event::Look);
        assert_eq!(office.window.lines().len(), first.len() + 1);
        office.types(&[(2, 3, price("3.5"))]);
        if office.name() != "conflict" {
            office.writes();
        }
        office.window.press(id::ANSWER);
        assert_eq!(office.text(SECOND), dearer());
        assert_eq!(while_it_waits(&mut office), first);
    }
}

#[test]
fn while_the_second_file_is_open_the_first_one_is_free() {
    let mut office = shop_with_a_new_price();
    office.pc.write(CSV, FOREIGN);
    office.writes();
    office.window.press(id::ANSWER);
    let first = Window::open(office.pc.start(), CSV, None);
    assert_eq!((first.page.name, first.end), ("waiting", None));
    let second = Window::open(office.pc.start(), SECOND, None);
    assert_eq!(second.end, Some(0), "that one is open already");
    assert_eq!(second.acts, [Act::GoTo(SECOND.into())]);
}

/// A second file never lands on a file that is there.
#[test]
fn a_second_file_has_a_name_of_its_own() {
    let mut office = shop_with_a_new_price();
    office.pc.write(SECOND, "of last week");
    office.pc.write(CSV, FOREIGN);
    office.writes();
    office.window.press(id::ANSWER);
    let third = "C:/Users/Sara/Documents/products (my changes) 2.csv";
    assert_eq!(office.text(third), dearer());
    assert_eq!(office.text(SECOND), "of last week");
}

/// She has written once. A second file is made from the first day, so it holds this morning's change too.
#[test]
fn a_second_file_holds_everything_since_the_first_day() {
    let mut office = shop_with_a_new_price();
    office.writes();
    office.pc.write(CSV, FOREIGN);
    office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
    assert_eq!(office.name(), "conflict");
    office.window.press(id::ANSWER);
    assert_eq!(office.text(SECOND), dearer().replace("5.00", "6.00"));
    assert_eq!(
        office.window.headline(),
        "products (my changes).csv: 2 changes written"
    );
}

/// Questions are open. What is clear goes into the second file, and she can answer afterwards.
#[test]
fn a_second_file_waits_for_no_answer() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    let cells = [(2, 3, json!(["n", "46145", "date"])), (4, 3, price("6"))];
    office.types(&cells);
    office.pc.write(CSV, FOREIGN);
    office.writes();
    office.window.press(id::ANSWER);
    assert_eq!(office.text(SECOND), SHOP.replace("5.00", "6.00"));
    assert!(office.says("Questions still open: 1."));
    office.types(&cells);
    assert_eq!((office.name(), office.window.rows().len()), ("unclear", 1));
}

/// Nothing but questions: then the second file begins as the first one was, and her answers go into it.
#[test]
fn a_second_file_can_begin_with_questions_only() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.pc.write(CSV, FOREIGN);
    let cells = [(2, 3, json!(["n", "46145", "date"]))];
    office.types(&cells);
    assert_eq!(office.name(), "conflict");
    office.window.press(id::ANSWER);
    assert_eq!(
        (office.name(), office.text(SECOND)),
        ("written", SHOP.into())
    );
    assert!(office.says("Questions still open: 1."));
    assert_eq!(office.pc.read(CSV).unwrap(), FOREIGN);
    office.types(&cells);
    assert_eq!(office.name(), "unclear");
}

/// The other one has written, and nothing of hers is missing in the first file: there is nothing to save anywhere.
#[test]
fn a_foreign_csv_is_no_trouble_as_long_as_nothing_is_new() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.pc.write(CSV, FOREIGN);
    office.types(&[]);
    assert_eq!(office.name(), "waiting");
    assert!(office.says(CHANGED_OUTSIDE));
    assert_eq!(office.window.acts, []);
    office.closes_excel();
    assert_eq!(office.window.end, Some(0));
    assert_eq!(office.pc.read(CSV).unwrap(), FOREIGN);
}

/// The other program has only saved the same bytes once more. That is no change.
#[test]
fn the_same_bytes_from_another_program_are_no_conflict() {
    let mut office = shop_with_a_new_price();
    office.pc.clock("2026-12-25T15:00:00");
    office.pc.write(CSV, SHOP);
    office.writes();
    assert_eq!((office.name(), office.text(CSV)), ("written", dearer()));
}

/// Somebody writes between our look at the file and the swap: the most narrow place. Nothing of the other one is lost.
#[test]
fn a_change_in_the_last_moment_is_not_lost() {
    for step in ["swap products.csv", "read products.csv"] {
        let mut office = shop_with_a_new_price();
        office.pc.before(step, |pc| pc.write(CSV, FOREIGN));
        office.writes();
        assert!(
            ["conflict", "check-after", "lost"].contains(&office.name()),
            "{step}"
        );
        assert_eq!(
            office.pc.read(CSV).unwrap(),
            FOREIGN,
            "{step}: {}",
            office.name()
        );
    }
}

// ---- the CSV cannot be written

/// The program from the Store, and a CSV below `AppData`: only our own program would see the new file, and it would say that it is written.
#[test]
fn a_folder_that_windows_keeps_private_is_not_written_into() {
    let mut office = shop_with_a_new_price();
    office.pc.keep_private(fake::DOCUMENTS);
    office.writes();
    assert_eq!(office.name(), "cannot-locked");
    assert!(office.says("Windows shows new files in this folder only to NoMangle"));
    assert!(office.says(SAFE) && !office.window.has(id::MAIN));
    assert_eq!(office.text(CSV), SHOP);

    // the second file stands where everybody sees it
    let second = format!("{HOME}/products (my changes).csv");
    assert_eq!(
        unframed(&office.window.page.answers[0].note),
        "products (my changes).csv, in the folder of NoMangle, because the folder of the CSV cannot be used."
    );
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "written");
    assert_eq!(office.text(&second), SHOP.replace("3.00", "3.50"));
    assert_eq!(office.pc.list(fake::DOCUMENTS), ["products.csv"]);
}

/// What is in the way, what the window says, and what it offers: once more, a second file.
#[test]
fn every_reason_has_its_sentence_and_its_way_out() {
    let cases = [
        (Trouble::ReadOnly, "The CSV is write-protected", true, true),
        (Trouble::NoRight, "The CSV is write-protected", true, true),
        (
            Trouble::Full,
            "There is not enough space on the disk.",
            true,
            false,
        ),
        (
            Trouble::Network,
            "The drive or the network folder with this file cannot be reached",
            true,
            false,
        ),
        (Trouble::Cloud, "The file is only in the cloud", true, false),
        (
            Trouble::Protected,
            "Windows protects this folder from programs that it does not know.",
            true,
            false,
        ),
        (
            Trouble::OwnRights,
            "This CSV has permissions of its own",
            false,
            true,
        ),
        (
            Trouble::SecondName,
            "This CSV has a second name in another place",
            false,
            true,
        ),
        (
            Trouble::Other(1450),
            "The new file could not be written into the folder of the CSV.",
            true,
            false,
        ),
    ];
    for (trouble, sentence, again, second) in cases {
        let mut office = shop_with_a_new_price();
        office.pc.at("swap products.csv", Break::Error(trouble));
        office.writes();
        let what = format!("{trouble:?}: {:?}", office.window.lines());
        assert_eq!(office.name(), "cannot-locked", "{what}");
        assert_eq!(
            office.window.headline(),
            "products.csv: nothing was written",
            "{what}"
        );
        assert!(office.says(sentence) && office.says(SAFE), "{what}");
        assert_eq!(office.window.has(id::MAIN), again, "{what}");
        assert_eq!(office.window.has(id::ANSWER), second, "{what}");
        assert_eq!(office.text(CSV), SHOP, "{what}");
        assert!(
            office.log().last().unwrap().starts_with("stopped why="),
            "{what}"
        );

        if again {
            // it was over a moment later, and the same is written that she has agreed to
            office.writes();
            assert_eq!(
                (office.name(), office.text(CSV)),
                ("written", dearer()),
                "{what}"
            );
            continue;
        }
        office.window.press(id::ANSWER);
        assert_eq!(
            (office.name(), office.text(SECOND)),
            ("written", dearer()),
            "{what}"
        );
        assert_eq!(office.text(CSV), SHOP, "{what}");
    }
}

/// Another program has it open, and the window names it.
#[test]
fn a_csv_that_is_open_somewhere_else_waits_for_its_program() {
    let mut office = shop_with_a_new_price();
    office.pc.open(CSV, "Notepad", Hold::Firm);
    for _ in 0..2 {
        office.writes();
        assert!(office.says("Notepad has the CSV open. Close it there and try again."));
        assert_eq!(office.text(CSV), SHOP);
    }
    office.pc.close(CSV);
    office.writes();
    assert_eq!(office.text(CSV), dearer());
}

/// Windows protects the folder from programs that it does not know. The finished CSV lies in our folder, and the window says where.
#[test]
fn a_protected_folder_does_not_cost_the_finished_file() {
    let mut office = shop_with_a_new_price();
    office
        .pc
        .guard("C:/Users/Sara/Documents", Trouble::Protected);
    office.writes();
    let lines = office.window.lines();
    let kept = files_of(&office.pc, CSV).into_iter();
    let kept: Vec<PathBuf> = kept
        .map(|name| folder_of(CSV).join(name))
        .filter(|path| office.pc.read(path).unwrap() == dearer().as_bytes())
        .collect();
    assert_eq!(kept.len(), 1, "{lines:?}");
    let name = kept[0].file_name().unwrap().to_str().unwrap();
    assert!(lines.iter().any(|line| line.contains(name)), "{lines:?}");

    office.pc.unguard();
    office.writes();
    assert_eq!(office.text(CSV), dearer());
}

/// Without a backup nothing is written.
#[test]
fn without_a_backup_nothing_is_written() {
    let mut office = shop_with_a_new_price();
    office.pc.guard(HOME, Trouble::Full);
    office.writes();
    assert!(
        office.says("The backup could not be made"),
        "{:?}",
        office.window.lines()
    );
    assert_eq!(office.text(CSV), SHOP);
    office.pc.unguard();
    office.writes();
    assert_eq!(office.text(CSV), dearer());
}

/// The reason has changed while she looked at the window.
#[test]
fn trying_again_can_end_in_something_else() {
    let mut office = shop_with_a_new_price();
    office.pc.open(CSV, "Notepad", Hold::Firm);
    office.writes();
    assert_eq!(office.name(), "cannot-locked");
    office.pc.close(CSV);
    office.pc.write(CSV, FOREIGN);
    office.writes();
    assert_eq!(office.name(), "conflict");
    assert_eq!(office.pc.read(CSV).unwrap(), FOREIGN);
}

/// She gives up for now. The work is still in the workbook, and the next save shows it again.
#[test]
fn closing_a_reason_loses_nothing() {
    let mut office = shop_with_a_new_price();
    office.pc.mark(CSV, |file| file.read_only = true);
    office.writes();
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "waiting");
    assert_eq!(office.window.acts, [Act::BackToExcel]);
    assert!(office.says("The CSV is write-protected"));
    office.closes_excel();
    assert_eq!(office.name(), "changed-3");
    office.window.press(id::HARMLESS);
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));

    // the same with Excel closed first: the reason stays until she has read it
    let mut office = shop_with_a_new_price();
    office.pc.mark(CSV, |file| file.read_only = true);
    office.writes();
    office.closes_excel();
    assert_eq!((office.name(), office.window.end), ("cannot-locked", None));
    office.window.press(id::HARMLESS);
    assert_eq!(office.window.end, Some(4));
}

/// The box "Always write" is ticked, and nobody has pressed anything. Then the window comes and says why it could not.
#[test]
fn what_goes_wrong_without_a_click_is_said_too() {
    let mut office = shop_with_a_new_price();
    office.window.tick();
    office.pc.mark(CSV, |file| file.read_only = true);
    office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
    assert_eq!(office.name(), "cannot-locked");
    assert_eq!(office.window.acts, [Act::Appear]);
    office.pc.write(CSV, FOREIGN);
    office.pc.mark(CSV, |file| file.read_only = false);
    office.types(&[(2, 3, price("3.7"))]);
    assert_eq!(office.name(), "conflict");
    assert_eq!(office.window.acts, [Act::Appear]);
}

// ---- the CSV is not there, or cannot be read

#[test]
fn a_csv_that_is_gone_can_come_back_or_be_saved_beside() {
    let mut office = shop_with_a_new_price();
    office.pc.rename(CSV, "C:/Users/Sara/Documents/old.csv");
    office.writes();
    assert!(office.says("The CSV is not in its place any more."));
    assert!(office.says("Your work is still in the Excel file."));
    assert!(!office.says(SAFE), "nobody knows that");
    office.pc.rename("C:/Users/Sara/Documents/old.csv", CSV);
    office.writes();
    assert_eq!(office.text(CSV), dearer());

    let mut office = shop_with_a_new_price();
    office.pc.delete(CSV);
    office.writes();
    office.window.press(id::ANSWER);
    assert_eq!(office.text(SECOND), dearer());
    assert_eq!(office.pc.read(CSV), None);
}

/// The CSV is gone before she saves. The list would be about nothing, so the window says that first.
#[test]
fn a_save_without_a_csv_says_that_it_is_gone() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.pc.delete(CSV);
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.window.acts, [Act::Appear]);
    assert!(office.says("The CSV is not in its place any more."));
    // it comes back with other bytes: trying again looks at it
    office.pc.write(CSV, FOREIGN);
    office.window.press(id::MAIN);
    assert_eq!(office.name(), "conflict");

    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.pc.delete(CSV);
    office.types(&[(2, 3, price("3.5"))]);
    office.pc.write(CSV, SHOP);
    office.window.press(id::MAIN);
    assert_eq!(office.name(), "changed-3", "it is ours, so the list comes");
}

/// The whole folder of the CSV is gone. Then the second file lies in ours, and the window says so before and shows it afterwards.
#[test]
fn without_the_folder_the_second_file_lies_in_ours() {
    let mut office = shop_with_a_new_price();
    office.pc.delete_folder("C:/Users/Sara/Documents");
    office.writes();
    let note = &office.window.page.answers[0].note;
    assert!(note.contains("NoMangle"), "{note}");
    office.window.press(id::ANSWER);
    assert_eq!(office.name(), "written");
    office.window.press(id::SHOW_IN_FOLDER);
    let [Act::ShowInFolder(second)] = &office.window.acts[..] else {
        panic!("{:?}", office.window.acts);
    };
    assert!(second.starts_with(HOME), "{}", second.display());
    assert_eq!(office.text(second), dearer());
}

/// A program has the CSV open in a way that nobody else can read it. So nothing can be compared yet.
#[test]
fn a_csv_that_nobody_can_read_is_compared_later() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.pc.open(CSV, "Backup", Hold::Shut);
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.name(), "cannot-locked");
    assert!(
        office.says("Backup has the file open"),
        "{:?}",
        office.window.lines()
    );
    office.pc.close(CSV);
    office.window.press(id::MAIN);
    assert_eq!(office.list(), ["2 | Olive oil | price | 3.00 | 3.50"]);
}

/// The PC wakes up, and the network is not there yet. The window stays, and as soon as the drive is back everything goes on.
#[test]
fn a_drive_that_is_gone_for_a_while_changes_nothing() {
    let on_a_drive = "P:/shop/products.csv";
    let pc = Pc::new();
    pc.connect("P:", "//server/shares");
    pc.write(on_a_drive, SHOP);
    let mut office = Office::open(&pc, on_a_drive);
    pc.unplug("//server/shares");
    for _ in 0..3 {
        office.window.on(Event::Look);
        assert_eq!(
            (office.name(), &office.window.acts[..]),
            ("waiting", &[][..])
        );
    }
    office.types(&[(2, 3, price("3.5"))]);
    assert!(
        office.says("The drive or the network folder"),
        "{:?}",
        office.window.lines()
    );
    pc.plug_in();
    office.window.press(id::MAIN);
    assert_eq!(office.name(), "changed-3");
    pc.unplug("//server/shares");
    office.writes();
    assert!(office.says("The drive or the network folder"));
    pc.plug_in();
    office.writes();
    assert_eq!(office.text(on_a_drive), dearer());
}

// ---- the two worst ends

#[test]
fn a_csv_that_is_lost_is_put_back_with_one_click() {
    let mut office = shop_with_a_new_price();
    office.pc.at("swap products.csv", Break::Lost);
    office
        .pc
        .at("place products.csv", Break::Error(Trouble::Network));
    office.writes();
    assert_eq!((office.name(), office.pc.read(CSV)), ("lost", None));

    // she saves meanwhile, and closes Excel. What is in danger comes first, and the save right behind it
    let turn = office.window.page.turn;
    let cells = [(2, 3, price("3.5")), (4, 3, price("6"))];
    office.types(&cells);
    office.closes_excel();
    assert_eq!((office.name(), office.window.page.turn), ("lost", turn));
    office.window.press(id::MAIN);
    assert_eq!(office.text(CSV), SHOP);
    assert_eq!(office.name(), "changed-3");
    assert_eq!(office.window.rows().len(), 2);
    office.writes();
    assert_eq!(office.text(CSV), dearer().replace("5.00", "6.00"));

    // the save from then was compared, so behind the next trouble nothing waits
    office.types(&[(2, 3, price("3.75"))]);
    office
        .pc
        .after("swap products.csv", |pc| pc.write(CSV, FOREIGN));
    office.writes();
    assert_eq!(office.name(), "check-after");
    office.window.press(id::MAIN);
    assert_eq!(office.name(), "undone");
    assert_eq!(office.text(CSV), dearer().replace("5.00", "6.00"));
}

/// She closes the window, and the CSV is still not there. The next start brings it home before anything else.
#[test]
fn a_lost_csv_comes_home_at_the_next_start() {
    let mut office = shop_with_a_new_price();
    office.pc.at("swap products.csv", Break::Lost);
    office
        .pc
        .at("place products.csv", Break::Error(Trouble::Network));
    office.writes();
    office.window.close();
    assert_eq!((office.window.end, office.pc.read(CSV)), (Some(3), None));
    office.pc.switch_on();
    let window = Window::open(office.pc.start(), CSV, None);
    assert_eq!(office.text(CSV), SHOP);
    assert_eq!(window.page.name, "again");
}

/// Another program had the CSV, so nothing was written, and she has closed the window. What she does with her file from then on is her thing: it does not come back
/// at its old place, whatever is opened next.
#[test]
fn a_csv_that_was_moved_after_a_failed_writing_stays_away() {
    let archive = "C:/Users/Sara/Documents/archive 2026.csv";
    let other = "C:/Users/Sara/Documents/prices.csv";
    for opens in [Some(other), None] {
        for hold in [Hold::Firm, Hold::Shut] {
            let mut office = shop_with_a_new_price();
            office.pc.open(CSV, "Notepad", hold);
            office.writes();
            assert_eq!(office.name(), "cannot-locked");
            office.closes_excel();
            office.window.close();
            assert_eq!(office.window.end, Some(4));
            office.pc.close(CSV);
            office.pc.rename(CSV, archive);
            office.pc.write(other, SHOP);
            office.pc.switch_on();
            match opens {
                Some(csv) => drop(Window::open(office.pc.start(), csv, None)),
                None => drop(Window::start(&office.pc)),
            }
            assert_eq!(office.pc.read(CSV), None);
            assert_eq!(office.text(archive), SHOP);
        }
    }
}

/// The writing has worked, and in the next moment another program holds the new CSV. Nothing is wrong with it, so nobody is told to bring the old one back.
#[test]
fn a_csv_that_cannot_be_read_again_is_not_called_wrong() {
    let mut office = shop_with_a_new_price();
    office.pc.after("swap products.csv", |pc| {
        pc.open(CSV, "Backup program", Hold::Shut);
    });
    office.writes();
    let headline = "products.csv: written, but not checked yet";
    assert_eq!(office.window.headline(), headline);
    assert!(office.says("Try again, and NoMangle looks once more."));
    assert_eq!(office.window.page.answers, [], "no second file");
    office.window.on(Event::Look);
    office.writes();
    assert_eq!(office.window.headline(), headline, "it is held still");
    office.pc.close(CSV);
    office.writes();
    assert_eq!((office.name(), office.text(CSV)), ("written", dearer()));
    office.window.press(id::UNDO);
    office.writes();
    assert_eq!((office.name(), office.text(CSV)), ("undone", SHOP.into()));

    // she closes everything instead, and the next start finds that all is well
    let mut office = shop_with_a_new_price();
    office.pc.after("swap products.csv", |pc| {
        pc.open(CSV, "Backup program", Hold::Shut);
    });
    office.writes();
    office.closes_excel();
    office.window.close();
    office.pc.switch_on();
    assert_eq!(office.text(CSV), dearer());
    let mut window = Window::open(office.pc.start(), CSV, None);
    if window.page.name == "again" {
        window.press(id::ANSWER);
    }
    assert_eq!(window.page.name, "waiting");
    assert_eq!(office.text(CSV), dearer());
}

/// What was read after the writing is not what was written.
#[test]
fn a_csv_that_does_not_hold_what_was_written_is_said_loudly() {
    let mut office = shop_with_a_new_price();
    office
        .pc
        .after("swap products.csv", |pc| pc.write(CSV, FOREIGN));
    office.writes();
    assert_eq!(office.name(), "check-after");
    assert_eq!(office.log().last().unwrap(), "stopped why=check-after");
    office.window.press(id::SHOW_IN_FOLDER);
    let [Act::ShowInFolder(backup)] = &office.window.acts[..] else {
        panic!("{:?}", office.window.acts);
    };
    assert_eq!(office.text(backup), SHOP);
    office.window.on(Event::Look);
    office.window.press(id::MAIN);
    assert_eq!((office.name(), office.text(CSV)), ("undone", SHOP.into()));
    // the file is ours again, and the list comes with the next save
    let lines = while_it_waits(&mut office);
    assert!(!lines.contains(&CHANGED_OUTSIDE.into()));
    office.types(&[(2, 3, price("3.5"))]);
    office.writes();
    assert_eq!(office.text(CSV), dearer());
}

/// Putting it back can go wrong too, and then the window says what is so now. Every further try means the file from before, and not the one that stood
/// there meanwhile.
#[test]
fn the_second_try_to_put_a_csv_back_brings_the_same_file() {
    let mut office = shop_with_a_new_price();
    office
        .pc
        .after("swap products.csv", |pc| pc.write(CSV, FOREIGN));
    office.writes();
    assert_eq!(office.name(), "check-after");
    office.pc.open(CSV, "Notepad", Hold::Firm);
    office.window.press(id::MAIN);
    assert_eq!(office.name(), "check-after");
    assert!(office.says("Notepad has the CSV open."));
    office.pc.close(CSV);

    office.pc.at("swap products.csv", Break::Lost);
    office
        .pc
        .at("place products.csv", Break::Error(Trouble::Network));
    office.window.press(id::MAIN);
    assert_eq!((office.name(), office.pc.read(CSV)), ("lost", None));
    office.window.press(id::SHOW_IN_FOLDER);
    let [Act::ShowInFolder(backup)] = &office.window.acts[..] else {
        panic!("{:?}", office.window.acts);
    };
    assert_eq!(office.text(backup), SHOP);
    office.window.press(id::MAIN);
    assert_eq!((office.name(), office.text(CSV)), ("undone", SHOP.into()));
}

// ---- undo in the open window

#[test]
fn undo_asks_which_version_and_says_why_not() {
    let mut office = shop_with_a_new_price();
    office.writes();
    office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
    office.writes();
    office.window.press(id::UNDO);
    assert_eq!(office.window.page.choices.len(), 2);

    office.pc.open(CSV, "Notepad", Hold::Firm);
    office.writes();
    assert_eq!(office.name(), "undo");
    assert!(office.says("Notepad has the CSV open."));
    office.pc.close(CSV);
    office.window.choose(1);
    assert!(
        office.says("Notepad has the CSV open."),
        "until she presses again"
    );
    office.writes();
    assert_eq!((office.name(), office.text(CSV)), ("undone", SHOP.into()));

    // somebody else has written: then it is not our file any more, and she gets the way to the versions
    office.pc.write(CSV, FOREIGN);
    office.window.press(id::UNDO);
    office.writes();
    assert!(office.says("products.csv was changed after NoMangle wrote it"));
    assert!(office.says("The earlier versions are here:"));
    assert_eq!(office.pc.read(CSV).unwrap(), FOREIGN);
    office.window.press(id::HARMLESS);
    assert_eq!(office.name(), "undone", "back to where she was");
}

#[test]
fn a_version_that_somebody_has_changed_does_not_come_back() {
    let mut office = shop_with_a_new_price();
    office.writes();
    let backup = folder_of(CSV).join("backup-0001.csv");
    assert_eq!(office.text(&backup), SHOP);
    office.pc.write(&backup, FOREIGN);
    office.window.press(id::UNDO);
    office.writes();
    assert_eq!(office.name(), "undo");
    assert!(office.says("This earlier version was changed or removed after NoMangle kept it"));
    assert_eq!(office.text(CSV), dearer());
}

/// Whatever Excel does while the question stands there, it is asked until she answers. Only a save takes it away: that is what she has done last.
#[test]
fn a_save_takes_the_place_of_a_question() {
    let mut office = shop_with_a_new_price();
    office.writes();
    office.window.press(id::UNDO);
    let turn = office.window.page.turn;
    office.types(&[(2, 3, price("3.5")), (4, 3, price("6"))]);
    assert_eq!(office.name(), "changed-3");
    office.window.on(Event::Press(turn, id::MAIN));
    assert_eq!(
        office.text(CSV),
        dearer(),
        "the click was for the old question"
    );
}

// ---- our own folder

/// Somebody has deleted our folder while Excel was open. Without the first CSV nothing can be compared.
#[test]
fn without_our_folder_nothing_is_compared_and_nothing_is_written() {
    let mut office = Office::open(&pc_with(SHOP), CSV);
    office.pc.delete_folder(Path::new(HOME).join("files"));
    let workbook = typed(&office.table(), &[(2, 3, price("3.5"))]);
    office.saves(workbook);
    assert_eq!(
        office.name(),
        "cannot-locked",
        "{:?}",
        office.window.lines()
    );
    assert_eq!(office.text(CSV), SHOP);
}
