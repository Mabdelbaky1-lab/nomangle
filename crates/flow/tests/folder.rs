//! The folder `NoMangle` with all its endings: every step of opening, writing, undoing, ending and deleting is broken off in every way that a PC knows, and
//! after each of them the next start finds everything in order.
//!
//! The engine has no part in it, so a workbook is any text here.

mod fake;
mod work;

use std::path::Path;

use fake::{Break, DOCUMENTS, EXCEL, HOME, Hold, Pc, Program};
use nomangle_core::{Alphabet, Choice, Kind, Layout, Remembered, Reply, State, Stop, Who};
use nomangle_flow::folder::{Finished, Folder, Old, Place, Stopped};
use nomangle_flow::home::{Home, NoWorkbook, NotRemoved, Removed};
use nomangle_flow::numbers::Did;
use nomangle_flow::own::NotKept;
use nomangle_flow::pages::Version;
use nomangle_flow::shared::{Logged, Settings};
use nomangle_flow::texts::Words;
use nomangle_flow::world::{Lang, Trouble, World};
use work::*;

const NORTH: &str = "C:/Users/Sara/Documents/north/products.csv";
const SECOND: &str = "C:/Users/Sara/Documents/products (my changes).csv";

/// What happens on the PC in one case of a test.
type Act = fn(&Pc);

// ---- opening

#[test]
fn a_first_opening_makes_a_workbook_and_four_small_files() {
    let pc = pc_with_a_csv();
    pc.mark(CSV, |file| file.from_the_internet = true);
    let (folder, path) = pc.run(|world| start(&world, CSV).unwrap()).unwrap();
    assert_eq!(
        (&*folder.path, &*path),
        (&*folder_of(CSV), Path::new(WORKBOOK))
    );
    let small = ["file.json", "note.json", "original.csv", "state.json"];
    assert_eq!(files_of(&pc, CSV), small);
    assert_eq!(on_top(&pc), ["products.csv.xlsx"]);
    let workbook = pc.about(WORKBOOK).unwrap();
    assert_eq!(workbook.data, workbook_of(ONE));
    assert!(workbook.from_the_internet, "Excel has to know it too");
    assert_eq!(pc.read(CSV).unwrap(), ONE);
}

/// The first opening; one after a crash, with a workbook that nobody has saved, and another program has changed the CSV since; and "Start again from the
/// CSV", with saved work in the old one.
#[test]
fn a_start_can_break_off_at_every_step() {
    let after_a_crash = pc_with_a_csv();
    after_a_crash.run(|world| start(&world, CSV).unwrap());
    after_a_crash.write(CSV, FOREIGN);
    for pc in [pc_with_a_csv(), after_a_crash, pc_with_saved_work()] {
        let has_work = is_somewhere(&pc, SAVED);
        let csv = pc.read(CSV);
        let look = |pc: &Pc, case: &str| {
            assert_eq!(pc.read(CSV), csv, "{case}");
            assert_eq!(is_somewhere(pc, SAVED), has_work, "{case}");
            pc.switch_on();
            let old = pc.run(|world| take(&world, CSV).unwrap().old_workbook(&world));
            let is_right = [Old::NothingNew, Old::Perhaps(SAVED.into())].map(Ok);
            assert!(
                is_right.contains(&old.unwrap()),
                "{case}: nobody saved this"
            );
            let (folder, path) = next_start(pc, CSV, case);
            assert_eq!(on_top(pc), ["products.csv.xlsx"], "{case}");
            assert_eq!(path, Path::new(WORKBOOK), "{case}");
            assert_eq!(is_somewhere(pc, SAVED), has_work, "{case}");
            let opened = pc.run(|world| folder.opened(&world).unwrap());
            assert!(opened.unwrap().is_some(), "{case}");
        };
        let count = pc.breaks(|world| start_again(&world, CSV).map(drop), look);
        assert!(count > 60, "{count}");
    }
}

#[test]
fn work_that_somebody_has_saved_moves_out_of_the_way() {
    let pc = pc_with_saved_work();
    pc.run(|world| start_again(&world, CSV).unwrap());
    assert_eq!(pc.read(WORKBOOK).unwrap(), workbook_of(ONE));
    let old = folder_of(CSV).join("workbooks/2026-12-25 15.00.xlsx");
    assert_eq!(pc.read(old).unwrap(), SAVED);
}

/// "Keep 1-2": about a new row, in a column without a title.
fn keep() -> Remembered {
    Remembered {
        kind: Kind::Date,
        column: None,
        who: Who::New(vec![(0, "1-2".into())]),
        reply: Reply::Choice(Choice::Keep),
        text: "1-2".into(),
    }
}

/// The versions of a CSV outlive every workbook. The answers belong to one workbook, and so do not.
#[test]
fn a_new_workbook_keeps_the_versions_and_forgets_the_answers() {
    let pc = pc_with_versions();
    pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        folder.keep_answers(&world, &[keep()]).unwrap();
        assert_eq!(folder.answers(&world), [keep()]);
        anew(&world, &mut folder).unwrap();
        assert_eq!(folder.versions(&world).len(), 2);
        assert_eq!(folder.answers(&world), []);
    });
}

#[test]
fn the_first_old_workbook_stays_and_the_newest_20() {
    let pc = pc_with_a_csv();
    let away = folder_of(CSV).join("workbooks");
    pc.write(away.join("my prices.xlsx"), "from somebody else");
    for minute in 10..36 {
        pc.clock(&format!("2026-12-25T15:{minute}:00"));
        pc.run(|world| start_again(&world, CSV).unwrap());
        pc.write(WORKBOOK, format!("saved at {minute}"));
    }
    let mut wanted = vec!["2026-12-25 15.10.xlsx".to_owned()];
    wanted.extend((15..35).map(|minute| format!("2026-12-25 15.{minute}.xlsx")));
    wanted.push("my prices.xlsx".into());
    assert_eq!(pc.list(away), wanted);
}

/// `World::held` can say that it does not know. Then Windows does not let the file go, and that is the same.
#[test]
fn what_excel_has_open_stays_where_it_is() {
    for (knows, wanted) in [(true, Old::InExcel), (false, Old::Perhaps(SAVED.into()))] {
        let pc = pc_with_saved_work();
        pc.open(WORKBOOK, EXCEL, Hold::Firm);
        pc.set(|settings| settings.knows_who_holds = knows);
        let before = everything(&pc);
        pc.run(|world| {
            let mut folder = take(&world, CSV).unwrap();
            assert_eq!(folder.old_workbook(&world), Ok(wanted));
            assert_eq!(anew(&world, &mut folder), Err(NoWorkbook::InExcel));
        });
        assert_eq!(everything(&pc), before);
    }
}

