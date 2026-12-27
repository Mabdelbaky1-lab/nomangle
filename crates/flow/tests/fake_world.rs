//! The PC in memory behaves like a real one. If it were kinder than Windows, every test that stands on it would prove too little.
//!
//! Two witnesses: file 13 of the engine, which was made with the reference program, and what a real Windows answered when it was asked.

mod fake;

use std::path::Path;

use fake::{Break, DOCUMENTS, HOME, Hold, Pc, Program};
use nomangle_core::{Desk, Disk, Stop};
use nomangle_flow::world::{Held, Moment, Trouble, World};
use serde_json::{Value, json};

const CSV: &str = "C:/Users/Sara/Documents/orders.csv";
const DESK: &str = "C:/Users/Sara/NoMangle/desk";
const OLD: &[u8] = b"no,price\r\n1,2.50\r\n";
const NEW: &[u8] = b"no,price\r\n1,3.00\r\n";
const OTHER: &[u8] = b"other";

fn in_documents(name: &str) -> std::path::PathBuf {
    Path::new(DOCUMENTS).join(name)
}

/// The CSV was opened with us, and nothing is written yet.
fn opened() -> Pc {
    let pc = Pc::new();
    pc.write(CSV, OLD);
    pc.run(|world| {
        world.make_folder(Path::new(DESK)).unwrap();
        Desk::open(&world, Path::new(DESK), Path::new(CSV), OLD).unwrap();
    });
    pc.copy()
}

fn write(world: Program) -> Result<bool, Stop> {
    let desk = Desk::load(&world, Path::new(DESK), Path::new(CSV)).unwrap();
    desk.unwrap().write(NEW, None)
}

/// The steps of `load` come before those of the writing.
fn steps_before(pc: &Pc) -> usize {
    let load = |world: Program| drop(Desk::load(&world, Path::new(DESK), Path::new(CSV)));
    pc.steps_of(load).len()
}

fn word(data: Option<Vec<u8>>) -> &'static str {
    match data.as_deref() {
        None => "gone",
        Some(OLD) => "old",
        Some(NEW) => "new",
        Some(OTHER) => "something else",
        Some(_) => "half",
    }
}

fn plan(pc: &Pc, step: usize, way: &str) {
    let way = match way {
        "before" => Break::Before,
        "half" => Break::Half,
        "after" => Break::After,
        "error" => Break::Error(Trouble::NoRight),
        "lost" => Break::Lost,
        "gone" => Break::Gone,
        "vanished" => Break::Vanished,
        "other" => return pc.after(step, |pc| pc.write(CSV, OTHER)),
        other => panic!("file 13 has a new way to break off: {other}"),
    };
    pc.at(step, way);
}

/// One line of file 13, played on this PC.
fn play(opened: &Pc, case: &Value, is_late: bool) -> Value {
    let pc = opened.copy();
    let first = steps_before(&pc);
    let step = case["step"].as_u64().unwrap() as usize;
    if is_late {
        pc.before("swap orders.csv", |pc| pc.write(CSV, OTHER));
    }
    plan(&pc, first + step, case["break"].as_str().unwrap());
    let end = match pc.run(write) {
        None => "cut",
        Some(Ok(true)) => "written",
        Some(Ok(false)) => "same",
        Some(Err(stop)) => stop.code(),
    };
    let mut got = json!({
        "step": step, "at": pc.steps()[first + step - 1], "break": case["break"], "end": end, "csv": word(pc.read(CSV)),
    });
    if case.get("moved away, after the next start").is_some() {
        let pc = pc.copy();
        pc.delete(CSV);
        pc.run(|world| Desk::load(&world, Path::new(DESK), Path::new(CSV)).is_ok());
        got["moved away, after the next start"] = word(pc.read(CSV)).into();
    }
    if case.get("csv after the next start").is_none() {
        return got;
    }
    let backups = pc.run(|world| {
        let desk = Desk::load(&world, Path::new(DESK), Path::new(CSV));
        desk.unwrap().unwrap().state.backups.len()
    });
    got["csv after the next start"] = word(pc.read(CSV)).into();
    if !is_late {
        got["backups after the next start"] = backups.into();
    }
    got
}

#[test]
fn it_breaks_off_like_file_13() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vectors/13-commit.json");
    let file: Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let opened = opened();
    let first = steps_before(&opened);
    let steps = opened.steps_of(write);
    assert_eq!(json!(steps[first..]), file["steps"]);

    for (cases, is_late, count) in [("cases", false, 59), ("late", true, 64)] {
        let cases = file[cases].as_array().unwrap();
        for case in cases {
            assert_eq!(play(&opened, case, is_late), *case);
        }
        assert!(cases.len() >= count);
    }
}

