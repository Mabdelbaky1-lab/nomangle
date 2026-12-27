//! What happens after what: the tables of the design, line by line. Here are the windows before a CSV is open.

mod checks;
mod fake;
mod window;
mod work;

use std::path::Path;

use fake::{Break, EXCEL, HOME, Hold, Pc};
use nomangle_flow::folder::Place;
use nomangle_flow::home::Home;
use nomangle_flow::page::{Page, Tone, id};
use nomangle_flow::session::{Act, Event};
use nomangle_flow::start::{Next, Start};
use nomangle_flow::texts::{Words, size, unframed};
use nomangle_flow::world::{Lang, Stands, Trouble};
use window::Window;
use work::*;

const NORTH: &str = "C:/Users/Sara/Documents/north/products.csv";

/// `products.csv` with two earlier versions, and another one that was opened later and never written.
fn pc_with_two_files() -> Pc {
    let pc = pc_with_versions();
    pc.write(NORTH, ONE);
    pc.clock("2026-12-26T10:30:00");
    pc.run(|world| {
        let (mut folder, _) = start(&world, NORTH).unwrap();
        folder.close(&world);
        take(&world, CSV).unwrap().seen(&world, SAVED, true);
    });
    pc.clock("2026-12-26T11:00:00");
    pc
}

/// The line of a file in `home`, by its first letters in the last column but one.
fn line_of_products(window: &Window) -> usize {
    let is_it = |row: &Vec<&str>| row[1] != "not yet";
    window.rows().iter().position(is_it).unwrap()
}

/// Another window of ours can take it.
fn is_free(pc: &Pc, csv: &str) -> bool {
    let other = pc.start();
    Home(&other).take(Path::new(csv)).unwrap().is_some()
}

fn log_of(pc: &Pc) -> String {
    let log = pc.read(Path::new(HOME).join("log.txt")).unwrap_or_default();
    String::from_utf8(log).unwrap()
}

fn entries(pc: &Pc) -> Vec<String> {
    let mut steps = pc.steps();
    steps.retain(|step| step.starts_with("entry "));
    steps
}

// ---- the first start

#[test]
fn as_long_as_nothing_was_opened_the_first_window_comes_and_leaves_no_trace() {
    let pc = pc_with_a_csv();
    let before = everything(&pc);
    let mut window = Window::start(&pc);
    assert_eq!((window.page.name, window.lang), ("first", Some(Lang::En)));
    assert_eq!(window.is_ticked(), Some(true));
    assert_eq!(window.acts, []);
    window.press(id::WHAT_CHANGES);
    assert_eq!(window.page.name, "pc");
    window.press(id::HARMLESS);
    assert_eq!(window.page.name, "first");
    window.close();
    assert_eq!(window.end, Some(0));
    assert_eq!((everything(&pc), entries(&pc)), (before, vec![]));
    assert!(!pc.has_folder(HOME));
}

#[test]
fn nothing_is_written_into_windows_before_one_of_the_two_big_buttons() {
    let pc = Pc::new();
    let mut window = Window::start(&pc);
    for _ in 0..2 {
        window.tick();
        window.on(Event::Language(Lang::En));
        window.on(Event::Look);
        assert_eq!(entries(&pc), [""; 0]);
    }
    window.press(id::OPEN);
    assert_eq!(window.acts, [Act::PickFile]);
    assert_eq!(entries(&pc), ["entry on"]);
    assert!(pc.has_entry());
    window.press(id::OPEN);
    assert_eq!(window.acts, [Act::PickFile]);
    assert_eq!(entries(&pc), ["entry on"], "it is there already");
}

#[test]
fn without_the_tick_nothing_is_written_at_all() {
    let pc = Pc::new();
    let mut window = Window::start(&pc);
    window.tick();
    assert_eq!(window.is_ticked(), Some(false));
    window.press(id::OPEN);
    assert_eq!(window.acts, [Act::PickFile]);
    let world = pc.start();
    let mut start = Start::new(&world, EN);
    start.on(&world, EN, &Event::Tick(0, false));
    let next = start.on(&world, EN, &Event::Press(0, id::SAMPLE));
    assert!(matches!(next, Next::Open(_)));
    assert_eq!(entries(&pc), [""; 0]);
}

/// A program that was started inside a .zip is gone tomorrow, and Downloads are cleaned up one day.
#[test]
fn where_the_program_stands_decides_about_the_entry() {
    let pc = Pc::new();
    pc.set(|settings| settings.stands = Stands::Temporary);
    let mut window = Window::start(&pc);
    assert_eq!(window.is_ticked(), None);
    window.press(id::OPEN);
    assert_eq!(window.acts, [Act::PickFile]);
    window.press(id::WHAT_CHANGES);
    assert_eq!(window.is_ticked(), None);
    window.on(Event::Tick(window.page.turn, true)); // a click on a box that is not there any more
    // the entry of the copy that she has unpacked stays where it is
    pc.set(|settings| settings.menu_entry = true);
    Window::start(&pc).press(id::OPEN);
    assert_eq!(entries(&pc), [""; 0]);

    pc.set(|settings| settings.menu_entry = false);
    pc.set(|settings| settings.stands = Stands::Downloads);
    let window = Window::start(&pc);
    assert_eq!(window.is_ticked(), Some(true));
    assert!(window.page.small[0].text.contains("Downloads folder"));
}