#[test]
fn a_workbook_says_whether_somebody_has_worked_in_it() {
    let pc = pc_with_a_csv();
    let look = |pc: &Pc| {
        let world = pc.start();
        let folder = Home(&world).find(Path::new(CSV)).unwrap().unwrap();
        folder.old_workbook(&world).unwrap()
    };
    pc.run(|world| start(&world, CSV).unwrap());
    assert_eq!(look(&pc), Old::NothingNew, "nobody has saved it");
    pc.write(WORKBOOK, SAVED);
    assert_eq!(look(&pc), Old::Perhaps(SAVED.into()), "nobody has read it");
    for (all_written, wanted) in [(false, Old::Perhaps(SAVED.into())), (true, Old::NothingNew)] {
        pc.run(|world| {
            let mut folder = take(&world, CSV).unwrap();
            folder.seen(&world, SAVED, all_written);
        });
        assert_eq!(look(&pc), wanted);
    }
    pc.delete(WORKBOOK);
    assert_eq!(look(&pc), Old::NothingNew, "it is gone");
}

#[test]
fn two_files_with_one_name_have_two_workbooks() {
    let pc = pc_with_a_csv();
    pc.write(NORTH, TWO);
    let south = "C:/Users/Sara/Documents/south/products.csv";
    pc.write(south, THREE);
    let paths = [CSV, NORTH].map(|csv| pc.run(|world| start(&world, csv).unwrap().1).unwrap());
    assert_eq!(on_top(&pc), ["products (2).csv.xlsx", "products.csv.xlsx"]);
    for (path, data) in paths.iter().zip([ONE, TWO]) {
        assert_eq!(pc.read(path).unwrap(), workbook_of(data));
    }
    // the first one is gone, but its folder still names it: nobody may take it for that one
    pc.delete(WORKBOOK);
    let (_, third) = pc.run(|world| start(&world, south).unwrap()).unwrap();
    assert_eq!(third, Path::new(HOME).join("products (3).csv.xlsx"));
    assert_eq!(next_start(&pc, CSV, "again").1, Path::new(WORKBOOK));
    assert_eq!(pc.read(WORKBOOK).unwrap(), workbook_of(ONE));
}

#[test]
fn a_file_is_known_by_every_path_that_leads_to_it() {
    let pc = Pc::new();
    let server = "//server/lists/products.csv";
    pc.write(server, ONE);
    pc.connect("U:", "//server/lists");
    let (first, _) = pc.run(|world| start(&world, server).unwrap()).unwrap();
    for path in [
        "U:/products.csv",
        "u:/PRODUCTS.csv",
        "//SERVER/lists/Products.CSV",
    ] {
        let window = pc.start();
        let folder = take(&window, path).unwrap();
        assert_eq!(
            (folder.path, &*folder.card.csv),
            (first.path.clone(), Path::new(server))
        );
        // while this window is open, no other one works on it
        for path in [path, server] {
            assert_eq!(Home(&pc.start()).take(Path::new(path)), Ok(None), "{path}");
        }
    }
    let elsewhere = pc.start();
    assert_eq!(Home(&elsewhere).find(Path::new(CSV)), Ok(None));
}

/// A virus scanner can have a file of ours for some seconds. Then nothing is opened anew, and the next try finds everything.
#[test]
fn a_card_that_cannot_be_read_now_is_not_forgotten() {
    let pc = pc_with_versions();
    let card = folder_of(CSV).join("file.json");
    pc.open(&card, "Scanner", Hold::Shut);
    let first = pc.start();
    let why = NotKept {
        trouble: Trouble::InUse,
        path: card.clone(),
    };
    assert_eq!(Home(&first).take(Path::new(CSV)), Err(why));
    pc.close(&card);
    let second = pc.start();
    let folder = Home(&second).take(Path::new(CSV)).unwrap();
    assert!(folder.is_some_and(|folder| folder.card.written.is_some()));
}

#[test]
fn somebody_is_faster_with_the_name() {
    let pc = pc_with_a_csv();
    pc.before("place products.csv.xlsx", |pc| {
        pc.write(WORKBOOK, "not ours")
    });
    let (folder, path) = pc.run(|world| start(&world, CSV).unwrap()).unwrap();
    assert_eq!(path, Path::new(HOME).join("products (2).csv.xlsx"));
    assert_eq!(folder.card.workbook.unwrap().name, "products (2).csv.xlsx");
    assert_eq!(pc.read(WORKBOOK).unwrap(), b"not ours");
}

// ---- damage

#[test]
fn a_damaged_card_loses_neither_the_work_nor_the_versions() {
    for in_excel in [false, true] {
        let pc = pc_with_versions();
        pc.write(folder_of(CSV).join("file.json"), "{");
        if in_excel {
            pc.open(WORKBOOK, EXCEL, Hold::Firm);
        }
        pc.run(|world| {
            let mut folder = take(&world, CSV).unwrap();
            assert_eq!(folder.load(&world), Ok(true));
            assert_eq!(folder.versions(&world).len(), 2);
            let (path, is_found) = anew(&world, &mut folder).unwrap();
            assert_eq!(is_found, !in_excel, "the window says that it is kept");
            let name = if in_excel {
                "products (2).csv.xlsx"
            } else {
                "products.csv.xlsx"
            };
            assert_eq!(path, Path::new(HOME).join(name));
            assert_eq!(folder.versions(&world).len(), 2);
        });
        assert!(is_somewhere(&pc, SAVED));
    }
}

#[test]
fn without_the_opened_csv_nothing_can_be_compared() {
    for (file, data) in [
        ("note.json", None),
        ("note.json", Some("{}")),
        ("original.csv", None),
        ("original.csv", Some("no,price")),
    ] {
        let pc = pc_with_saved_work();
        let path = folder_of(CSV).join(file);
        match data {
            Some(data) => pc.write(path, data),
            None => pc.delete(path),
        }
        pc.run(|world| {
            let folder = take(&world, CSV).unwrap();
            assert_eq!(folder.opened(&world), Ok(None), "{file}: {data:?}");
        });
    }
}

#[test]
fn without_the_state_the_versions_stay_and_the_numbers_go_on() {
    let pc = pc_with_versions();
    pc.write(folder_of(CSV).join("state.json"), "[]");
    pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        assert_eq!(folder.load(&world), Ok(false));
        anew(&world, &mut folder).unwrap();
        assert_eq!(write(&world, &mut folder, ONE), Ok(true));
    });
    let copies: Vec<Option<Vec<u8>>> = (1..=4)
        .map(|number| pc.read(folder_of(CSV).join(format!("backup-000{number}.csv"))))
        .collect();
    let wanted = [ONE, TWO, THREE].map(|data| Some(data.to_vec()));
    assert_eq!(copies[..3], wanted);
    assert_eq!(copies[3], None);
}

/// Somebody has deleted `files`, so this CSV was never opened. What lies in our folder and belongs to nobody is not touched.
#[test]
fn a_folder_deleted_by_hand_breaks_nothing() {
    let pc = pc_with_saved_work();
    pc.delete_folder(Path::new(HOME).join("files"));
    let (_, path) = next_start(&pc, CSV, "deleted");
    assert_eq!(path, Path::new(HOME).join("products (2).csv.xlsx"));
    assert_eq!(pc.read(WORKBOOK).unwrap(), SAVED);
}

// ---- writing

