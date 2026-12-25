//! From the path of a CSV to the workbook in Excel, and every doubtful case before the first save.

mod checks;
mod fake;
mod office;
mod real;
mod window;
mod work;

use std::path::PathBuf;

use nomangle_core::{Allowed, Answers, Limits, Order, Rest, Review};
use nomangle_flow::page::{Tone, id};
use nomangle_flow::session::{Act, Event};
use nomangle_flow::world::{Lang, Trouble};
use serde_json::json;

use fake::{Break, EXCEL, HOME, Hold, Pc};
use office::{Office, SHOP, asked_for, log_of, pc_with, price};
use real::common;
use window::Window;
use work::{CSV, FOREIGN, ONE, WORKBOOK, files_of, folder_of, pc_with_a_csv};

fn open(pc: &Pc) -> Window {
    Window::open(pc.start(), CSV, None)
}

/// She has opened the shop and saved another price, and has not written it. Excel and our window are closed.
fn pc_with_an_unwritten_price() -> Pc {
    let pc = pc_with(SHOP);
    pc.run(|world| {
        let mut office = Office::of(&pc, CSV, Window::open(world, CSV, None));
        office.types(&[(2, 3, price("3.5"))]);
        pc.close(WORKBOOK);
    });
    pc.clock("2026-12-26T09:00:00");
    pc
}

// ---- a CSV that nobody has opened yet

#[test]
fn a_double_click_on_a_csv_opens_a_workbook_in_excel() {
    let pc = pc_with(SHOP);
    let window = open(&pc);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(window.headline(), "products.csv is open in Excel");
    let workbook = PathBuf::from(WORKBOOK);
    let acts = [Act::OpenInExcel(workbook.clone()), Act::Watch(workbook)];
    assert_eq!(window.acts, acts);
    assert_eq!(log_of(&pc), ["opened rows=4 columns=3"]);
    assert_eq!(pc.read(CSV).unwrap(), SHOP.as_bytes());

    // and in this workbook stands the CSV: the engine finds nothing that is new
    let table = common::table(SHOP.as_bytes()).ok().unwrap();
    let (book, note) = (pc.read(WORKBOOK).unwrap(), table.note());
    let limits = Limits::default();
    let review = Review::new(&book, SHOP.into(), Some(&note), Allowed::default(), &limits);
    let outcome = review.ok().unwrap();
    let outcome = outcome.result(Answers::Given(&[]), Order::Old, Rest::Wait);
    let outcome = outcome.ok().unwrap();
    assert_eq!(outcome.csv.as_deref(), Some(SHOP.as_bytes()));
    assert_eq!((outcome.changed.len(), outcome.open), (0, 0));
}

/// Excel does not open a workbook whose sheet has more than 31 letters in its name, or one of these signs.
#[test]
fn the_sheet_has_a_name_that_excel_takes() {
    let csv = "C:/Users/Sara/Documents/[Export] of all products and all prices of the shop.csv";
    let pc = Pc::new();
    pc.write(csv, SHOP);
    let window = Window::open(pc.start(), csv, None);
    let book = pc.read(asked_for(&window.acts).unwrap()).unwrap();
    let parts = common::parts_of(&book);
    let sheets = parts.iter().find(|(name, _)| name == "xl/workbook.xml");
    let sheets = &sheets.unwrap().1;
    let name = sheets.split("<sheet name=\"").nth(1).unwrap();
    let name = name.split('"').next().unwrap();
    assert_eq!(name, "Export  of all products and all");
}

/// Nobody has seen Excel yet: she may close our window by mistake, and then nobody would hear a save.
#[test]
fn our_window_asks_before_it_goes_while_excel_is_starting() {
    let pc = pc_with(SHOP);
    let mut window = open(&pc);
    window.close();
    assert_eq!(window.page.name, "close-early");
    window.press(id::HARMLESS);
    assert_eq!(window.page.name, "waiting");
    window.close();
    window.press(id::ANSWER);
    assert_eq!(window.end, Some(0), "nobody has saved anything");
    assert!(!pc.list(HOME).contains(&"products.csv.xlsx".into()));
}