/// From the Microsoft Store Windows shows the entry, on Windows 11 in the first menu. The box is there too, because not everybody wants one.
#[test]
fn from_the_store_the_words_are_others() {
    let pc = Pc::new();
    pc.set(|settings| settings.stands = Stands::Store);
    pc.set(|settings| settings.menu_entry = true);
    let mut window = Window::start(&pc);
    assert_eq!(window.is_ticked(), Some(true));
    assert!(window.page.small.is_empty());
    let label = window.page.tick.as_ref().map(|tick| tick.text.clone());
    assert!(!label.unwrap().contains("more options"));
    window.press(id::WHAT_CHANGES);
    let said: Vec<&str> = window.page.lines.iter().map(|line| &*line.text).collect();
    assert!(!said.concat().contains("installation"), "{said:?}");
    assert_eq!(entries(&pc), [""; 0], "it is there already");
    window.on(Event::Tick(window.page.turn, false));
    assert_eq!(window.is_ticked(), Some(false));
    assert_eq!(entries(&pc), ["entry off"]);
    window.press(id::REMOVE);
    window.press(id::MAIN);
    assert_eq!(window.page.name, "removed");
    assert!(window.page.headline.contains("Uninstall"));
}

/// Somebody had the .exe from GitHub before. Its entry stays, the box of this program is not about it, and nobody would know why there are two.
#[test]
fn an_entry_that_is_not_ours_is_told_and_the_way_to_take_it_away() {
    let pc = Pc::new();
    pc.set(|settings| settings.stands = Stands::Store);
    pc.set(|settings| settings.another_entry = true);
    let told = |window: &Window| {
        let texts = window.page.small.iter().chain(&window.page.lines);
        let mut texts = texts.map(|line| nomangle_flow::texts::unframed(&line.text));
        texts.any(|line| line.contains("stands in the right-click menu twice"))
    };
    let mut window = Window::start(&pc);
    assert!(window.page.name == "first" && told(&window));
    window.press(id::WHAT_CHANGES);
    assert!(window.page.name == "pc" && told(&window));
    window.press(id::REMOVE);
    assert!(!told(&window));
    pc.set(|settings| settings.another_entry = false);
    assert!(!told(&Window::start(&pc)));
}

/// The menu of Windows 11 is a short one. Somebody who has said yes and does not find the command there must know where it is.
#[test]
fn the_box_says_where_the_command_stands() {
    let pc = Pc::new();
    let mut window = Window::start(&pc);
    let wanted = "Show “Edit with NoMangle” when I right-click a CSV file (on Windows 11 under “Show more options”)";
    let label = |window: &Window| {
        let tick = window.page.tick.as_ref();
        tick.map(|tick| nomangle_flow::texts::unframed(&tick.text))
    };
    assert_eq!(label(&window).as_deref(), Some(wanted));
    window.press(id::WHAT_CHANGES);
    assert_eq!(window.page.name, "pc");
    assert_eq!(label(&window).as_deref(), Some(wanted));
}

#[test]
fn when_windows_refuses_the_entry_the_window_says_so_and_the_next_press_goes_on() {
    let pc = Pc::new();
    let mut window = Window::start(&pc);
    let lines = window.lines();
    pc.at("entry on", Break::Error(Trouble::Other(5)));
    window.press(id::OPEN);
    assert_eq!(
        window.acts,
        [],
        "the box for files would stand above the reason"
    );
    let said = window.lines().split_off(lines.len());
    assert_eq!(said[0], "The right-click menu could not be changed.");
    assert!(said[1].ends_with("(5)"), "{said:?}");
    assert_eq!(window.is_ticked(), Some(false));
    window.press(id::OPEN);
    assert_eq!(window.acts, [Act::PickFile]);
    assert_eq!(window.lines(), lines);
}

#[test]
fn the_sample_lies_in_our_folder_and_is_opened_from_there() {
    let pc = Pc::new();
    let world = pc.start();
    let mut start = Start::new(&world, EN);
    let next = start.on(&world, EN, &Event::Press(0, id::SAMPLE));
    let sample = Path::new(HOME).join("sample-products.csv");
    assert_eq!(next, Next::Open(sample.clone()));
    assert!(pc.read(sample).is_some());
    assert!(pc.has_entry(), "this is one of the two big buttons");

    let pc = Pc::new();
    pc.guard("C:/Users/Sara", Trouble::NoRight);
    let mut window = Window::start(&pc);
    window.press(id::SAMPLE);
    let said = window.lines().split_off(1);
    assert_eq!(
        said,
        ["NoMangle cannot write into its own folder: C:/Users/Sara/NoMangle"]
    );
}

#[test]
fn a_file_that_is_dropped_on_the_window_is_opened_and_changes_nothing_else() {
    for pc in [pc_with_a_csv(), pc_with_two_files()] {
        let world = pc.start();
        let mut start = Start::new(&world, EN);
        let before = everything(&pc);
        let next = start.on(&world, EN, &Event::Open(CSV.into()));
        assert_eq!(next, Next::Open(CSV.into()));
        assert_eq!((everything(&pc), entries(&pc)), (before, vec![]));
    }
}

/// The window can stand at a question about just this file.
#[test]
fn a_dropped_file_closes_the_question_and_can_be_opened() {
    let pc = pc_with_versions();
    let world = pc.start();
    let mut start = Start::new(&world, EN);
    start.on(&world, EN, &Event::Press(0, id::UNDO));
    assert_eq!(start.page(&world, EN).name, "undo");
    assert!(!is_free(&pc, CSV));
    let next = start.on(&world, EN, &Event::Open(CSV.into()));
    assert_eq!(next, Next::Open(CSV.into()));
    assert_eq!(start.page(&world, EN).name, "home");
    assert!(is_free(&pc, CSV));

    let window = Window::start(&pc);
    let opening = window.session.busy(&Event::Open(CSV.into())).unwrap();
    assert_eq!(opening.name, "opening");
    assert!(unframed(&opening.headline).contains("products.csv"));
}