#[test]
fn a_writing_keeps_the_version_from_before_and_the_rows() {
    let pc = pc_with_versions();
    assert_eq!(pc.read(CSV).unwrap(), THREE);
    pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        folder.load(&world).unwrap();
        let written = folder.card.written.unwrap();
        assert_eq!(
            (written.at.to_string().as_str(), written.did),
            ("2026-12-26T09:20:00", PRICE)
        );
        let [second, first] = [written.at, folder.card.opened];
        let wanted = [
            (1, Version::Before(second, PRICE)),
            (0, Version::First(first)),
        ];
        assert_eq!(folder.versions(&world), wanted);

        let opened = sha256(ONE);
        for data in [TWO, THREE] {
            let rows = folder.rows(&world, &sha256(data), &opened);
            let rows = rows.unwrap().unwrap();
            assert_eq!(rows.lines(), [Some(1), Some(2)]);
        }
        assert_eq!(
            folder.rows(&world, &sha256(ONE), &opened),
            Ok(None),
            "it was never written"
        );
        let earlier = sha256(FOREIGN);
        assert_eq!(
            folder.rows(&world, &sha256(THREE), &earlier),
            Ok(None),
            "other numbers"
        );
    });
}

#[test]
fn a_writing_can_break_off_at_every_step() {
    let pc = pc_with_versions();
    let four: &[u8] = b"no,price\r\n1,5.00\r\n";
    let write_four = |world: Program| {
        let (mut folder, _) = start(&world, CSV).ok()?;
        write(&world, &mut folder, four).ok()
    };
    let count = pc.breaks(write_four, |pc, case| {
        next_start(pc, CSV, case);
        let now = pc.read(CSV).unwrap();
        assert!(now == THREE || now == four, "{case}");
        pc.run(|world| {
            let mut folder = take(&world, CSV).unwrap();
            assert_eq!(folder.load(&world), Ok(true), "{case}");
            let rows = folder.rows(&world, &sha256(&now), &sha256(ONE)).unwrap();
            // opened anew, its rows are 1, 2, 3 …
            let is_opened = folder.opened(&world).unwrap().unwrap().0 == now;
            assert!(rows.is_some() || is_opened, "{case}: nobody knows the rows");
            assert_eq!(
                folder.versions(&world).len(),
                if now == four { 3 } else { 2 },
                "{case}"
            );
        });
        assert!(
            [ONE, TWO, THREE].iter().all(|data| is_somewhere(pc, data)),
            "{case}"
        );
    });
    assert!(count > 100, "{count}");
}

/// The other one never loses what he wrote, whenever he does it.
#[test]
fn another_program_writes_at_every_step() {
    let pc = pc_with_versions();
    let work = |world: Program| {
        let (mut folder, _) = start(&world, CSV).ok()?;
        write(&world, &mut folder, TWO).ok()
    };
    let count = pc.visits(
        |pc| pc.write(CSV, FOREIGN),
        work,
        |pc, case| {
            assert!(is_somewhere(pc, FOREIGN), "{case}");
            let now = pc.read(CSV).unwrap();
            assert!(now == FOREIGN || now == TWO, "{case}");
        },
    );
    assert!(count > 25, "{count}");
}

#[test]
fn a_writing_that_does_not_work_says_why_and_works_later() {
    use Stop::{CannotWrite, CsvGone, CsvInUse, NoBackup};
    use Trouble::{
        Cloud, Full, InUse, Network, NoRight, OwnRights, Protected, ReadOnly, SecondName,
    };

    let cases: [(Act, Stop, Trouble); 12] = [
        (|pc| pc.open(CSV, "Notes", Hold::Firm), CsvInUse, InUse),
        (|pc| pc.open(CSV, "Notes", Hold::Shut), CsvInUse, InUse),
        (
            |pc| pc.mark(CSV, |file| file.read_only = true),
            CsvInUse,
            ReadOnly,
        ),
        (
            |pc| pc.mark(CSV, |file| file.own_rights = true),
            CsvInUse,
            OwnRights,
        ),
        (
            |pc| pc.mark(CSV, |file| file.second_name = true),
            CsvInUse,
            SecondName,
        ),
        (
            |pc| pc.mark(CSV, |file| file.only_in_the_cloud = true),
            CsvInUse,
            Cloud,
        ),
        (|pc| pc.unplug(DOCUMENTS), CsvGone, Network),
        (|pc| pc.guard(DOCUMENTS, NoRight), CannotWrite, NoRight),
        (|pc| pc.guard(DOCUMENTS, Protected), CannotWrite, Protected),
        (|pc| pc.guard(HOME, NoRight), NoBackup, NoRight),
        (|pc| pc.leave_room(Some(5)), NoBackup, Full),
        (
            |pc| {
                pc.open(CSV, "Notes", Hold::Firm);
                pc.leave_room(Some(5));
            },
            NoBackup,
            Full,
        ),
    ];
    for (prepare, stop, why) in cases {
        let pc = pc_with_versions();
        let window = pc.start();
        let (mut folder, _) = start(&window, CSV).unwrap();
        let before = pc.about(CSV).unwrap();
        prepare(&pc);
        let stopped = Stopped {
            stop,
            why: Some(why),
        };
        assert_eq!(write(&window, &mut folder, TWO), Err(stopped));
        assert_eq!(pc.about(CSV).unwrap().data, before.data, "{why:?}");
        // who has the file open is only said when that was the reason
        let holder = folder.holder(&window, stopped);
        assert_eq!(holder.is_some(), why == InUse, "{why:?}");

        pc.unguard();
        pc.plug_in();
        pc.leave_room(None);
        pc.mark(CSV, |file| *file = before);
        let kept = folder.keep_finished(&window, TWO).unwrap();
        assert_eq!(kept.file_name().unwrap(), "products.csv");
        assert_eq!(pc.read(&kept).unwrap(), TWO);
        assert_eq!(write(&window, &mut folder, TWO), Ok(true), "{why:?}");
        assert_eq!(pc.read(CSV).unwrap(), TWO);
        assert_eq!(pc.read(&kept), None, "it stands in its place now");
    }
}

/// The window says where the finished CSV lies, so that she can take it from there. It never points at a file with other bytes.
#[test]
fn the_finished_csv_in_our_folder_is_read_again() {
    let pc = pc_with_versions();
    pc.run(|world| {
        let (folder, _) = start(&world, CSV).unwrap();
        let kept = folder.keep_finished(&world, TWO).unwrap();
        pc.after("over products.csv", move |pc| pc.write(&kept, FOREIGN));
        assert!(folder.keep_finished(&world, TWO).is_err());
    });
}

#[test]
fn a_changed_or_a_lost_csv_is_no_matter_of_windows() {
    let pc = pc_with_versions();
    pc.run(|world| {
        let (mut folder, _) = start(&world, CSV).unwrap();
        pc.write(CSV, FOREIGN);
        let changed = Stopped {
            stop: Stop::CsvChanged,
            why: None,
        };
        assert_eq!(write(&world, &mut folder, TWO), Err(changed));
        assert_eq!(folder.undo(&world, None), Err(changed));
        assert_eq!(pc.read(CSV).unwrap(), FOREIGN);
        pc.delete(CSV);
        let gone = Stopped {
            stop: Stop::CsvGone,
            why: Some(Trouble::Gone),
        };
        assert_eq!(write(&world, &mut folder, TWO), Err(gone));
    });
}