/// "The same file, and not the same letters in the path."
#[test]
fn a_csv_has_only_one_window() {
    let pc = pc_with(SHOP);
    let _first = open(&pc);
    for csv in [CSV, "c:/users/SARA/documents/Products.CSV"] {
        let second = Window::open(pc.start(), csv, None);
        assert_eq!(second.acts, [Act::GoTo(CSV.into())], "{csv}");
        assert_eq!(second.end, Some(0), "{csv}");
    }
    pc.connect("P:", "C:/Users/Sara/Documents");
    let second = Window::open(pc.start(), "P:/products.csv", None);
    assert_eq!(second.acts, [Act::GoTo(CSV.into())]);
    assert_eq!(second.end, Some(0));
}

#[test]
fn a_csv_is_free_again_when_its_window_is_gone() {
    let pc = pc_with(SHOP);
    let mut first = open(&pc);
    pc.open(WORKBOOK, EXCEL, Hold::Firm);
    first.on(Event::Look);
    pc.close(WORKBOOK);
    first.on(Event::Closed);
    assert_eq!(first.end, Some(0));
    assert_eq!(open(&pc).page.name, "waiting");
}

#[test]
fn without_a_program_for_xlsx_nothing_begins() {
    let pc = pc_with(SHOP);
    pc.set(|settings| settings.program = None);
    let mut window = open(&pc);
    let said = "Windows knows no program for Excel files (.xlsx) on this PC. NoMangle needs one.";
    assert_eq!(window.lines(), [said, "The file was not touched."]);
    assert!(!window.has(id::MAIN), "trying again does not install one");
    window.close();
    assert_eq!(window.end, Some(2));
    assert!(!pc.has_folder(HOME), "{:?}", pc.list(HOME));
}

// ---- a CSV that cannot be opened

#[test]
fn a_csv_that_the_engine_refuses_is_not_opened() {
    for (csv, why) in [
        ("", "The file is empty."),
        ("%PDF-1.7\n", "This is a PDF, only its name ends with .csv."),
    ] {
        let pc = pc_with(csv);
        let mut window = open(&pc);
        assert_eq!(window.headline(), "products.csv was not opened");
        assert_eq!(window.lines(), [why, "The file was not touched."]);
        assert_eq!(window.acts, []);
        window.close();
        assert_eq!(window.end, Some(2));
        assert_eq!(files_of(&pc, CSV), Vec::<String>::new(), "{why}");
    }
}

/// She repairs the file, or somebody installs Excel, and she clicks on the CSV once more. The window that has said no does not stand in the way.
#[test]
fn a_window_that_has_opened_nothing_holds_no_csv() {
    let pc = pc_with("");
    let refused = open(&pc);
    assert_eq!(refused.page.name, "cannot-rows");
    pc.write(CSV, SHOP);
    assert_eq!(open(&pc).page.name, "waiting");

    let pc = pc_with(SHOP);
    pc.set(|settings| settings.program = None);
    let without_excel = open(&pc);
    assert_eq!(without_excel.page.name, "cannot-rows");
    pc.set(|settings| settings.program = Some(EXCEL.into()));
    assert_eq!(open(&pc).page.name, "waiting");
}

#[test]
fn a_quotation_mark_that_is_never_closed_is_shown_in_its_line() {
    let pc = pc_with("no,name\n1,Tea\n2,\"Olive oil\n3,Salt\n4,Rice\n");
    let window = open(&pc);
    assert_eq!(window.page.name, "cannot-quote");
    let lines: Vec<_> = window
        .page
        .excerpt
        .iter()
        .map(|line| (line.line, &*line.text))
        .collect();
    assert_eq!(lines, [(2, "1,Tea"), (3, "2,\"Olive oil"), (4, "3,Salt")]);
}

#[test]
fn what_passes_by_itself_can_be_tried_once_more() {
    let pc = pc_with(SHOP);
    pc.open(CSV, "Access", Hold::Shut);
    let mut window = open(&pc);
    let said =
        "Access has the file open and does not let others read it. Close it there and try again.";
    assert_eq!(window.lines()[0], said);
    window.press(id::MAIN);
    assert_eq!(window.lines()[0], said, "it is still so");
    pc.close(CSV);
    window.press(id::MAIN);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(asked_for(&window.acts), Some(WORKBOOK.into()));
}