// ---- later starts

#[test]
fn later_the_files_stand_there_and_the_one_that_was_used_last_is_the_first() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    assert_eq!(window.page.name, "home");
    assert_eq!(
        window.rows(),
        [
            ["products.csv", "not yet", "", "asks"],
            ["products.csv", "Today at 09:20", "1 cell changed", "asks"],
        ]
    );
    // meanwhile somebody has made the entry in another window
    pc.set(|settings| settings.menu_entry = true);
    window.press(id::OPEN);
    assert_eq!(window.acts, [Act::PickFile]);
    assert_eq!(entries(&pc), [""; 0], "nobody is asked in this window");
    window.close();
    assert_eq!(window.end, Some(0));
}

/// Which of the two is meant can be seen by its folder, and the double click opens this one.
#[test]
fn the_marked_line_is_the_one_that_is_meant() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    assert!(!window.has(id::UNDO), "it was never written");
    let line = line_of_products(&window);
    let turn = window.page.turn;
    window.select(line);
    assert!(window.has(id::UNDO));
    assert_eq!(window.page.list.as_ref().unwrap().selected, Some(line));
    // the second click comes before the window has got its new page
    let double_click = Event::Press(turn, id::LIST);
    let opening = window.session.busy(&double_click).unwrap();
    assert_eq!(opening.name, "opening");

    let world = pc.start();
    for (line, csv) in [(0, NORTH), (1, CSV)] {
        let mut start = Start::new(&world, EN);
        start.on(&world, EN, &Event::Select(0, line));
        let next = start.on(&world, EN, &Event::Press(0, id::LIST));
        assert_eq!(next, Next::Open(csv.into()));
    }
}

/// The newest fifty, and nothing behind them can be marked.
#[test]
fn a_line_that_is_not_there_cannot_be_marked() {
    let pc = Pc::new();
    pc.run(|world| {
        for number in 10..70 {
            pc.clock(&format!("2026-12-26T09:{:02}:00", number - 10));
            let csv = format!("C:/Users/Sara/Documents/{number}.csv");
            pc.write(&csv, ONE);
            start(&world, &csv).unwrap();
        }
    });
    let mut window = Window::start(&pc);
    let rows = window.rows();
    assert_eq!(
        (rows.len(), rows[0][0], rows[49][0]),
        (50, "69.csv", "20.csv")
    );
    window.select(49);
    let page = window.page.clone();
    window.select(50);
    assert_eq!(window.page, page);
}

#[test]
fn the_box_belongs_to_the_marked_file_and_is_kept() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    let line = line_of_products(&window);
    window.select(line);
    window.tick();
    assert_eq!(window.is_ticked(), Some(true));
    assert_eq!(window.rows()[line][3], "does not ask");
    window.select(1 - line);
    assert_eq!(window.is_ticked(), Some(false));
    assert!(is_free(&pc, CSV));

    let mut later = Window::start(&pc);
    later.select(line);
    assert_eq!(later.is_ticked(), Some(true));
    later.tick();
    assert_eq!(later.rows()[line][3], "asks");
}

#[test]
fn a_box_that_cannot_be_kept_stays_as_it_was_and_the_window_says_why() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    let line = line_of_products(&window);
    window.select(line);
    let other = pc.start();
    take(&other, CSV).unwrap();
    window.tick();
    assert_eq!(window.is_ticked(), Some(false));
    let still_open = "products.csv is still open in Excel. Save and close it first.";
    assert_eq!(window.lines()[1..], [still_open]);
    drop(other);

    pc.at("over file.json", Break::Error(Trouble::Full));
    window.tick();
    assert_eq!(window.is_ticked(), Some(false));
    assert!(window.lines()[1].starts_with("NoMangle cannot write into its own folder: "));
    assert_eq!(window.lines()[2], "There is not enough space on the disk.");
    window.tick();
    assert_eq!((window.is_ticked(), window.lines().len()), (Some(true), 1));
}

/// Meanwhile another window of ours has done something.
#[test]
fn a_window_that_comes_to_the_front_shows_the_files_as_they_are_now() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    let line = line_of_products(&window);
    window.select(line);
    let turn = window.page.turn;
    window.on(Event::Look);
    assert_eq!(window.page.turn, turn, "nothing is new");

    pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        folder.load(&world).unwrap();
        folder.undo(&world, None).unwrap();
    });
    window.on(Event::Look);
    assert_eq!(
        window.rows()[0],
        [
            "products.csv",
            "Today at 11:00",
            "earlier version brought back",
            "asks"
        ]
    );
    let list = window.page.list.as_ref().unwrap();
    assert_eq!(list.selected, Some(0), "the same file is marked");

    for csv in [CSV, NORTH] {
        pc.run(|world| Home(&world).forget(&take(&world, csv).unwrap()).unwrap());
    }
    window.on(Event::Look);
    assert_eq!(window.page.name, "first");
    assert_eq!(window.is_ticked(), Some(false), "there is no entry");
}

/// She has read why it was not possible, has closed Excel and comes back. The reason is still what this question is about.
#[test]
fn a_question_that_comes_to_the_front_stays_as_it_was() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    window.press(id::UNDO);
    pc.open(CSV, EXCEL, Hold::Firm);
    window.press(id::MAIN);
    let page = window.page.clone();
    assert_eq!(page.lines.len(), 2);
    pc.run(|world| {
        let north = take(&world, NORTH).unwrap();
        Home(&world).forget(&north).unwrap();
    });
    window.on(Event::Look);
    assert_eq!(window.page, page);
}