#[test]
fn undo_goes_back_and_the_open_workbook_is_not_written_any_more() {
    let pc = pc_with_versions();
    pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        folder.load(&world).unwrap();
        folder.seen(&world, SAVED, true);
        assert_eq!(folder.old_workbook(&world), Ok(Old::NothingNew));
        for (which, data) in [(None, TWO), (Some(0), ONE), (None, TWO)] {
            assert_eq!(folder.undo(&world, which), Ok(true));
            assert_eq!(pc.read(CSV).unwrap(), data);
            assert_eq!(folder.old_workbook(&world), Ok(Old::Perhaps(SAVED.into())));
        }
        let (_, newest) = &folder.versions(&world)[0];
        assert_eq!(*newest, Version::Before(world.now(), Did::Back));
        assert_eq!(folder.card.written.unwrap().did, Did::Back);
    });
}

/// The worst end of a swap, and nobody could bring the CSV home at once. The person presses "Put the old file back", now or after a new start.
#[test]
fn a_lost_csv_comes_back_from_our_copy() {
    let lost = Stopped {
        stop: Stop::CsvLost,
        why: Some(Trouble::InUse),
    };
    for starts_again in [false, true] {
        let pc = pc_with_versions();
        let window = pc.start();
        let (mut folder, _) = start(&window, CSV).unwrap();
        pc.at("swap products.csv", Break::Lost);
        pc.at("place products.csv", Break::Error(Trouble::InUse));
        assert_eq!(write(&window, &mut folder, TWO), Err(lost));
        assert_eq!(pc.read(CSV), None);
        if starts_again {
            pc.at("place products.csv", Break::Error(Trouble::InUse));
            folder = take(&window, CSV).unwrap();
            assert_eq!(folder.load(&window), Err(lost));
        }
        assert_eq!(folder.put_back(&window), Ok(false), "it was not written");
        assert_eq!(pc.read(CSV).unwrap(), THREE);
    }
}

/// The power was cut in the middle of a writing. Next time somebody opens another CSV, and the first one is in order all the same.
#[test]
fn every_start_finishes_what_broke_off() {
    let pc = pc_with_versions();
    let cut = pc.breaks(
        |world| {
            let mut folder = take(&world, CSV).ok()?;
            folder.load(&world).ok()?;
            write(&world, &mut folder, TWO).ok()
        },
        |pc, case| {
            pc.switch_on();
            pc.run(|world| Home(&world).finish_writings());
            let now = pc.read(CSV);
            assert!(now.is_some_and(|now| now == TWO || now == THREE), "{case}");
            let state = pc.read(folder_of(CSV).join("state.json")).unwrap();
            assert!(
                String::from_utf8(state).unwrap().contains(r#""next":null"#),
                "{case}"
            );
        },
    );
    assert!(cut > 60, "{cut}");
}

/// Only what broke off is looked at: another CSV can lie on a server that does not answer.
#[test]
fn a_start_waits_for_no_server() {
    let pc = pc_with_versions();
    let far = "//server/lists/prices.csv";
    pc.write(far, ONE);
    pc.run(|world| {
        let (mut folder, _) = start(&world, far).unwrap();
        write(&world, &mut folder, TWO).unwrap();
    });
    pc.unplug("//server/lists");
    pc.run(|world| {
        let home = Home(&world);
        home.finish_writings();
        start(&world, CSV).unwrap();
        assert_eq!(home.folders().unwrap().len(), 2);
        home.size();
    });
    assert_eq!(pc.waits(), 0);
}

/// A second window opens while the first one writes. What looks broken off there is work that goes on.
#[test]
fn a_start_leaves_the_writing_of_another_window_alone() {
    let pc = pc_with_versions();
    let work = |world: Program| {
        let (mut folder, _) = start(&world, CSV).ok()?;
        write(&world, &mut folder, TWO).ok()
    };
    let second_window = |pc: &Pc| Home(&pc.start()).finish_writings();
    let count = pc.visits(second_window, work, |pc, case| {
        assert_eq!(pc.read(CSV).unwrap(), TWO, "{case}");
    });
    assert!(count > 25, "{count}");
}

#[test]
fn what_was_finished_is_free_again() {
    let pc = pc_with_versions();
    pc.at("swap products.csv", Break::After);
    let cut = pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        folder.load(&world).unwrap();
        write(&world, &mut folder, TWO)
    });
    assert_eq!(cut, None);
    let first = pc.start();
    Home(&first).finish_writings();
    assert!(Home(&pc.start()).take(Path::new(CSV)).unwrap().is_some());
}

/// The power was cut, and then another program has written the CSV. Whoever opens it anew has nothing to finish any more.
#[test]
fn a_new_workbook_ends_what_broke_off() {
    let pc = pc_with_versions();
    pc.at("swap products.csv", Break::Before);
    let cut = pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        folder.load(&world).unwrap();
        write(&world, &mut folder, TWO)
    });
    assert_eq!(cut, None);
    pc.write(CSV, FOREIGN);
    let broken_off = |pc: &Pc| {
        let state = pc.read(folder_of(CSV).join("state.json")).unwrap();
        let state: State = serde_json::from_slice(&state).unwrap();
        state.next.is_some()
    };
    pc.run(|world| Home(&world).finish_writings());
    assert!(broken_off(&pc), "nobody can say what has happened");
    pc.run(|world| start_again(&world, CSV).unwrap());
    assert!(!broken_off(&pc));
}

#[test]
fn the_file_that_was_used_last_stands_first() {
    let pc = pc_with_versions(); // written at 09:20 on the second day
    let other = "C:/Users/Sara/Documents/countries.csv";
    pc.write(other, ONE);
    let names = |pc: &Pc| {
        let folders = Home(&pc.start()).folders().unwrap();
        let names = folders.iter().map(|folder| folder.recent().name);
        names.collect::<Vec<_>>()
    };
    pc.clock("2026-12-26T09:19:00");
    pc.run(|world| start(&world, other).unwrap());
    assert_eq!(names(&pc), ["products.csv", "countries.csv"]);
    pc.clock("2026-12-26T09:21:00");
    pc.run(|world| start_again(&world, other).unwrap());
    assert_eq!(names(&pc), ["countries.csv", "products.csv"]);
    pc.clock("2026-12-26T09:22:00");
    pc.run(|world| start_again(&world, CSV).unwrap());
    assert_eq!(names(&pc), ["products.csv", "countries.csv"]);
}

// ---- a second file

fn second(world: &Program, first: &mut Folder) -> Result<Folder, NotKept> {
    let rows = rows_of(world, first, TWO)?;
    let finished = Finished {
        data: TWO,
        rows: &rows,
        did: PRICE,
    };
    Home(world).second(first, EN, &finished)
}

/// Somebody has saved work in the workbook, and another program has changed the CSV: window `conflict`.
fn pc_with_a_conflict() -> Pc {
    let pc = pc_with_saved_work();
    pc.write(CSV, FOREIGN);
    pc
}