/// Our own folder is on a disk without room, or a guard of Windows does not let us in.
#[test]
fn when_our_own_folder_cannot_be_written_nothing_begins() {
    let pc = pc_with(SHOP);
    pc.guard("C:/Users/Sara", Trouble::NoRight);
    let mut window = open(&pc);
    let said = window.lines();
    assert!(
        said[0].starts_with("NoMangle cannot write into its own folder: "),
        "{said:?}"
    );
    assert_eq!(window.acts, []);
    pc.unguard();
    window.press(id::MAIN);
    assert_eq!(window.page.name, "waiting");
}

// ---- the alphabet

const KISS: &[u8] = b"no,name\n1,\xe4\xf3\xe5\n2,\xc7\xe1\n";

#[test]
fn which_alphabet_a_csv_has_is_asked_once() {
    let pc = Pc::new();
    pc.write(CSV, KISS);
    let mut window = open(&pc);
    assert_eq!(window.page.name, "alphabet");
    assert_eq!(window.page.choices.len(), 3);
    window.press(id::ALPHABETS);
    let all = window.page.choices.len();
    assert!(all > 5, "{all}");
    assert!(!window.has(id::ALPHABETS), "there are no others");
    let at = window
        .page
        .choices
        .iter()
        .position(|choice| choice.note.contains("1256"));
    window.choose(at.unwrap());
    window.press(id::MAIN);
    assert_eq!(window.page.name, "waiting");
    window.close();
    window.press(id::ANSWER);

    assert_eq!(open(&pc).page.name, "waiting", "she has said it already");
    // an answer is for the file as it is. With a byte that this alphabet does not have, she is asked again… and with its own mark nobody asks
    pc.write(CSV, [b"\xef\xbb\xbf", SHOP.as_bytes()].concat());
    assert_eq!(open(&pc).page.name, "waiting");
}

/// "Other alphabets" shows more lines, and the mark stays with the one that she has chosen.
#[test]
fn the_chosen_alphabet_stays_marked_among_all_of_them() {
    let pc = Pc::new();
    pc.write(CSV, KISS);
    let mut window = open(&pc);
    window.choose(1);
    let marked = |window: &Window| window.page.choices[window.page.chosen].clone();
    let chosen = marked(&window);
    window.press(id::ALPHABETS);
    assert_eq!(marked(&window), chosen);
}

#[test]
fn without_an_alphabet_nothing_is_opened() {
    let pc = Pc::new();
    pc.write(CSV, KISS);
    let mut window = open(&pc);
    window.close();
    assert_eq!((window.end, window.acts), (Some(2), vec![]));
    assert_eq!(files_of(&pc, CSV), Vec::<String>::new());
}

// ---- a workbook from before

#[test]
fn work_that_is_not_written_is_never_left_behind_without_a_question() {
    let pc = pc_with_an_unwritten_price();
    let mut window = open(&pc);
    assert_eq!(window.page.name, "again");
    assert_eq!(window.acts, []);
    let body =
        "The Excel file you worked in (yesterday at 14:30) holds changes that are not in the CSV.";
    assert_eq!(window.lines(), [body]);
    window.close();
    assert_eq!(window.end, Some(2));

    // she goes on, and sees at once what is not written
    let mut window = open(&pc);
    window.press(id::ANSWER);
    assert_eq!(window.page.name, "changed-3");
    assert_eq!(asked_for(&window.acts), Some(WORKBOOK.into()));
    assert!(window.acts.contains(&Act::Watch(WORKBOOK.into())));
    assert!(
        !window.acts.contains(&Act::Appear),
        "it stands in front already"
    );
    let mut office = Office::of(&pc, CSV, window);
    assert_eq!(office.list(), ["2 | Olive oil | price | 3.00 | 3.50"]);
    office.writes();
    assert_eq!(office.text(CSV), SHOP.replace("3.00", "3.50"));
}

#[test]
fn she_can_start_again_from_the_csv_and_the_old_workbook_is_kept() {
    let pc = pc_with_an_unwritten_price();
    let old = pc.read(WORKBOOK).unwrap();
    let mut window = open(&pc);
    window.press(id::ANSWER + 1);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(asked_for(&window.acts), Some(WORKBOOK.into()));
    assert_ne!(pc.read(WORKBOOK).unwrap(), old);
    let kept = folder_of(CSV).join("workbooks");
    let names = pc.list(&kept);
    assert_eq!(names.len(), 1);
    assert_eq!(pc.read(kept.join(&names[0])).unwrap(), old);
}