// ---- undo from the list of files

#[test]
fn undo_asks_which_version_and_brings_it_back() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    window.press(id::UNDO);
    assert_eq!(window.page.name, "undo");
    let choices = window.page.choices.iter();
    let choices: Vec<String> = choices.map(|one| unframed(&one.text)).collect();
    assert_eq!(
        choices,
        [
            "Today at 09:20, before 1 change",
            "Yesterday at 14:30, the file as you opened it the first time",
        ]
    );
    assert!(!is_free(&pc, CSV), "nobody may write it now");
    window.choose(1);
    let busy = window
        .session
        .busy(&Event::Press(window.page.turn, id::MAIN));
    let busy = busy.unwrap();
    assert_eq!(
        unframed(&busy.lines[0].text),
        "products.csv is being saved…"
    );
    window.press(id::MAIN);
    assert_eq!(pc.read(CSV).unwrap(), ONE);
    assert_eq!(window.page.name, "undone");
    let head = "products.csv is as it was yesterday at 14:30";
    assert_eq!(window.headline(), head);
    window.press(id::SHOW_IN_FOLDER);
    assert_eq!(window.acts, [Act::ShowInFolder(CSV.into())]);

    // this step can be taken back too. It writes, so it asks like the first one, and the version from a moment ago is chosen
    window.press(id::UNDO);
    assert_eq!((window.page.name, window.page.chosen), ("undo", 0));
    let newest = unframed(&window.page.choices[0].text);
    assert_eq!(
        newest,
        "Today at 11:00, before an earlier version was brought back"
    );
    assert_eq!(pc.read(CSV).unwrap(), ONE, "nothing is written by a link");
    window.press(id::MAIN);
    assert_eq!(pc.read(CSV).unwrap(), THREE);
    assert_eq!(
        window.headline(),
        "products.csv is as it was today at 11:00"
    );
    assert_eq!(log_of(&pc).matches(" undone\r\n").count(), 2);

    window.close();
    assert_eq!(window.page.name, "home");
    assert_eq!(window.rows()[0][2], "earlier version brought back");
    assert!(is_free(&pc, CSV));
}

#[test]
fn who_says_cancel_has_changed_nothing() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    let home = window.page.clone();
    let before = everything(&pc);
    for question in [id::UNDO, id::FORGET, id::WHAT_CHANGES] {
        window.press(question);
        assert_ne!(window.page.name, "home");
        window.close();
        let page = Page {
            turn: home.turn,
            ..window.page.clone()
        };
        assert_eq!(page, home);
        assert!(is_free(&pc, CSV));
    }
    assert_eq!(everything(&pc), before);
}

#[test]
fn while_another_window_has_the_file_undo_and_delete_change_nothing() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    let other = pc.start();
    take(&other, CSV).unwrap();
    let before = everything(&pc);
    for question in [id::UNDO, id::FORGET] {
        window.press(question);
        assert_eq!(window.page.name, "home");
        let still_open = "products.csv is still open in Excel. Save and close it first.";
        assert_eq!(window.lines()[1..], [still_open]);
        window.select(line_of_products(&window));
        assert_eq!(window.lines().len(), 1, "the next click takes it away");
    }
    assert_eq!(everything(&pc), before);
    drop(other);
    window.press(id::UNDO);
    assert_eq!(window.page.name, "undo");
}

/// The question stays where it is, with the reason below it, so the person can close the other program and press once more.
#[test]
fn undo_says_in_the_same_window_why_it_was_not_possible() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    window.press(id::UNDO);
    pc.open(CSV, EXCEL, Hold::Firm);
    window.press(id::MAIN);
    assert_eq!(window.page.name, "undo");
    let reason = "Microsoft Excel has the CSV open. Close it there and try again.";
    assert_eq!(window.lines()[1..], [reason]);
    assert_eq!(window.page.lines[1].tone, Tone::Warning);
    assert_eq!(pc.read(CSV).unwrap(), THREE);
    pc.close(CSV);
    window.press(id::MAIN);
    assert_eq!((window.page.name, window.page.lines.len()), ("undone", 1));
    assert_eq!(pc.read(CSV).unwrap(), TWO);

    pc.write(CSV, FOREIGN);
    window.press(id::UNDO);
    window.press(id::MAIN);
    assert_eq!(window.page.name, "undo");
    let said = window.lines().split_off(1);
    let newer = "products.csv was changed after NoMangle wrote it, so nothing was brought back.";
    assert_eq!(said[0], newer);
    assert!(said[1].starts_with("The earlier versions are here: "));
    assert_eq!(pc.read(CSV).unwrap(), FOREIGN);
    let log = log_of(&pc);
    let codes: Vec<&str> = log
        .lines()
        .map(|line| line.split_once(' ').unwrap().1)
        .collect();
    assert_eq!(
        codes,
        [
            "stopped why=csv-in-use",
            "undone",
            "stopped why=csv-changed"
        ]
    );
}

/// Our note about the versions is damaged, so nobody knows any more what is what.
#[test]
fn without_a_version_undo_says_so() {
    let pc = pc_with_versions();
    pc.write(folder_of(CSV).join("state.json"), "damaged");
    let mut window = Window::start(&pc);
    let before = everything(&pc);
    window.press(id::UNDO);
    assert_eq!(window.page.name, "home");
    assert_eq!(
        window.lines()[1..],
        ["There is no earlier version of products.csv."]
    );
    assert_eq!(everything(&pc), before);
    assert!(is_free(&pc, CSV));
}