#[test]
fn from_now_on_the_workbook_belongs_to_the_second_file() {
    let pc = pc_with_a_conflict();
    pc.mark(CSV, |file| file.from_the_internet = true);
    pc.run(|world| {
        let mut first = take(&world, CSV).unwrap();
        first.keep_answers(&world, &[keep()]).unwrap();
        let made = second(&world, &mut first).unwrap();
        assert_eq!(made.card.csv, Path::new(SECOND));
        assert_eq!(made.answers(&world), [keep()]);
        assert_eq!(pc.read(CSV).unwrap(), FOREIGN);
        let file = pc.about(SECOND).unwrap();
        assert_eq!((file.data.as_slice(), file.from_the_internet), (TWO, true));

        // the window belongs to the second file now, and somebody else may work on the first one
        let other = pc.start();
        assert_eq!(Home(&other).take(Path::new(SECOND)), Ok(None));
        assert_eq!(take(&other, CSV).unwrap().card.workbook, None);
        assert_eq!(files_of(&pc, CSV), ["file.json", "state.json"]);
    });
    let (mut folder, path) = next_start(&pc, SECOND, "the next day");
    assert_eq!(path, Path::new(WORKBOOK));
    pc.run(|world| {
        folder.load(&world).unwrap();
        assert_eq!(folder.versions(&world), [], "its versions begin new");
        assert_eq!(folder.old_workbook(&world), Ok(Old::Perhaps(SAVED.into())));
        assert_eq!(folder.opened(&world).unwrap().unwrap().0, ONE);
        let rows = folder.rows(&world, &sha256(TWO), &sha256(ONE));
        assert!(rows.unwrap().is_some());
        assert_eq!(write(&world, &mut folder, THREE), Ok(true));
        assert_eq!(folder.versions(&world).len(), 1);
    });
    let (_, path) = next_start(&pc, CSV, "the first one");
    assert_eq!(path, Path::new(HOME).join("products (2).csv.xlsx"));
}

/// The window asks for the alphabet once for each file, and `note.json` goes away with the workbook.
#[test]
fn the_chosen_alphabet_outlives_the_workbook_and_goes_over_to_a_second_file() {
    let arabic = Some(Alphabet::Windows(1256));
    let pc = pc_with_a_csv();
    pc.run(|world| {
        let mut folder = take(&world, CSV).unwrap();
        assert_eq!(folder.card.letters, None);
        folder.card.letters = arabic;
        anew(&world, &mut folder).unwrap();
        folder.close(&world);
    });
    assert_eq!(files_of(&pc, CSV), ["file.json", "state.json"]);
    pc.run(|world| {
        let (mut first, _) = start(&world, CSV).unwrap();
        assert_eq!(first.card.letters, arabic);
        let second = second(&world, &mut first).unwrap();
        assert_eq!(second.card.letters, arabic);
    });
}

#[test]
fn a_second_file_can_break_off_at_every_step() {
    let pc = pc_with_a_conflict();
    let work = |world: Program| {
        let mut first = take(&world, CSV)?;
        second(&world, &mut first).map(drop)
    };
    let count = pc.breaks(work, |pc, case| {
        pc.switch_on();
        assert_eq!(pc.read(CSV).unwrap(), FOREIGN, "{case}");
        assert_eq!(pc.read(WORKBOOK).unwrap(), SAVED, "{case}");
        let made = pc.read(SECOND);
        assert!(
            made.is_none() || made.as_deref() == Some(TWO),
            "{case}: half a file"
        );
        // exactly one of the two has the workbook, with everything that belongs to it
        let world = pc.start();
        let mut owners = Home(&world).folders().unwrap();
        owners.retain(|folder| folder.card.workbook.is_some());
        let [owner] = &owners[..] else {
            panic!("{case}: {owners:?}")
        };
        assert!(owner.opened(&world).unwrap().is_some(), "{case}");
        let csv = &owner.card.csv;
        assert!(pc.read(csv).is_some(), "{case}: {csv:?} is not there");
        drop(world);
        let (_, path) = next_start(pc, CSV, case);
        let is_ours = csv == Path::new(CSV);
        assert_eq!(path == Path::new(WORKBOOK), is_ours, "{case}: two owners");
        assert!(
            !pc.list(DOCUMENTS).iter().any(|name| name.ends_with(".tmp")),
            "{case}"
        );
    });
    assert!(count > 80, "{count}");
}

/// When it does not work the window says so, and then there may not be a file that nobody understands.
#[test]
fn a_second_file_is_there_or_it_is_not() {
    let pc = pc_with_a_conflict();
    let work = |world: &Program| second(world, &mut take(world, CSV).ok()?).ok();
    let steps = pc.steps_of(|world| work(&world));
    for (step, number) in steps.iter().zip(1..) {
        for way in [Break::Error(Trouble::Full), Break::Done(Trouble::Network)] {
            let pc = pc.copy();
            pc.at(number, way);
            let (window, other) = (pc.start(), pc.start());
            let made = work(&window);
            let case = format!("{number}, {step}: {way:?}");
            let files = pc.list(DOCUMENTS).len() + on_top(&pc).len();
            assert_eq!(files, if made.is_some() { 3 } else { 2 }, "{case}");
            match made {
                Some(made) => {
                    assert_eq!(pc.read(&made.card.csv).unwrap(), TWO, "{case}");
                    assert!(!other.claim(&made.card.csv), "{case}: it is ours");
                }
                None => {
                    assert!(!pc.has_folder(folder_of(SECOND)), "{case}");
                    assert!(other.claim(Path::new(SECOND)), "{case}: it is free");
                }
            }
        }
    }
}

/// The window says that the file was read again. When other bytes come back than were written, this place is no good, and our own folder is the next one.
#[test]
fn a_second_file_is_read_again_before_it_counts() {
    const TEMP: &str = "products.csv.nomangle.tmp";
    const MADE: &str = "new products.csv.nomangle.tmp";
    let spoil = |pc: &Pc, folder: &str| pc.write(Path::new(folder).join(TEMP), FOREIGN);

    let pc = pc_with_a_conflict();
    pc.after(MADE, move |pc| spoil(pc, DOCUMENTS));
    pc.run(|world| {
        let made = second(&world, &mut take(&world, CSV).unwrap()).unwrap();
        let ours = Path::new(HOME).join("products (my changes).csv");
        assert_eq!((made.card.csv, pc.read(&ours).unwrap()), (ours, TWO.into()));
    });
    assert_eq!(pc.list(DOCUMENTS), ["products.csv"]);

    // there too: then there is no second file, and the workbook still belongs to the first one
    let pc = pc_with_a_conflict();
    pc.after(MADE, move |pc| {
        spoil(pc, DOCUMENTS);
        pc.after(MADE, move |pc| spoil(pc, HOME));
    });
    let before = on_top(&pc);
    pc.run(|world| {
        let mut first = take(&world, CSV).unwrap();
        let why = second(&world, &mut first).unwrap_err();
        assert_eq!(why.path, Path::new(HOME).join(TEMP));
        assert!(first.card.workbook.is_some());
    });
    assert_eq!(
        (pc.list(DOCUMENTS), on_top(&pc)),
        (vec!["products.csv".into()], before)
    );
}