/// Then the old workbook holds nothing that the CSV does not have, and nobody is asked for nothing.
#[test]
fn when_everything_is_written_a_new_workbook_is_made_without_a_question() {
    let pc = pc_with(SHOP);
    pc.run(|world| {
        let mut office = Office::of(&pc, CSV, Window::open(world, CSV, None));
        office.types(&[(2, 3, price("3.5"))]);
        office.writes();
        office.closes_excel();
        assert_eq!(office.window.end, Some(0));
    });
    let window = open(&pc);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(log_of(&pc).last().unwrap(), "opened rows=4 columns=3");
    assert_eq!(pc.list(folder_of(CSV).join("workbooks")).len(), 1);
}

/// Our notes about it are older than the workbook: the power was gone. So the engine looks what it holds.
#[test]
fn a_workbook_that_was_only_saved_holds_nothing_new() {
    let pc = pc_with(SHOP);
    pc.run(|world| {
        let office = Office::of(&pc, CSV, Window::open(world, CSV, None));
        // Excel writes other bytes also when nobody has typed anything, and our window is not there any more
        pc.write(WORKBOOK, office::typed(&office.table(), &[]));
        pc.close(WORKBOOK);
    });
    let window = open(&pc);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(asked_for(&window.acts), Some(WORKBOOK.into()));
}

#[test]
fn when_excel_still_has_the_workbook_we_go_on_with_it() {
    let pc = pc_with_an_unwritten_price();
    pc.open(WORKBOOK, EXCEL, Hold::Firm);
    let window = open(&pc);
    assert_eq!(
        window.page.name, "changed-3",
        "at once, and without a question"
    );
    assert_eq!(
        window.acts,
        [Act::Watch(WORKBOOK.into())],
        "it is open already"
    );

    let pc = pc_with(SHOP);
    let cut_off = pc.start();
    drop(Window::open(cut_off, CSV, None));
    pc.open(WORKBOOK, EXCEL, Hold::Firm);
    let window = open(&pc);
    assert_eq!(window.page.name, "waiting", "nobody has saved in it");
    assert_eq!(window.acts, [Act::Watch(WORKBOOK.into())]);
}

/// She opens it by hand, just when a new one is to take its place. Then it is the one we go on with.
#[test]
fn excel_can_take_the_old_workbook_in_the_last_moment() {
    let pc = pc_with(SHOP);
    drop(open(&pc)); // our program was cut off
    pc.before("remove products.csv.xlsx", |pc| {
        pc.open(WORKBOOK, EXCEL, Hold::Firm);
    });
    let window = open(&pc);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(window.acts, [Act::Watch(WORKBOOK.into())]);
}

/// Her work stands in Excel, and the CSV is not even one any more. The window stays beside Excel and says that it was changed.
#[test]
fn a_csv_that_is_none_any_more_does_not_send_her_away_from_excel() {
    let pc = pc_with_an_unwritten_price();
    pc.open(WORKBOOK, EXCEL, Hold::Firm);
    pc.write(CSV, "%PDF-1.7\n");
    let window = open(&pc);
    assert_eq!(window.page.name, "waiting");
    let changed = "products.csv was changed in the meantime";
    assert!(window.lines().iter().any(|line| line == changed));
}

/// "Saved, and nothing is new" answers a save. Nobody has saved just now, so the window only waits. Rows in another order are something to offer.
#[test]
fn going_on_does_not_answer_a_save_that_nobody_made() {
    for (rows, name) in [([1, 2, 3, 4], "waiting"), ([1, 3, 2, 4], "same")] {
        let pc = pc_with(SHOP);
        pc.run(|world| {
            let office = Office::of(&pc, CSV, Window::open(world, CSV, None));
            let table = office.table();
            let sheet = rows.map(|row| json!(row));
            let saved = real::excel::after_work(&table, &sheet, &real::excel::unmoved(&table));
            office.saves_unheard(&saved);
        });
        let window = open(&pc);
        assert_eq!(window.page.name, name);
        assert_eq!(window.has(id::ORDER), name == "same");
    }
}