/// The very first version stands on the last line, and it is still the one that she means after a try that did not work.
#[test]
fn the_same_version_is_meant_when_she_tries_again() {
    let pc = pc_with_versions();
    pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        folder.load(&world).unwrap();
        for price in 100..130 {
            let data = format!("no,price\r\n1,{price}.00\r\n");
            write(&world, &mut folder, data.as_bytes()).unwrap();
        }
    });
    let mut window = Window::start(&pc);
    window.press(id::UNDO);
    let versions = window.page.choices.clone();
    assert_eq!(
        versions.len(),
        21,
        "the newest ones, and the very first one"
    );
    window.choose(20);
    for _ in 0..2 {
        pc.open(CSV, EXCEL, Hold::Firm);
        window.press(id::MAIN);
        assert_eq!((window.page.name, window.page.chosen), ("undo", 20));
        assert_eq!(window.page.choices, versions);
        pc.close(CSV);
    }
    window.press(id::MAIN);
    assert_eq!(pc.read(CSV).unwrap(), ONE);
}

/// While the CSV is being written another page can stand there. So a new one comes also when nothing else has changed, or that one would stay for ever.
#[test]
fn a_second_try_with_the_same_end_shows_its_page_again() {
    let pc = pc_with_versions();
    let mut window = Window::start(&pc);
    window.press(id::UNDO);
    pc.open(CSV, EXCEL, Hold::Firm);
    window.press(id::MAIN);
    let first = window.page.clone();
    window.press(id::MAIN);
    let second = window.page.clone();
    assert_ne!(second.turn, first.turn);
    assert_eq!(
        Page {
            turn: first.turn,
            ..second
        },
        first
    );
}

/// Somebody has damaged one of the versions. The others can still be chosen.
#[test]
fn another_version_can_be_chosen_when_one_is_damaged() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    window.press(id::UNDO);
    pc.write(folder_of(CSV).join("backup-0002.csv"), "somebody else");
    window.press(id::MAIN);
    assert_eq!(window.page.name, "undo");
    assert!(window.lines()[1].contains("Choose another one."));
    window.choose(1);
    window.press(id::MAIN);
    assert_eq!(pc.read(CSV).unwrap(), ONE);
}

/// The two worst ends of a writing have one way out, and the folder with the old file.
#[test]
fn after_the_worst_ends_the_old_file_comes_back() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    window.press(id::UNDO);
    pc.at("swap products.csv", Break::Lost);
    pc.at("place products.csv", Break::Error(Trouble::Network));
    window.press(id::MAIN);
    assert_eq!((window.page.name, pc.read(CSV)), ("lost", None));
    window.press(id::SHOW_IN_FOLDER);
    let backup = folder_of(CSV).join("backup-0003.csv");
    assert_eq!(window.acts, [Act::ShowInFolder(backup)]);

    pc.at("place products.csv", Break::Error(Trouble::Network));
    window.press(id::MAIN);
    assert_eq!((window.page.name, pc.read(CSV)), ("lost", None));
    assert!(window.lines()[1].starts_with("The drive or the network folder"));

    // who closes the window finds the way again
    window.close();
    pc.at("place products.csv", Break::Error(Trouble::Network));
    window.press(id::UNDO);
    assert_eq!(window.page.name, "lost");
    window.press(id::MAIN);
    assert_eq!(window.page.name, "undone");
    assert_eq!(
        window.headline(),
        "products.csv is as it was today at 11:00"
    );
    assert_eq!(pc.read(CSV).unwrap(), THREE);

    window.press(id::UNDO);
    pc.after("swap products.csv", |pc| pc.write(CSV, FOREIGN));
    window.press(id::MAIN);
    assert_eq!(window.page.name, "check-after");
    window.press(id::MAIN);
    assert_eq!(window.page.name, "undone");
    assert_eq!(pc.read(CSV).unwrap(), THREE);
}

// ---- delete the copies

#[test]
fn delete_the_copies_asks_first_and_then_only_the_csv_is_left() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    window.press(id::FORGET);
    assert_eq!(window.page.name, "forget");
    assert_eq!(
        window.page.main,
        Some(id::HARMLESS),
        "nothing brings them back"
    );
    assert_eq!(window.lines().len(), 1);
    window.press(id::ANSWER);
    assert_eq!(window.page.name, "home");
    assert_eq!(window.rows().len(), 1);
    assert_eq!(files_of(&pc, CSV), [""; 0]);
    assert_eq!(
        (pc.read(CSV).unwrap(), pc.read(WORKBOOK)),
        (THREE.into(), None)
    );

    window.press(id::FORGET);
    window.press(id::ANSWER);
    assert_eq!(window.page.name, "first", "there is no other file");
    assert_eq!(pc.read(NORTH).unwrap(), ONE);
}

#[test]
fn the_question_says_what_would_be_lost() {
    let pc = pc_with_two_files();
    pc.write(WORKBOOK, "one more change");
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    window.press(id::FORGET);
    let pending = "products.csv has changes that are not written yet.";
    assert_eq!(window.lines()[1..], [pending]);
    window.close();

    pc.delete(CSV);
    window.press(id::FORGET);
    let gone = "The file is not there any more.";
    assert_eq!(window.lines()[1..2], [pending]);
    assert!(window.lines()[2].starts_with(gone), "{:?}", window.lines());
    let mut warnings = window.page.lines[1..].iter();
    assert!(warnings.all(|line| line.tone == Tone::Warning));
    assert_eq!(window.page.main, Some(id::HARMLESS));
}