#[test]
fn a_second_file_never_takes_a_name_that_was_used() {
    let pc = pc_with_a_conflict();
    pc.write(SECOND, "from last week");
    let name = |number| format!("products (my changes){number}.csv");
    pc.run(|world| {
        // this one was opened with us once, and then somebody deleted it
        let two = Path::new(DOCUMENTS).join(name(" 2"));
        pc.write(&two, ONE);
        start(&world, two.to_str().unwrap()).unwrap();
        pc.delete(&two);
        let made = second(&world, &mut take(&world, CSV).unwrap()).unwrap();
        assert_eq!(made.card.csv, Path::new(DOCUMENTS).join(name(" 3")));
    });
    assert_eq!(pc.read(SECOND).unwrap(), b"from last week");
}

#[test]
fn a_second_file_goes_into_our_folder_when_there_is_no_other() {
    let ours = Path::new(HOME).join("products (my changes).csv");
    let cases: [(&str, Act); 4] = [
        ("deleted", |pc| pc.delete_folder(DOCUMENTS)),
        ("unplugged", |pc| pc.unplug(DOCUMENTS)),
        ("no right", |pc| pc.guard(DOCUMENTS, Trouble::NoRight)),
        ("protected", |pc| pc.guard(DOCUMENTS, Trouble::Protected)),
    ];
    for (case, prepare) in cases {
        let pc = pc_with_a_conflict();
        pc.run(|world| {
            let mut first = take(&world, CSV).unwrap();
            prepare(&pc);
            let made = second(&world, &mut first).unwrap();
            assert_eq!(made.card.csv, ours, "{case}");
        });
        assert_eq!(pc.read(&ours).unwrap(), TWO, "{case}");
    }
}

// ---- the end, and deleting

#[test]
fn at_the_end_only_saved_work_stays() {
    let close = |world: Program| take(&world, CSV).unwrap().close(&world);
    let pc = pc_with_a_csv();
    pc.run(|world| start(&world, CSV).unwrap());
    let held = pc.copy();
    held.open(WORKBOOK, EXCEL, Hold::Firm);
    let before = everything(&held);
    held.run(close);
    assert_eq!(everything(&held), before, "Excel has it open");

    pc.breaks(
        |world| take(&world, CSV).map(|mut folder| folder.close(&world)),
        |pc, case| {
            next_start(pc, CSV, case);
            assert_eq!(on_top(pc), ["products.csv.xlsx"], "{case}");
        },
    );
    pc.run(close);
    assert_eq!(on_top(&pc), [""; 0]);
    assert_eq!(files_of(&pc, CSV), ["file.json", "state.json"]);

    let pc = pc_with_saved_work();
    let before = everything(&pc);
    pc.run(close);
    assert_eq!(everything(&pc), before);
}

#[test]
fn the_copies_of_one_file_go_and_nothing_else() {
    let pc = pc_with_versions();
    pc.write(NORTH, ONE);
    pc.run(|world| start(&world, NORTH).unwrap());
    let forget = |world: Program| {
        let folder = take(&world, CSV)?;
        Home(&world).forget(&folder)
    };
    let opened = pc.copy();
    opened.open(WORKBOOK, EXCEL, Hold::Firm);
    let before = everything(&opened);
    let name = "products.csv".to_owned();
    assert_eq!(opened.run(forget).unwrap(), Err(NotRemoved::Open(name)));
    assert_eq!(everything(&opened), before);

    let is_right = |pc: &Pc, case: &str| {
        assert_eq!(pc.read(CSV).unwrap(), THREE, "{case}");
        assert_eq!(files_of(pc, NORTH).len(), 4, "{case}");
        assert!(is_somewhere(pc, &workbook_of(ONE)), "{case}");
    };
    pc.breaks(forget, |pc, case| {
        is_right(pc, case);
        // while anything of it is left, it stands in the list, so somebody can delete it once more
        let is_listed = pc.run(|world| Home(&world).find(Path::new(CSV)).unwrap().is_some());
        let is_left = pc.read(WORKBOOK).is_some() || !files_of(pc, CSV).is_empty();
        assert!(is_listed == Some(true) || !is_left, "{case}");
    });
    assert_eq!(pc.run(forget).unwrap(), Ok(()));
    is_right(&pc, "to the end");
    assert_eq!(files_of(&pc, CSV), [""; 0]);
    assert!(!pc.has_folder(folder_of(CSV)));
    assert_eq!(on_top(&pc), ["products (2).csv.xlsx"]);
}

/// Two CSV files, one of them with versions, the entry in the right-click menu, settings, a log, and a file of the person in the middle of ours.
fn pc_to_leave() -> Pc {
    let pc = pc_with_versions();
    pc.write(NORTH, ONE);
    pc.set(|settings| settings.menu_entry = true);
    pc.write(Path::new(HOME).join("my notes.txt"), "not ours");
    pc.run(|world| {
        let home = Home(&world);
        start(&world, NORTH).unwrap();
        take(&world, CSV).unwrap().seen(&world, SAVED, true);
        home.change_settings(|settings| settings.language = Some(Lang::Ar))
            .unwrap();
        home.keep_layout("titles", &layout(7.5)).unwrap();
        home.log(Logged::Written);
        home.licences().unwrap();
        home.sample(EN).unwrap();
    });
    pc
}

fn layout(width: f64) -> Layout {
    Layout {
        widths: vec![(0, width)],
        ..Layout::default()
    }
}

#[test]
fn remove_keeps_the_versions_and_the_saved_work_when_it_should() {
    let pc = pc_to_leave();
    let keep = pc.copy();
    assert_eq!(
        keep.run(|world| Home(&world).remove(true)).unwrap(),
        Ok(Removed::Kept)
    );
    assert!(!keep.has_entry());
    assert_eq!(on_top(&keep), ["my notes.txt"]);
    for data in [SAVED, ONE, TWO] {
        assert!(is_somewhere(&keep, data));
    }
    assert!(
        !keep.has_folder(folder_of(NORTH)),
        "nothing was ever written there"
    );
    let next = keep.start();
    let mut folder = take(&next, CSV).unwrap();
    folder.load(&next).unwrap();
    assert_eq!(
        folder.versions(&next).len(),
        2,
        "a new start finds them again"
    );

    let all = pc.copy();
    assert_eq!(
        all.run(|world| Home(&world).remove(false)).unwrap(),
        Ok(Removed::Kept),
        "a file that is not ours"
    );
    assert!(!all.has_entry());
    assert_eq!(all.list(HOME), ["my notes.txt"]);
    all.delete(Path::new(HOME).join("my notes.txt"));
    assert_eq!(
        all.run(|world| Home(&world).remove(false)).unwrap(),
        Ok(Removed::Nothing)
    );
    assert!(!all.has_folder(HOME), "an empty folder goes too");
    for pc in [keep, all] {
        assert_eq!(pc.read(CSV).unwrap(), THREE);
        assert_eq!(pc.read(NORTH).unwrap(), ONE);
    }
}