/// Another program has written the CSV in the meantime, and the old workbook holds changes of hers: nothing of both may be lost.
#[test]
fn a_foreign_csv_beside_unwritten_work_is_asked_about_too() {
    let pc = pc_with_an_unwritten_price();
    pc.write(CSV, FOREIGN);
    let mut window = open(&pc);
    assert_eq!(window.page.name, "again");
    window.press(id::ANSWER);
    assert_eq!(window.page.name, "waiting");
    let changed = "products.csv was changed in the meantime";
    assert!(window.lines().iter().any(|line| line == changed));
    let mut office = Office::of(&pc, CSV, window);
    office.types(&[(2, 3, price("3.5"))]);
    assert_eq!(office.name(), "conflict");
    assert_eq!(pc.read(CSV).unwrap(), FOREIGN);

    // and with "Start again" the new CSV is opened
    let pc = pc_with_an_unwritten_price();
    pc.write(CSV, FOREIGN);
    let mut window = open(&pc);
    window.press(id::ANSWER + 1);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(log_of(&pc).last().unwrap(), "opened rows=3 columns=2");
}

#[test]
fn a_foreign_csv_beside_a_workbook_with_nothing_new_is_just_opened() {
    let pc = pc_with(SHOP);
    pc.run(|world| {
        let office = Office::of(&pc, CSV, Window::open(world, CSV, None));
        pc.write(WORKBOOK, office::typed(&office.table(), &[]));
        pc.close(WORKBOOK);
    });
    pc.write(CSV, FOREIGN);
    let window = open(&pc);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(log_of(&pc).last().unwrap(), "opened rows=3 columns=2");
}

/// A column was deleted in Excel, so nobody can say what else is new. That counts as work of hers.
#[test]
fn a_workbook_that_cannot_be_compared_is_not_thrown_away() {
    let pc = pc_with(SHOP);
    pc.run(|world| {
        let office = Office::of(&pc, CSV, Window::open(world, CSV, None));
        let table = office.table();
        let sheet: Vec<_> = (1..=4).map(|row| json!(row)).collect();
        let without_prices = real::excel::after_work(&table, &sheet, &[Some(0), Some(1), None]);
        pc.write(WORKBOOK, without_prices);
        pc.close(WORKBOOK);
    });
    let mut window = open(&pc);
    assert_eq!(window.page.name, "again");
    window.press(id::ANSWER);
    assert_eq!(window.page.name, "cannot-locked");
    let said = "The column price is missing. NoMangle never removes a column. Bring it back with Ctrl+Z and save again.";
    assert_eq!(window.lines()[0], said);
}

/// One of our own files is damaged: the old workbook cannot be compared with anything any more. It is kept, and she is told so.
#[test]
fn damaged_notes_cost_nobody_a_workbook() {
    for name in ["note.json", "original.csv", "file.json"] {
        let pc = pc_with_an_unwritten_price();
        let old = pc.read(WORKBOOK).unwrap();
        pc.write(folder_of(CSV).join(name), "{");
        let window = open(&pc);
        assert_eq!(window.page.name, "waiting", "{name}");
        let said = "The old Excel file is kept.";
        assert!(window.lines().iter().any(|line| line == said), "{name}");
        assert!(work::is_somewhere(&pc, &old), "{name}");
    }
}

/// Our note about the CSV is damaged, and another program has written it. Nobody can say that this one is ours, so the window says that it was changed.
#[test]
fn damaged_notes_do_not_make_a_foreign_csv_ours() {
    for (csv, is_ours) in [(SHOP.as_bytes(), true), (FOREIGN, false)] {
        let pc = pc_with_an_unwritten_price();
        pc.open(WORKBOOK, EXCEL, Hold::Firm);
        pc.write(folder_of(CSV).join("state.json"), "{");
        pc.write(CSV, csv);
        let window = open(&pc);
        assert_eq!(window.page.name == "changed-3", is_ours);
        let changed = "products.csv was changed in the meantime";
        assert_eq!(window.lines().iter().any(|line| line == changed), !is_ours);
        let mut office = Office::of(&pc, CSV, window);
        office.types(&[(2, 3, price("3.5"))]);
        let name = if is_ours { "changed-3" } else { "conflict" };
        assert_eq!(office.name(), name);
        assert_eq!(pc.read(CSV).unwrap(), csv);
    }
}