/// She says yes only to what she has read.
#[test]
fn work_that_is_saved_while_the_question_stands_there_is_said_first() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    window.press(id::FORGET);
    pc.write(WORKBOOK, "one more change");
    let before = everything(&pc);
    window.press(id::ANSWER);
    assert_eq!(window.page.name, "forget");
    let pending = "products.csv has changes that are not written yet.";
    assert_eq!(window.lines()[1..], [pending]);
    assert_eq!(everything(&pc), before);
    window.press(id::ANSWER);
    assert_eq!(window.page.name, "home");
    assert_eq!(pc.read(WORKBOOK), None);
}

#[test]
fn while_excel_has_the_workbook_nothing_is_deleted() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    pc.open(WORKBOOK, EXCEL, Hold::Firm);
    let still_open = "products.csv is still open in Excel. Save and close it first.";
    window.press(id::FORGET);
    assert_eq!(window.page.name, "home");
    assert_eq!(window.lines()[1..], [still_open]);
    assert!(is_free(&pc, CSV));

    pc.close(WORKBOOK);
    window.press(id::FORGET);
    pc.open(WORKBOOK, EXCEL, Hold::Firm); // while the question stands there
    let before = everything(&pc);
    window.press(id::ANSWER);
    assert_eq!(window.page.name, "forget");
    assert_eq!(window.lines()[1..], [still_open]);
    assert_eq!(everything(&pc), before);
    pc.close(WORKBOOK);
    window.press(id::ANSWER);
    assert_eq!(window.rows().len(), 1);
}

// ---- what changes on this PC

#[test]
fn the_entry_can_be_made_and_taken_away_on_any_later_day() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.press(id::WHAT_CHANGES);
    assert_eq!((window.is_ticked(), window.lines().len()), (Some(false), 2));
    window.tick();
    assert!(pc.has_entry());
    assert_eq!((window.is_ticked(), window.lines().len()), (Some(true), 3));
    assert!(window.lines()[1].contains("“Edit with NoMangle”"));
    pc.at("entry off", Break::Error(Trouble::NoRight));
    window.tick();
    assert_eq!(window.is_ticked(), Some(true));
    let refused = "The right-click menu could not be changed.";
    assert_eq!(window.lines()[3], refused);
    window.tick();
    assert!(!pc.has_entry());
    assert_eq!((window.is_ticked(), window.lines().len()), (Some(false), 2));
}

/// Who has said no to the entry behind the link must not get it by the box in the first window, and the other way round.
#[test]
fn both_boxes_for_the_entry_say_the_same() {
    let pc = Pc::new();
    let mut window = Window::start(&pc);
    window.press(id::WHAT_CHANGES);
    window.tick();
    window.tick();
    window.close();
    assert_eq!(
        (window.page.name, window.is_ticked()),
        ("first", Some(false))
    );
    window.press(id::OPEN);
    assert!(!pc.has_entry());
    window.press(id::WHAT_CHANGES);
    window.tick();
    window.close();
    assert_eq!(window.is_ticked(), Some(true));
    window.tick();
    window.press(id::OPEN);
    assert!(!pc.has_entry(), "the box says that it is not wanted");
}

#[test]
fn our_folder_and_the_licences_can_be_looked_at() {
    let pc = Pc::new();
    let mut window = Window::start(&pc);
    window.press(id::WHAT_CHANGES);
    assert!(!window.has(id::SHOW_IN_FOLDER), "there is none yet");
    window.press(id::LICENCES);
    let licences = Path::new(HOME).join("licences.txt");
    assert_eq!(window.acts, [Act::OpenText(licences.clone())]);
    assert!(pc.read(&licences).unwrap().len() > 1000);
    window.press(id::SHOW_IN_FOLDER);
    assert_eq!(window.acts, [Act::ShowFolder(HOME.into())]);

    pc.delete(&licences);
    pc.at("over licences.txt", Break::Error(Trouble::Full));
    window.press(id::LICENCES);
    assert_eq!(window.acts, []);
    let said = window.lines();
    assert_eq!(
        said.last().unwrap(),
        "There is not enough space on the disk."
    );
}

// ---- remove

#[test]
fn remove_asks_and_keeps_the_versions_unless_the_box_is_cleared() {
    for keeps in [true, false] {
        let pc = pc_with_two_files();
        pc.set(|settings| settings.menu_entry = true);
        let mut window = Window::start(&pc);
        window.press(id::WHAT_CHANGES);
        window.press(id::REMOVE);
        assert_eq!(
            (window.page.name, window.is_ticked()),
            ("remove", Some(true))
        );
        window.close();
        assert_eq!(window.page.name, "pc");
        window.press(id::REMOVE);
        if !keeps {
            window.tick();
        }
        window.press(id::MAIN);
        assert_eq!(window.page.name, "removed");
        assert!(!pc.has_entry());
        assert_eq!(is_somewhere(&pc, TWO), keeps);
        assert_eq!(pc.has_folder(HOME), keeps);
        assert_eq!(pc.read(CSV).unwrap(), THREE);
        window.press(id::SHOW_IN_FOLDER);
        let exe = "C:/Users/Sara/Tools/nomangle.exe";
        assert_eq!(window.acts, [Act::ShowInFolder(exe.into())]);
        window.close();
        assert_eq!(window.end, Some(0));
    }
}