fn trouble<T>(world: &Program, result: std::io::Result<T>) -> Option<Trouble> {
    let error = result.err()?;
    Some(world.trouble(&error, Path::new(CSV)))
}

/// Tries to swap the CSV, and says what came of it and whether everything is as before.
fn swap(pc: &Pc) -> (Option<Trouble>, bool) {
    let before = pc.read(CSV);
    pc.write(in_documents("new"), NEW);
    let world = pc.start();
    let result = world.swap(&in_documents("new"), Path::new(CSV), &in_documents("old"));
    let is_untouched = pc.read(CSV) == before && pc.read(in_documents("new")).is_some();
    (trouble(&world, result), is_untouched)
}

/// The answers of windows-2022 and windows-2025 about `ReplaceFileW`.
#[test]
fn it_swaps_like_a_real_windows() {
    let pc = Pc::new();
    pc.clock("2026-12-24T10:00:00");
    pc.write(CSV, OLD);
    pc.mark(CSV, |file| file.from_the_internet = true);
    pc.write(
        in_documents("old"),
        b"an old backup with this name is no problem",
    );
    pc.clock("2026-12-25T07:00:00");
    assert_eq!(swap(&pc), (None, false));
    let csv = pc.about(CSV).unwrap();
    assert_eq!(
        (csv.data.as_slice(), csv.from_the_internet),
        (NEW, true),
        "the marks stay"
    );
    assert_eq!(
        csv.changed,
        "2026-12-25T07:00:00".parse::<Moment>().unwrap(),
        "the date of the change is new"
    );
    assert_eq!(pc.read(in_documents("old")).unwrap(), OLD);

    let refused = |prepare: fn(&Pc)| {
        let pc = Pc::new();
        pc.write(CSV, OLD);
        prepare(&pc);
        let (trouble, is_untouched) = swap(&pc);
        assert!(
            is_untouched && pc.read(in_documents("old")).is_none(),
            "{trouble:?}"
        );
        trouble
    };
    assert_eq!(
        refused(|pc| pc.mark(CSV, |file| file.read_only = true)),
        Some(Trouble::ReadOnly)
    );
    assert_eq!(
        refused(|pc| pc.mark(CSV, |file| file.own_rights = true)),
        Some(Trouble::OwnRights)
    );
    assert_eq!(
        refused(|pc| pc.mark(CSV, |file| file.second_name = true)),
        Some(Trouble::SecondName)
    );
    assert_eq!(
        refused(|pc| pc.open(CSV, "Notepad", Hold::Firm)),
        Some(Trouble::InUse)
    );
    assert_eq!(
        refused(|pc| pc.guard(DOCUMENTS, Trouble::Protected)),
        Some(Trouble::Protected)
    );
    assert_eq!(refused(|pc| pc.unplug("C:")), Some(Trouble::Network));
}

#[test]
fn what_excel_has_open_can_be_read_and_nothing_else() {
    let pc = Pc::new();
    let book = Path::new(HOME).join("orders.csv.xlsx");
    pc.write(&book, b"PK");
    let world = pc.start();
    assert_eq!((world.held(&book), world.holder(&book)), (Held::No, None));
    pc.open(&book, fake::EXCEL, Hold::Firm);
    assert_eq!(
        (world.held(&book), world.holder(&book).as_deref()),
        (Held::Yes, Some(fake::EXCEL))
    );
    assert_eq!(world.read(&book).unwrap(), b"PK");
    assert_eq!(trouble(&world, world.remove(&book)), Some(Trouble::InUse));
    assert_eq!(
        trouble(&world, world.place(&book, &in_documents("away"))),
        Some(Trouble::InUse)
    );
    assert_eq!(
        trouble(&world, world.remove_folder(Path::new(HOME))),
        Some(Trouble::InUse)
    );
    pc.open(&book, fake::EXCEL, Hold::Shut);
    assert_eq!(trouble(&world, world.read(&book)), Some(Trouble::InUse));
    pc.switch_on();
    assert_eq!(world.held(&book), Held::No);
    world.remove(&book).unwrap();
    pc.set(|settings| settings.knows_who_holds = false);
    assert_eq!(world.held(&book), Held::Unknown);
}