// ---- what `waiting` says

#[test]
fn what_a_person_has_to_know_stands_below_the_headline() {
    let pc = pc_with("no,code\n0417,00012\n0418,00013\n");
    pc.mark(CSV, |file| {
        file.from_the_internet = true;
        file.read_only = true;
    });
    let window = open(&pc);
    let lines = window.lines();
    let has = |part: &str| lines.iter().any(|line| line.contains(part));
    assert!(has("Excel shows a yellow bar"), "{lines:?}");
    assert!(has("The CSV is write-protected"), "{lines:?}");
    assert!(
        has("at least 4 cells would have changed by themselves"),
        "{lines:?}"
    );
    assert!(!has("The columns look as you left them"), "{lines:?}");
    assert!(
        pc.about(WORKBOOK).unwrap().from_the_internet,
        "Excel is to know it too"
    );
}

/// She clicks on the number of cells and sees which ones. The list can be copied.
#[test]
fn what_excel_alone_would_have_done_can_be_read() {
    let pc = pc_with("no,code\n0417,00012\n0418,00013\n");
    let mut window = open(&pc);
    window.press(id::DAMAGE);
    assert_eq!(window.page.name, "damage");
    let rows = window.rows();
    assert_eq!(rows[1][1..], ["4", "0417", "417"], "{rows:?}");
    window.press(id::COPY);
    let [Act::Copy(copied)] = &window.acts[..] else {
        panic!("{:?}", window.acts);
    };
    assert!(copied.contains("\t4\t0417\t417\r\n"), "{copied}");
    window.close();
    assert_eq!(window.page.name, "waiting");
}

// ---- when Excel does not come

#[test]
fn when_excel_is_silent_the_window_says_so_and_waits() {
    let pc = pc_with(SHOP);
    let mut window = open(&pc);
    window.on(Event::NoAnswer);
    assert_eq!(window.page.name, "opening");
    let said =
        "Excel does not answer yet. Is a cell still being edited there? Press Enter in Excel.";
    assert_eq!(window.lines(), [said]);
    assert_eq!(window.page.lines[0].tone, Tone::Warning);
    window.on(Event::Look);
    assert_eq!(window.page.name, "opening", "it is still silent");
    pc.open(WORKBOOK, EXCEL, Hold::Firm);
    window.on(Event::Look);
    assert_eq!(window.page.name, "waiting");
}

#[test]
fn when_excel_cannot_be_started_windows_says_why() {
    let pc = pc_with(SHOP);
    let mut window = open(&pc);
    window.on(Event::NotOpened(1155));
    assert_eq!(window.headline(), "products.csv was not opened");
    let said = "Windows knows no program for Excel files (.xlsx) on this PC. NoMangle needs one.";
    assert_eq!(window.lines()[0], said);
    window.press(id::MAIN);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(asked_for(&window.acts), Some(WORKBOOK.into()));
    window.on(Event::NotOpened(5));
    window.close();
    assert_eq!(window.end, Some(2));
    assert_eq!(pc.read(WORKBOOK), None, "nobody has saved in it");
}

/// Excel has it by now, or she reads the list that stands there before Excel does. Then nobody wants to hear that it was slow.
#[test]
fn what_excel_did_not_do_is_no_news_any_more() {
    let pc = pc_with(SHOP);
    let mut has_it = open(&pc);
    pc.open(WORKBOOK, EXCEL, Hold::Firm);
    has_it.on(Event::Look);
    for late in [Event::NoAnswer, Event::NotOpened(1155)] {
        let page = has_it.page.clone();
        has_it.on(late);
        assert_eq!((&has_it.page, &*has_it.acts), (&page, &[][..]));
    }

    let mut goes_on = open(&pc_with_an_unwritten_price());
    goes_on.press(id::ANSWER);
    goes_on.on(Event::NoAnswer);
    assert_eq!(goes_on.page.name, "changed-3");
}

/// She goes on with old work, and Windows cannot start Excel.
fn old_work_without_excel(pc: &Pc) -> Window {
    let mut window = open(pc);
    window.press(id::ANSWER);
    window.on(Event::NotOpened(1155));
    assert_eq!(window.headline(), "products.csv was not opened");
    window
}