/// The box is only there when there is something to keep, and it says how much that is.
#[test]
fn remove_asks_about_the_versions_only_when_there_are_some() {
    let versions = pc_with_two_files();
    let saved = pc_with_a_csv();
    saved.run(|world| {
        start(&world, CSV).unwrap();
        saved.write(WORKBOOK, SAVED);
        take(&world, CSV).unwrap().seen(&world, SAVED, true);
    });
    let new_day = pc_with_versions(); // with a new workbook
    new_day.run(|world| start(&world, CSV).unwrap());
    let only_opened = pc_with_a_csv();
    only_opened.run(|world| start(&world, CSV).unwrap());
    for (pc, has_some) in [
        (versions, true),
        (saved, true),
        (new_day, true),
        (only_opened, false),
        (Pc::new(), false),
    ] {
        let mut window = Window::start(&pc);
        window.press(id::WHAT_CHANGES);
        window.press(id::REMOVE);
        assert_eq!(window.is_ticked(), has_some.then_some(true));
        let kept = pc.run(|world| Home(&world).size_of_versions()).unwrap();
        assert_eq!(kept.is_some(), has_some);
        window.press(id::MAIN);
        assert_eq!(window.page.name, "removed");
        assert_eq!(pc.has_folder(HOME), has_some);
    }
}

#[test]
fn what_nobody_can_say_at_the_moment_is_asked() {
    let pc = pc_with_a_csv();
    pc.run(|world| start(&world, CSV).unwrap());
    let its_files = format!("names {}", folder_of(CSV).file_name().unwrap().display());
    pc.at(&*its_files, Break::Error(Trouble::Other(1117)));
    let kept = pc.run(|world| Home(&world).size_of_versions()).unwrap();
    assert!(kept.is_some());
}

/// Two files with a version each. A workbook that nobody has saved goes, and one with her work in it stays.
#[test]
fn the_box_says_how_much_stays() {
    let long = |price: u32| format!("no,price\r\n1,{price}\r\n{}", "2,1.00\r\n".repeat(2_000));
    for saved in [None, Some("her work ".repeat(5_000))] {
        let pc = pc_with_two_files();
        pc.write(NORTH, long(5));
        pc.run(|world| {
            let (mut folder, workbook) = start(&world, NORTH).unwrap();
            write(&world, &mut folder, long(6).as_bytes()).unwrap();
            if let Some(saved) = &saved {
                pc.write(workbook, saved);
                folder.seen(&world, saved.as_bytes(), true);
            }
        });
        let mut window = Window::start(&pc);
        window.press(id::WHAT_CHANGES);
        window.press(id::REMOVE);
        let kept = pc.run(|world| Home(&world).size_of_versions()).unwrap();
        let kept = kept.unwrap();
        let said = unframed(&window.page.tick.as_ref().unwrap().text);
        assert!(said.contains(&unframed(&size(kept))), "{said}");
        window.press(id::MAIN);
        let files = pc.list(HOME).into_iter();
        let sizes = files.map(|name| pc.read(Path::new(HOME).join(name)).unwrap().len());
        let stayed = sizes.sum::<usize>() as u64;
        assert!(
            kept.abs_diff(stayed) < 1_000,
            "{kept} bytes, and {stayed} stayed"
        );
    }
}

/// Also for somebody who has brought the first version back: her changes stand in the Excel file still, and she does not know that they are in the way.
const WAY_OUT: &str =
    "Open it in NoMangle once more, and write them or choose “Start again from the CSV”.";

#[test]
fn remove_stops_while_something_is_open_or_not_written() {
    let pc = pc_with_two_files();
    pc.write(WORKBOOK, "one more change");
    let mut window = Window::start(&pc);
    window.press(id::WHAT_CHANGES);
    window.press(id::REMOVE);
    let before = everything(&pc);
    window.press(id::MAIN);
    assert_eq!(window.page.name, "remove");
    let pending = "products.csv has changes that are not written yet.";
    assert_eq!(window.lines()[1..], [pending, WAY_OUT]);
    pc.open(WORKBOOK, EXCEL, Hold::Firm);
    window.press(id::MAIN);
    let still_open = "products.csv is still open in Excel. Save and close it first.";
    assert_eq!(window.lines()[1..], [still_open]);
    // the box stays as she has set it
    window.tick();
    window.press(id::MAIN);
    assert_eq!(window.is_ticked(), Some(false));
    assert_eq!(window.lines()[1..], [still_open]);
    assert_eq!(everything(&pc), before);
}

/// The window can still be moved then, and it writes nothing down any more.
#[test]
fn after_remove_nothing_of_ours_comes_back() {
    for keeps in [true, false] {
        let pc = pc_with_two_files();
        let mut window = Window::start(&pc);
        window.on(Event::Moved(PLACE));
        window.press(id::WHAT_CHANGES);
        window.press(id::REMOVE);
        if !keeps {
            window.tick();
        }
        window.press(id::MAIN);
        let left = pc.list(HOME);
        window.on(Event::Moved(PLACE));
        window.on(Event::Look);
        window.close();
        assert_eq!(pc.list(HOME), left);
        assert_eq!(pc.has_folder(HOME), keeps);
    }
}

// ---- the language and the place of the window

#[test]
fn the_window_speaks_the_language_of_windows_until_somebody_chooses_one() {
    let pc = pc_with_two_files();
    pc.set(|settings| settings.language = Lang::Ar);
    let mut window = Window::start(&pc);
    assert_eq!(window.lang, Some(Lang::Ar));
    assert_eq!(
        window.headline(),
        Words(Lang::Ar).t("home.recent.head", &[])
    );
    window.on(Event::Language(Lang::En));
    assert_eq!(window.lang, Some(Lang::En));
    assert_eq!(window.headline(), "Your CSV files");
    assert_eq!(Window::start(&pc).headline(), "Your CSV files");
}