/// Nothing was ever written, but the workbook can hold what the CSV cannot: a second sheet, a comment. And a person can have put something into the folder.
#[test]
fn remove_keeps_what_somebody_else_has_made_without_any_version() {
    let saved = pc_with_saved_work();
    saved.run(|world| take(&world, CSV).unwrap().seen(&world, SAVED, true));
    let noted = pc_with_a_csv();
    noted.run(|world| start(&world, CSV).unwrap());
    noted.write(folder_of(CSV).join("my notes.txt"), "not ours");
    for (pc, what) in [(saved, SAVED), (noted, b"not ours")] {
        let removed = pc.run(|world| Home(&world).remove(true));
        assert_eq!(removed.unwrap(), Ok(Removed::Kept));
        assert_eq!(on_top(&pc), [""; 0]);
        assert!(is_somewhere(&pc, what));
    }
}

#[test]
fn remove_can_break_off_and_the_next_one_goes_to_the_end() {
    let pc = pc_to_leave();
    for keep_versions in [true, false] {
        let remove = |world: Program| Home(&world).remove(keep_versions);
        let count = pc.breaks(remove, |pc, case| {
            assert_eq!(pc.read(CSV).unwrap(), THREE, "{case}");
            assert_eq!(
                is_somewhere(pc, SAVED) && is_somewhere(pc, TWO),
                keep_versions || is_somewhere(pc, SAVED) && is_somewhere(pc, TWO),
                "{case}"
            );
            let done = pc.run(remove).unwrap();
            assert!(done.is_ok(), "{case}: {done:?}");
            assert!(!pc.has_entry(), "{case}");
            assert_eq!(on_top(pc), ["my notes.txt"], "{case}");
            if !keep_versions {
                assert_eq!(pc.list(HOME), ["my notes.txt"], "{case}");
            }
        });
        assert!(count > 100, "{count}");
    }
}

/// Somebody works at this moment, or has changes that are not in the CSV: then not one byte is another one afterwards.
#[test]
fn remove_touches_nothing_while_something_is_open_or_not_written() {
    let name = || "products.csv".to_owned();
    let cases: [(&str, Act, NotRemoved); 3] = [
        (
            "Excel",
            |pc| pc.open(WORKBOOK, EXCEL, Hold::Firm),
            NotRemoved::Open(name()),
        ),
        (
            "not written",
            |pc| pc.write(WORKBOOK, "one more change"),
            NotRemoved::Pending(name()),
        ),
        ("only a window of ours", |_| {}, NotRemoved::Open(name())),
    ];
    for (case, prepare, wanted) in cases {
        let pc = pc_to_leave();
        prepare(&pc);
        let window = pc.start();
        if case == "only a window of ours" {
            take(&window, CSV).unwrap();
        }
        let before = everything(&pc);
        for keep_versions in [true, false] {
            let removed = pc.run(|world| {
                let removed = Home(&world).remove(keep_versions);
                // what was claimed for a moment is free again
                let is_free = Home(&pc.start()).take(Path::new(NORTH)).unwrap().is_some();
                assert!(is_free, "{case}");
                removed
            });
            assert_eq!(removed.unwrap(), Err(wanted.clone()), "{case}");
        }
        assert_eq!(everything(&pc), before, "{case}");
        assert!(pc.has_entry(), "{case}");
    }
}

/// A writing broke off in the worst way, and no file has the name of the CSV any more. Then its last copy can be the one in our folder, and without the
/// program nobody would bring it home.
#[test]
fn nothing_goes_before_a_lost_csv_is_back() {
    let deletes: [fn(Program) -> Result<(), NotRemoved>; 3] = [
        |world| Home(&world).forget(&take(&world, CSV)?),
        |world| Home(&world).remove(false).map(drop),
        |world| Home(&world).remove(true).map(drop),
    ];
    for delete in deletes {
        for way in [Break::Lost, Break::Vanished] {
            let pc = pc_with_versions();
            pc.set(|settings| settings.menu_entry = true);
            pc.run(|world| {
                let (mut folder, _) = start(&world, CSV).unwrap();
                pc.at("swap products.csv", way);
                pc.at("place products.csv", Break::Error(Trouble::InUse));
                write(&world, &mut folder, TWO).unwrap_err();
                folder.seen(&world, SAVED, true);
            });
            assert_eq!(pc.read(CSV), None);

            let ours = pc.list(HOME);
            pc.at("place products.csv", Break::Error(Trouble::InUse));
            let lost = Stopped {
                stop: Stop::CsvLost,
                why: Some(Trouble::InUse),
            };
            let wanted = NotRemoved::Broken {
                file: "products.csv".into(),
                folder: folder_of(CSV),
                why: lost,
            };
            assert_eq!(pc.run(delete).unwrap(), Err(wanted), "{way:?}");
            assert_eq!((pc.list(HOME), pc.has_entry()), (ours, true), "{way:?}");

            // another program has `state.json` at this moment, so nobody can say whether something broke off
            pc.at("read state.json", Break::Error(Trouble::InUse));
            let unknown = pc.run(delete).unwrap();
            assert!(matches!(unknown, Err(NotRemoved::NotKept(_))), "{way:?}");
            assert_eq!(pc.read(CSV), None);

            assert_eq!(pc.run(delete).unwrap(), Ok(()), "{way:?}");
            assert_eq!(pc.read(CSV).unwrap(), THREE, "{way:?}");
        }
    }
}

/// A folder in our folder: old Excel files, and a finished CSV that had no place. To Windows a folder is there like a file, and it is not deleted like one.
#[test]
fn everything_of_a_csv_goes_also_what_lies_in_folders() {
    let deletes: [fn(Program) -> Result<(), NotRemoved>; 2] = [
        |world| Home(&world).forget(&take(&world, CSV)?),
        |world| Home(&world).remove(false).map(drop),
    ];
    for delete in deletes {
        let pc = pc_with_saved_work();
        pc.run(|world| {
            let (folder, _) = start_again(&world, CSV).unwrap();
            folder.keep_finished(&world, TWO).unwrap();
        });
        let folder = folder_of(CSV);
        assert!(pc.has_folder(folder.join("workbooks")) && pc.has_folder(folder.join("finished")));
        assert_eq!(pc.run(delete).unwrap(), Ok(()));
        assert!(!pc.has_folder(folder));
        assert_eq!(pc.read(CSV).unwrap(), ONE);
    }
}

/// The window shows where our copies lie, and somebody opens one with a double click. A file from the internet is one there too.
#[test]
fn every_copy_of_a_download_is_a_download() {
    let pc = pc_with_a_csv();
    pc.mark(CSV, |file| file.from_the_internet = true);
    pc.run(|world| {
        let (mut folder, _) = start(&world, CSV).unwrap();
        write(&world, &mut folder, TWO).unwrap();
        folder.keep_finished(&world, THREE).unwrap();
    });
    let copies = ["backup-0001.csv", "finished/products.csv"];
    for copy in copies.map(|name| folder_of(CSV).join(name)) {
        let file = pc.about(&copy);
        assert!(file.unwrap().from_the_internet, "{}", copy.display());
    }
    assert!(pc.about(CSV).unwrap().from_the_internet);
}