/// What is not written stands behind that window, and nobody needs Excel to write it.
#[test]
fn old_work_does_not_go_with_a_window_that_speaks_of_excel() {
    let pc = pc_with_an_unwritten_price();
    let mut window = old_work_without_excel(&pc);
    window.close();
    assert_eq!((window.page.name, window.end), ("changed-3", None));
    window.close();
    assert_eq!(window.page.name, "close-unwritten");
    window.press(id::MAIN);
    assert_eq!(window.page.name, "written");
    let dearer = SHOP.replace("3.00", "3.50");
    assert_eq!(pc.read(CSV).unwrap(), dearer.as_bytes());
    window.close();
    assert_eq!(window.end, Some(0));
}

#[test]
fn a_workbook_that_she_opens_by_hand_is_open() {
    let pc = pc_with_an_unwritten_price();
    let mut window = old_work_without_excel(&pc);
    pc.open(WORKBOOK, EXCEL, Hold::Firm);
    window.on(Event::Look);
    assert_eq!(window.page.name, "changed-3");
}

/// She was faster than Windows. The window for a CSV that was not opened says that it was not touched, and that is not true any more.
#[test]
fn excel_can_be_late_with_its_no() {
    let safe = "The file was not touched.";
    let why = "Windows knows no program for Excel files (.xlsx) on this PC. NoMangle needs one.";
    let goes_on = "You can go on in Excel.";
    let written = |pc: &Pc| {
        let mut window = open(pc);
        window.press(id::ANSWER);
        window.press(id::MAIN);
        window
    };
    let has =
        |window: &Window, line: &str| window.lines().iter().any(|said| said.starts_with(line));

    let pc = pc_with_an_unwritten_price();
    let mut window = written(&pc);
    assert!(has(&window, goes_on), "it is starting");
    window.on(Event::NotOpened(1155));
    assert_eq!(window.page.name, "written");
    assert!(has(&window, why) && !has(&window, safe) && !has(&window, goes_on));
    window.press(id::UNDO);
    window.press(id::MAIN);
    assert_eq!(window.page.name, "undone");
    assert!(!has(&window, why), "that was said");

    let pc = pc_with_an_unwritten_price();
    let mut window = written(&pc);
    window.press(id::UNDO);
    window.press(id::MAIN);
    window.on(Event::NotOpened(1155));
    assert_eq!(window.page.name, "undone");
    assert!(has(&window, why) && !has(&window, safe));
    window.close();
    assert_eq!(window.end, Some(4), "her price is in no CSV now");

    // what is in danger comes first
    let pc = pc_with_an_unwritten_price();
    pc.at("swap products.csv", Break::Lost);
    pc.at("place products.csv", Break::Error(Trouble::Network));
    let mut window = written(&pc);
    assert_eq!((window.page.name, pc.read(CSV)), ("lost", None));
    let page = window.page.clone();
    window.on(Event::NotOpened(1155));
    assert_eq!(window.page, page);
    window.press(id::MAIN);
    assert_eq!(window.page.name, "undone");
    assert_eq!(pc.read(CSV).unwrap(), SHOP.as_bytes());
}

/// She has opened it by hand and closed it again before our window has looked. The click for "Try again" does not mean the list behind it.
#[test]
fn a_click_on_try_again_never_writes() {
    let pc = pc_with_an_unwritten_price();
    let mut window = old_work_without_excel(&pc);
    let turn = window.page.turn;
    window.on(Event::Closed);
    window.on(Event::Press(turn, id::MAIN));
    assert_eq!(pc.read(CSV).unwrap(), SHOP.as_bytes());
}

/// One window has one CSV. Whoever drops another file on it opens nothing, and a click that is on its way still counts.
#[test]
fn a_window_that_has_a_csv_opens_no_other_one() {
    let asks_for_letters = Pc::new();
    asks_for_letters.write(CSV, KISS);
    for pc in [pc_with(SHOP), asks_for_letters] {
        let mut window = open(&pc);
        let page = window.page.clone();
        let other = Event::Open("C:/Users/Sara/Documents/staff.csv".into());
        assert_eq!(window.session.busy(&other), None);
        window.on(other);
        assert_eq!((&window.page, &*window.acts), (&page, &[][..]));
    }
}

// ---- from the first window