#[test]
fn a_name_is_taken_or_free_whatever_letters_it_has() {
    let pc = Pc::new();
    pc.write(CSV, OLD);
    pc.write(in_documents("temp"), NEW);
    let world = pc.start();
    let large = in_documents("ORDERS.CSV");
    assert!(world.there(&large) && world.same_file(&large, Path::new(CSV)));
    assert!(world.new_file(&large, NEW).is_err());
    assert!(world.place(&in_documents("temp"), &large).is_err());
    assert_eq!(pc.read(CSV).unwrap(), OLD);
    world.over(&in_documents("temp"), &large).unwrap();
    assert_eq!(pc.read(CSV).unwrap(), NEW);
    assert_eq!(pc.list(DOCUMENTS), ["ORDERS.CSV"]);
    let nowhere = Path::new("C:/Users/Sara/Nowhere/orders.csv");
    assert_eq!(
        trouble(&world, world.new_file(nowhere, NEW)),
        Some(Trouble::Gone)
    );
    assert_eq!(trouble(&world, world.names(nowhere)), Some(Trouble::Gone));
}

#[test]
fn a_network_folder_has_two_ways_and_can_be_gone() {
    let pc = Pc::new();
    pc.connect("U:", "//server/lists");
    let (long, short) = (
        Path::new("//server/lists/orders.csv"),
        Path::new("U:/orders.csv"),
    );
    pc.write(long, OLD);
    let world = pc.start();
    assert_eq!(world.read(short).unwrap(), OLD);
    assert!(world.same_file(long, short) && world.claim(short));
    let other = pc.start();
    assert!(!other.claim(Path::new("u:/ORDERS.csv")), "the same letters");
    assert!(other.claim(long), "a claim knows only letters");
    pc.unplug("//server/lists");
    assert_eq!(trouble(&world, world.read(short)), Some(Trouble::Network));
    assert!(!world.there(long) && !world.same_file(long, short));
    pc.plug_in();
    assert_eq!(world.read(long).unwrap(), OLD);
}

#[test]
fn a_full_disk_keeps_the_part_that_fits() {
    let pc = Pc::new();
    pc.write(CSV, OLD);
    pc.leave_room(Some(4));
    let world = pc.start();
    assert_eq!(
        trouble(&world, world.new_file(&in_documents("new"), NEW)),
        Some(Trouble::Full)
    );
    assert_eq!(pc.read(in_documents("new")).unwrap(), &NEW[..4]);
    world.remove(Path::new(CSV)).unwrap();
    world.append(&in_documents("log"), "fits").unwrap();
    assert_eq!(pc.read(in_documents("log")).unwrap(), b"fits");
}

#[test]
fn a_file_in_the_cloud_is_seen_and_cannot_be_read() {
    let pc = Pc::new();
    pc.write(CSV, OLD);
    pc.mark(CSV, |file| file.only_in_the_cloud = true);
    let world = pc.start();
    assert_eq!(world.stamp(Path::new(CSV)).unwrap().size, OLD.len() as u64);
    assert_eq!(
        trouble(&world, world.read(Path::new(CSV))),
        Some(Trouble::Cloud)
    );
}

#[test]
fn every_change_can_be_seen_from_outside() {
    let pc = Pc::new();
    pc.write(CSV, OLD);
    let world = pc.start();
    let before = world.stamp(Path::new(CSV)).unwrap();
    assert_eq!(world.stamp(Path::new(CSV)).unwrap(), before);
    pc.write(CSV, OLD);
    assert_ne!(
        world.stamp(Path::new(CSV)).unwrap(),
        before,
        "written again in the same second, with the same bytes"
    );
}

#[test]
fn only_one_program_has_a_csv_until_it_ends() {
    let pc = Pc::new();
    let csv = Path::new(CSV);
    let (one, two) = (pc.start(), pc.start());
    assert!(one.claim(csv) && one.claim(csv) && !two.claim(csv));
    two.release(csv);
    assert!(!two.claim(csv), "nobody gives back what another one has");
    one.release(csv);
    assert!(two.claim(csv));
    drop(two);
    assert!(one.claim(csv));
    drop(one);
    pc.at(1, Break::Before);
    let cut = pc.run(|world| {
        assert!(world.claim(csv));
        let _ = world.read(csv);
        unreachable!("the power is gone");
    });
    assert!(cut.is_none() && pc.start().claim(csv));
}

#[test]
fn somebody_can_be_faster_at_every_step() {
    let pc = opened();
    let steps = pc.steps_of(write).len();
    let seen = pc.visits(
        |pc| pc.write(CSV, OTHER),
        write,
        |pc, case| {
            let kept = pc
                .list(DESK)
                .into_iter()
                .any(|name| pc.read(Path::new(DESK).join(name)).unwrap() == OTHER);
            assert!(
                word(pc.read(CSV)) == "something else" || kept,
                "{case}: what the other program wrote is lost"
            );
        },
    );
    assert_eq!(seen, steps);
}

#[test]
#[should_panic(expected = "is no folder of ours")]
fn nobody_removes_a_folder_of_the_person() {
    let pc = Pc::new();
    pc.write(CSV, OLD);
    let _ = pc.start().remove_folder(Path::new(DOCUMENTS));
}