/// Only where a writing broke off somebody looks for the CSV: it can lie on a server that does not answer.
#[test]
fn remove_waits_for_no_server() {
    let far = "//server/lists/prices.csv";
    for keep_versions in [true, false] {
        let pc = pc_with_versions();
        pc.write(far, ONE);
        pc.run(|world| {
            take(&world, CSV).unwrap().seen(&world, SAVED, true);
            let (mut folder, _) = start(&world, far).unwrap();
            write(&world, &mut folder, TWO).unwrap();
        });
        pc.unplug("//server/lists");
        let removed = pc.run(|world| Home(&world).remove(keep_versions));
        assert!(removed.unwrap().is_ok());
        assert_eq!(pc.waits(), 0);
    }
}

#[test]
fn remove_touches_nothing_when_windows_keeps_the_entry() {
    let pc = pc_to_leave();
    let before = everything(&pc);
    for keep_versions in [true, false] {
        pc.at("entry off", Break::Error(Trouble::NoRight));
        let removed = pc.run(|world| Home(&world).remove(keep_versions));
        assert_eq!(removed.unwrap(), Err(NotRemoved::Entry(Trouble::NoRight)));
        assert_eq!(everything(&pc), before);
    }
}

// ---- what belongs to no CSV

#[test]
fn settings_are_kept_and_damage_counts_as_empty() {
    let pc = Pc::new();
    let place = Place {
        left: 40,
        top: 30,
        width: 800,
        height: 600,
    };
    let path = Path::new(HOME).join("settings.json");
    pc.run(|world| {
        let home = Home(&world);
        let language = |lang| home.change_settings(|settings| settings.language = Some(lang));
        assert_eq!(home.settings(), Settings::default());
        language(Lang::Ar).unwrap();
        home.change_settings(|settings| settings.place = Some(place))
            .unwrap();
        let both = Settings {
            language: Some(Lang::Ar),
            place: Some(place),
            knows_the_list: false,
        };
        assert_eq!(home.settings(), both, "one does not forget the other");

        let written = pc.about(&path).unwrap().exact;
        language(Lang::Ar).unwrap();
        assert_eq!(pc.about(&path).unwrap().exact, written, "nothing new");
        // a virus scanner has the file at this moment: then nothing is written, and nothing is forgotten
        pc.at("read settings.json", Break::Error(Trouble::InUse));
        assert!(language(Lang::En).is_err());
        assert_eq!(home.settings(), both);

        pc.write(&path, "{\"language\":");
        assert_eq!(home.settings(), Settings::default());
        language(Lang::En).unwrap();
        assert_eq!(home.settings().language, Some(Lang::En));
    });
}

#[test]
fn widths_are_known_by_the_titles_and_the_oldest_go() {
    let pc = pc_with_a_csv();
    pc.run(|world| {
        let home = Home(&world);
        start(&world, CSV).unwrap();
        let keep = |titles: usize, width| home.keep_layout(&titles.to_string(), &layout(width));
        let width = |titles: usize| home.layout(&titles.to_string()).widths;
        assert_eq!(width(0), []);
        for number in 0..201 {
            keep(number, number as f64).unwrap();
        }
        assert_eq!(width(0), [], "200 are enough");
        assert_eq!(width(1), [(0, 1.0)]);
        keep(1, 30.0).unwrap();
        keep(201, 201.0).unwrap();
        assert_eq!(width(2), []);
        assert_eq!(width(1), [(0, 30.0)], "it was used just now");

        home.keep_layout("1", &Layout::default()).unwrap();
        assert_eq!(width(1), [], "forgotten");
        keep(202, 202.0).unwrap();
        assert_eq!(width(3), [(0, 3.0)], "a forgotten one takes no place");

        // a virus scanner has the file at this moment: then nothing is written, and nothing is forgotten
        pc.at("read layouts.json", Break::Error(Trouble::InUse));
        assert!(keep(1, 2.0).is_err());
        assert_eq!(width(200), [(0, 200.0)]);

        let steps = pc.steps().len();
        keep(200, 200.0).unwrap();
        assert_eq!(pc.steps()[steps..], ["read layouts.json"], "nothing new");
    });
}

#[test]
fn the_log_holds_numbers_and_never_grows_too_long() {
    let pc = pc_with_a_csv();
    let path = Path::new(HOME).join("log.txt");
    let log = || String::from_utf8(pc.read(&path).unwrap()).unwrap();
    pc.run(|world| {
        let home = Home(&world);
        start(&world, CSV).unwrap();
        home.log(Logged::Opened {
            rows: 411,
            columns: 9,
        });
        home.log(Logged::Nothing);
        pc.clock("2026-12-25T14:31:05");
        home.log(Logged::Changes {
            changed: 3,
            added: 1,
            removed: 0,
            unclear: 2,
        });
        home.log(Logged::Written);
        home.log(Logged::Undone);
        home.log(Logged::Stopped("csv-in-use"));
        let wanted = "2026-12-25T14:30:00 opened rows=411 columns=9\r\n\
                      2026-12-25T14:30:00 nothing\r\n\
                      2026-12-25T14:31:05 changes changed=3 added=1 removed=0 unclear=2\r\n\
                      2026-12-25T14:31:05 written\r\n\
                      2026-12-25T14:31:05 undone\r\n\
                      2026-12-25T14:31:05 stopped why=csv-in-use\r\n";
        assert_eq!(log(), wanted);

        let line = "2026-12-25T14:30:00 nothing\r\n";
        pc.write(&path, line.repeat(1_000_000 / line.len()));
        home.log(Logged::Nothing);
        assert!(log().len() < 1_000_100);
        home.log(Logged::Written);
        home.log(Logged::Written);
        let log = log();
        assert!((499_000..501_000).contains(&log.len()), "{}", log.len());
        assert!(log.lines().all(|line| line.starts_with("2026-12-25T14:3")));
        assert!(log.ends_with("written\r\n"));

        // nobody waits for the log
        pc.guard(HOME, Trouble::NoRight);
        home.log(Logged::Nothing);
    });
}

#[test]
fn a_changed_sample_is_a_csv_like_every_other() {
    let pc = Pc::new();
    let name = |number| Path::new(HOME).join(format!("sample-products{number}.csv"));
    pc.run(|world| {
        let home = Home(&world);
        let first = home.sample(EN).unwrap();
        assert_eq!(first, name(""));
        assert_eq!(home.sample(EN), Ok(first.clone()), "nobody has changed it");
        pc.write(&first, "somebody has worked with it");
        assert_eq!(home.sample(EN), Ok(name(" (2)")));
        // the same name in Arabic, with other words in the file
        let arabic = home.sample(Words(Lang::Ar)).unwrap();
        assert_eq!(arabic, name(" (3)"));
        assert!(
            String::from_utf8(pc.read(arabic).unwrap())
                .unwrap()
                .contains("قهوة")
        );
        home.remove(true).unwrap();
        assert_eq!(on_top(&pc), ["sample-products.csv"]);
    });
}