#[test]
fn a_file_that_was_picked_is_opened_in_the_same_window() {
    let pc = pc_with(SHOP);
    let mut window = Window::start(&pc);
    window.on(Event::Open(CSV.into()));
    assert_eq!(window.page.name, "waiting");
    assert_eq!(asked_for(&window.acts), Some(WORKBOOK.into()));
}

/// She has picked the wrong file. The program does not go away for that.
#[test]
fn when_it_cannot_be_opened_the_first_window_comes_back() {
    let pc = pc_with(SHOP);
    pc.write("C:/Users/Sara/Documents/empty.csv", "");
    let mut window = Window::start(&pc);
    window.on(Event::Open("C:/Users/Sara/Documents/empty.csv".into()));
    assert_eq!(window.headline(), "empty.csv was not opened");
    window.close();
    assert_eq!((window.end, window.page.name), (None, "first"));
    window.on(Event::Open(CSV.into()));
    assert_eq!(window.page.name, "waiting");
}

#[test]
fn a_double_click_in_the_list_of_files_opens_one() {
    let pc = work::pc_with_versions();
    let mut window = Window::start(&pc);
    assert_eq!(window.page.name, "home");
    window.select(0);
    window.press(id::LIST);
    assert_eq!(window.page.name, "waiting");
}

#[test]
fn the_sample_is_a_csv_like_every_other() {
    for (lang, name) in [(Lang::En, "sample-products.csv"), (Lang::Ar, "")] {
        let pc = Pc::new();
        let mut window = Window::start_with(&pc, Some(lang));
        window.press(id::SAMPLE);
        assert_eq!(window.page.name, "waiting");
        let workbook = asked_for(&window.acts).unwrap();
        let workbook = workbook.to_string_lossy().into_owned();
        assert!(workbook.contains(name), "{workbook}");
        assert!(window.has(id::DAMAGE), "it shows what Excel alone would do");
    }
}

/// `--lang` holds for one start, and it does not change what stands in the settings.
#[test]
fn a_wished_language_holds_for_this_start_only() {
    let pc = pc_with(SHOP);
    let window = Window::open(pc.start(), CSV, Some(Lang::Ar));
    assert_eq!(window.lang, Some(Lang::Ar));
    drop(window);
    assert_eq!(open(&pc).lang, Some(Lang::En));
}

// ---- an ending of the last time that was bad

/// The swap of the last writing broke off and nothing stands under the name of the CSV. The first thing is to bring the old file home.
#[test]
fn a_csv_that_is_lost_comes_home_before_anything_else() {
    let pc = pc_with_a_csv();
    pc.run(|world| {
        let (mut folder, _) = work::start(&world, CSV).unwrap();
        pc.at("swap products.csv", Break::Gone);
        work::write(&world, &mut folder, work::TWO)
    });
    assert_eq!(pc.read(CSV), None, "this test needs a lost CSV");
    pc.guard("C:/Users/Sara/Documents", Trouble::NoRight);
    let mut window = open(&pc);
    assert_eq!(window.page.name, "lost");
    window.press(id::MAIN);
    assert_eq!(window.page.name, "lost", "the folder is still protected");
    assert!(window.page.lines.len() > 1, "and it says why");
    pc.unguard();
    window.press(id::MAIN);
    assert_eq!(window.page.name, "waiting");
    assert_eq!(pc.read(CSV).unwrap(), ONE);
    assert_eq!(asked_for(&window.acts), Some(WORKBOOK.into()));
}

/// It was lost by a writing. What she had wanted to write is still in the workbook, so that is asked next.
#[test]
fn when_the_csv_is_home_she_is_asked_about_her_work() {
    let pc = pc_with(SHOP);
    pc.run(|world| {
        let mut office = Office::of(&pc, CSV, Window::open(world, CSV, None));
        office.types(&[(2, 3, price("3.5"))]);
        pc.at("swap products.csv", Break::Gone);
        office.writes();
    });
    pc.switch_on();
    pc.guard("C:/Users/Sara/Documents", Trouble::NoRight);
    let mut window = open(&pc);
    assert_eq!((window.page.name, pc.read(CSV)), ("lost", None));
    pc.unguard();
    window.press(id::MAIN);
    assert_eq!(window.page.name, "again");
    assert_eq!(pc.read(CSV).unwrap(), SHOP.as_bytes());
}