#[test]
fn a_language_behind_the_command_is_only_for_this_start() {
    let pc = pc_with_two_files();
    assert_eq!(Window::start_with(&pc, Some(Lang::Ar)).lang, Some(Lang::Ar));
    let mut window = Window::start(&pc);
    assert_eq!(window.lang, Some(Lang::En));
    window.on(Event::Language(Lang::Ar));
    let mut other = Window::start_with(&pc, Some(Lang::En));
    assert_eq!(other.lang, Some(Lang::En));
    assert_eq!(Window::start(&pc).lang, Some(Lang::Ar));
    // who chooses it in the window wants to keep it, also when it stands there already
    other.on(Event::Language(Lang::En));
    assert_eq!(Window::start(&pc).lang, Some(Lang::En));
}

const PLACE: Place = Place {
    left: 40,
    top: 30,
    width: 800,
    height: 600,
};

#[test]
fn the_window_goes_back_to_its_place() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    assert_eq!(window.acts, [], "nobody has moved it yet");
    window.on(Event::Moved(Place { left: 10, ..PLACE }));
    window.on(Event::Moved(PLACE));
    window.on(Event::Language(Lang::Ar));
    window.close();
    let window = Window::start(&pc);
    assert_eq!(
        (window.lang, &*window.acts),
        (Some(Lang::Ar), &[Act::MoveTo(PLACE)][..])
    );
}

/// Somebody has only looked at the first window and has moved it.
#[test]
fn the_place_alone_is_no_reason_for_a_folder() {
    let pc = Pc::new();
    let mut window = Window::start(&pc);
    window.on(Event::Moved(PLACE));
    window.close();
    assert!(!pc.has_folder(HOME));
}

/// `NOMANGLE_HOME` can lie on a drive of the network. Then nothing can be kept, and the window says it and works all the same.
#[test]
fn our_folder_can_be_out_of_reach() {
    let pc = pc_with_two_files();
    pc.unplug(HOME);
    let mut window = Window::start(&pc);
    assert_eq!(window.page.name, "first");
    let said = window.lines().split_off(1);
    assert!(said[0].starts_with("NoMangle cannot write into its own folder: "));
    assert!(said[1].starts_with("The drive or the network folder"));
    window.on(Event::Language(Lang::Ar));
    assert_eq!(window.lang, Some(Lang::Ar));
    assert_eq!(window.lines().len(), 3, "nobody will know it tomorrow");

    pc.plug_in();
    window.on(Event::Look);
    assert_eq!((window.page.name, window.lines().len()), ("home", 1));
}

// ---- what is too late, and what nobody can mean here

/// A box that is ticked and a version that is chosen say nothing new, so the next click counts at once.
#[test]
fn a_mark_does_not_make_another_page() {
    let mut window = Window::start(&Pc::new());
    let turn = window.page.turn;
    window.tick();
    assert_eq!((window.is_ticked(), window.page.turn), (Some(false), turn));

    let mut window = Window::start(&pc_with_versions());
    window.press(id::UNDO);
    let turn = window.page.turn;
    window.choose(1);
    assert_eq!((window.page.chosen, window.page.turn), (1, turn));
}

#[test]
fn an_event_of_an_older_page_does_nothing() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.select(line_of_products(&window));
    let old = window.page.turn;
    window.press(id::FORGET);
    let page = window.page.clone();
    let before = everything(&pc);
    for event in [
        Event::Press(old, id::HARMLESS),
        Event::Press(old, id::ANSWER),
        Event::Press(old + 7, id::ANSWER),
        Event::Tick(old, true),
        Event::Select(old, 1),
        Event::Choose(old, 1),
        Event::Search(old, "soap".into()),
    ] {
        assert_eq!(window.session.busy(&event), None, "{event:?}");
        window.on(event);
        assert_eq!((&window.page, &*window.acts), (&page, &[][..]));
    }
    assert_eq!(everything(&pc), before);
}

#[test]
fn before_a_csv_is_open_excel_can_say_nothing() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    let page = window.page.clone();
    assert!(!window.has(id::UNDO), "the marked file was never written");
    for event in [
        Event::Press(page.turn, id::UNDO),
        Event::Saved(SAVED.into()),
        Event::Closed,
        Event::NotOpened(1155),
        Event::NoAnswer,
        Event::Press(page.turn, id::MINIMISE),
        Event::Press(page.turn, id::ANSWER),
        Event::Press(page.turn, id::MAIN),
        Event::Search(page.turn, "soap".into()),
        Event::Choose(page.turn, 1),
    ] {
        window.on(event);
        assert_eq!((&window.page, &*window.acts), (&page, &[][..]));
    }
}

#[test]
fn the_language_changes_only_where_it_can_be_chosen() {
    let pc = pc_with_two_files();
    let mut window = Window::start(&pc);
    window.press(id::FORGET);
    let page = window.page.clone();
    window.on(Event::Language(Lang::Ar));
    assert_eq!((window.lang, &window.page), (Some(Lang::En), &page));
    window.close();
    window.on(Event::Language(Lang::Ar));
    assert_eq!(window.lang, Some(Lang::Ar));
}

// ---- a writing that broke off

#[test]
fn every_start_finishes_a_writing_that_broke_off() {
    let pc = pc_with_two_files();
    pc.at("swap products.csv", Break::Gone);
    let cut = pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        folder.load(&world).unwrap();
        folder.undo(&world, None).unwrap();
    });
    assert_eq!((cut, pc.read(CSV)), (None, None));
    Window::start(&pc);
    assert_eq!(pc.read(CSV).unwrap(), THREE);
}
