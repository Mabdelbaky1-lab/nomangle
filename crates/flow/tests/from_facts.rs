//! The windows, made from plain facts. Each one that has a drawing must be the page of `samples.rs`, to the last letter; the others must be complete.
//!
//! `samples.rs` was written by hand beside the drawings, so it is the goal. This test says that the functions reach it. That the program really calls them
//! with these facts is the work of `drawn.rs`.

#[allow(dead_code)] // every test file uses other parts of it
mod checks;

use nomangle_core::{Alphabet, Damage, FileHarm, Harm, HarmAt, Refused};
use nomangle_flow::excerpt::{self, Reading};
use nomangle_flow::numbers::{Did, Numbers};
use nomangle_flow::page::{Button, NAMES, NOT_DRAWN, Page, id};
use nomangle_flow::pages::{self, Recent, Rescue, Second, Version, Waiting};
use nomangle_flow::texts::Words;
use nomangle_flow::world::{Lang, Moment, Stands, Trouble};
use nomangle_flow::{reasons, samples};

const FILE: &str = "products.csv";

/// One of the names that `samples.rs` has in two languages.
fn pick<'a>(w: Words, english: &'a str, arabic: &'a str) -> &'a str {
    match w.0 {
        Lang::En => english,
        Lang::Ar => arabic,
    }
}

fn at(text: &str) -> Moment {
    text.parse().unwrap()
}

fn now() -> Moment {
    at("2026-12-25T14:40:00")
}

fn cells(cells: usize) -> Did {
    Did::Changes(Numbers {
        cells,
        ..Numbers::default()
    })
}

/// The drawn window with this name, made by the program. `None`: a list or a question, see the end of this file.
fn made(name: &str, w: Words) -> Option<Page> {
    let staff = pick(w, "staff.csv", "الموظفون.csv");
    Some(match name {
        "first" => pages::first(w, Stands::Firm, true, Some("Microsoft Excel")),
        "home" => home(w, staff),
        "waiting" => {
            let facts = Waiting {
                damage: 1284,
                look: Some(3),
                ..Waiting::default()
            };
            pages::waiting(w, FILE, &facts)
        }
        "same" => pages::same(w, FILE, None),
        "written" => pages::written(w, FILE, &cells(3), 0, false),
        "alphabet" => {
            let read = |line: &str, number| Reading {
                line: line.into(),
                letters: Alphabet::Windows(number),
            };
            let readings = [
                read("سمير النموذجي;المحاسبة;007", 1256),
                read("ÓãíÑ ÇáäãæÐÌí;ÇáãÍÇÓÈÉ;007", 1252),
                read("ΣγνΡ ΗαδγζΠΜν;ΗαγΝΗΣΘΙ;007", 1253),
            ];
            pages::alphabet(w, staff, &readings, 0, true)
        }
        "again" => pages::again(w, FILE, at("2026-12-24T16:48:10"), now()),
        "conflict" => {
            let name = pick(w, "staff (my changes).csv", "الموظفون (تعديلاتي).csv");
            let second = Second { name, ours: false };
            pages::conflict(w, staff, at("2026-12-25T14:36:59"), now(), second)
        }
        "undo" => {
            let versions = [
                Version::Before(at("2026-12-25T14:32:00"), cells(3)),
                Version::Before(at("2026-12-25T11:05:00"), cells(40)),
                Version::Before(at("2026-12-24T16:48:00"), cells(1)),
                Version::First(at("2026-12-21T09:10:00")),
            ];
            pages::undo(w, FILE, &versions, 0, now())
        }
        "close-early" => pages::close_early(w, FILE),
        "close-unwritten" => {
            let write = Button::new(id::MAIN, w.n("changed.write", 3));
            pages::close_unwritten(w, FILE, &[w.n("part.cells", 3)], write)
        }
        "cannot-quote" => {
            let refused = Refused::OpenQuote { line: 1042 };
            let mut orders = "1,\"x\",1.00,1\n".repeat(1040);
            orders += "1041,\"Olive soap 100 g\",4.50,2\n1042,\"Clay cup, small,12.00,3\n";
            orders += "1043,Copper tray 30 cm,22.00,1\n1044,x,1.00,1\n";
            let excerpt = excerpt::open_quote(&orders, 1042);
            let why = reasons::not_opened(w, &refused);
            pages::cannot_open(w, "orders.csv", why, excerpt, false)
        }
        "cannot-rows" => {
            let why = reasons::not_opened(w, &Refused::TooManyRows(1_312_540));
            pages::cannot_open(w, "sensors-2026.csv", why, vec![], false)
        }
        "cannot-locked" => {
            let kept = std::path::Path::new("kept.csv");
            let why = reasons::not_written(w, Trouble::InUse, Some("Microsoft Excel"), kept);
            pages::cannot_write(w, FILE, why, true, None)
        }
        "lost" => pages::rescue(w, FILE, Rescue::Lost),
        "check-after" => pages::rescue(w, FILE, Rescue::CheckAfter),
        "damage" => damage(w),
        "pc" => {
            let folder = "C:\\Users\\Sara\\NoMangle";
            pages::pc(w, folder, Some(38 << 20), true, true)
        }
        "remove" => pages::remove(w, Some(38 << 20), true),
        _ => return None,
    })
}

fn home(w: Words, staff: &str) -> Page {
    let file = |name: &str, last, always| Recent {
        name: name.into(),
        path: format!("C:\\Users\\Sara\\Documents\\{name}"),
        last,
        always,
    };
    let both = Did::Changes(Numbers {
        cells: 1,
        added: 2,
        ..Numbers::default()
    });
    let files = [
        file(FILE, Some((at("2026-12-25T14:32:00"), cells(3))), false),
        file(staff, Some((at("2026-12-24T16:48:00"), both)), false),
        file(
            "stock-week-51.csv",
            Some((at("2026-12-24T09:15:00"), cells(112))),
            true,
        ),
        file("countries.csv", None, false),
    ];
    pages::home(w, &files, 0, now())
}

fn damage(w: Words) -> Page {
    let one = |harm, count, before: &str, after: &str| {
        let example = HarmAt {
            row: 5,
            column: 1,
            before: before.into(),
            after: Some(after.into()),
        };
        (harm, (count, vec![example]))
    };
    let found = Damage {
        cells: [
            one(Harm::Zeros, 614, "07700900118", "7700900118"),
            one(Harm::Long, 230, "281000004512345678", "2.81E+17"),
            one(Harm::Date, 31, "1-2", "2-Jan"),
            one(Harm::Power, 7, "1E5", "1.00E+05"),
            one(Harm::Trail, 402, "13.50", "13.5"),
        ]
        .into(),
        file: vec![],
    };
    let pair = |now: &str, then: &str| [now.to_owned(), then.to_owned()];
    let examples = [
        (
            FileHarm::Quotes,
            pair(
                pick(w, "\"Gift box\"", "\"مبخرة\""),
                pick(w, "Gift box", "مبخرة"),
            ),
        ),
        (FileHarm::Lines, pair("LF", "CRLF")),
        (
            FileHarm::Letters,
            pair(pick(w, "Café", "قهوة"), pick(w, "CafÃ©", "Ù‚Ù‡ÙˆØ©")),
        ),
    ];
    pages::damage(w, FILE, &found, &examples)
}

#[test]
fn every_window_is_the_one_that_was_drawn() {
    let mut missing = vec![];
    for name in NAMES {
        for lang in Lang::ALL {
            let drawn = samples::page(name, lang).unwrap();
            match made(name, Words(lang)) {
                Some(page) => assert_eq!(page, drawn, "{name}, {}", lang.name()),
                None => missing.push(name),
            }
        }
    }
    missing.dedup();
    // START: the lists and the questions come from `listing.rs`
    let listing = [
        "changed-3",
        "changed-300",
        "unclear",
        "sorted",
        "columns",
        "back",
        "ask",
        "ask-alone",
    ];
    assert_eq!(missing, listing);
}

#[test]
fn the_list_of_the_files_ends_at_some_point() {
    let w = Words(Lang::En);
    let file = |number| Recent {
        name: format!("{number}.csv"),
        path: format!("C:\\{number}.csv"),
        last: None,
        always: false,
    };
    let files: Vec<Recent> = (1..=60).map(file).collect();
    let rows = pages::home(w, &files, 0, now()).list.unwrap().rows;
    assert_eq!(rows.len(), 50);
    assert_eq!(rows[0].cells[0].text, "1.csv", "the newest one");
}

/// The states that no drawing shows: each window with other facts, and the six pages of `NOT_DRAWN`.
fn others(w: Words) -> Vec<(&'static str, Page)> {
    let then = at("2026-12-21T09:10:00");
    let kept = std::path::Path::new("C:\\Users\\Sara\\NoMangle\\files\\a\\products.csv");
    let second = |ours| Second {
        name: "products (my changes) 2.csv",
        ours,
    };
    let waiting = Waiting {
        damage: 1,
        look: Some(0),
        marked: true,
        read_only: true,
        changed: true,
        kept: true,
    };
    let write = Button::new(id::MAIN, w.n("changed.write", 0)).when(false);
    let harm = |harm, before: &str| {
        let example = HarmAt {
            row: 1,
            column: 1,
            before: before.into(),
            after: None,
        };
        (harm, (1, vec![example]))
    };
    let unsaid = Damage {
        cells: [harm(Harm::Date, "1-2"), harm(Harm::Formula, "=1+1")].into(),
        file: vec![],
    };
    let harmless = Damage {
        cells: [].into(),
        file: vec![],
    };
    let waits = pages::waiting(w, FILE, &waiting);
    let locked = reasons::not_written(w, Trouble::Gone, None, kept);
    let own_rights = reasons::not_written(w, Trouble::OwnRights, None, kept);
    let own_folder = reasons::own_folder(w, Trouble::Full, kept);
    vec![
        (
            "in the folder for downloads",
            pages::first(w, Stands::Downloads, true, None),
        ),
        (
            "out of a .zip file",
            pages::first(w, Stands::Temporary, false, Some("LibreOffice Calc")),
        ),
        ("everything at once", waits.clone()),
        (
            "is being written",
            pages::writing(
                w,
                FILE,
                &pages::undo(w, FILE, &[Version::First(then)], 0, now()),
            ),
        ),
        (
            "only the order",
            pages::same(w, FILE, Some(w.link("changed.moved", &[], id::ORDER))),
        ),
        (
            "a question is open",
            pages::written(w, FILE, &Did::Order, 2, true),
        ),
        (
            "brought back",
            pages::written(w, FILE, &Did::Back, 0, false),
        ),
        (
            "all alphabets",
            pages::alphabet(
                w,
                FILE,
                &[Reading {
                    line: "R\u{e9}mi".into(),
                    letters: Alphabet::Windows(1252),
                }],
                0,
                false,
            ),
        ),
        (
            "changed three days ago",
            pages::conflict(w, FILE, then, now(), second(false)),
        ),
        (
            "what others wrote",
            pages::undo(
                w,
                FILE,
                &[
                    Version::Unknown(then),
                    Version::Before(then, Did::Order),
                    Version::Before(then, Did::Back),
                ],
                2,
                now(),
            ),
        ),
        (
            "nothing is clear",
            pages::close_unwritten(w, FILE, &[w.n("part.asks", 1)], write),
        ),
        (
            "a moment later",
            pages::cannot_open(
                w,
                FILE,
                vec![reasons::not_read(w, Trouble::InUse, None)],
                vec![],
                true,
            ),
        ),
        (
            "the folder is gone",
            pages::cannot_write(w, FILE, locked, true, Some(second(true))),
        ),
        (
            "only a second file helps",
            pages::cannot_write(w, FILE, own_rights, false, Some(second(false))),
        ),
        (
            "nothing helps",
            pages::cannot_write(w, FILE, own_folder, false, None),
        ),
        (
            "it depends on the day",
            pages::damage(w, FILE, &unsaid, &[(FileHarm::Lines, Default::default())]),
        ),
        ("no damage", pages::damage(w, FILE, &harmless, &[])),
        (
            "no folder, no entry",
            pages::pc(w, "C:\\Users\\Sara\\NoMangle", None, false, false),
        ),
        ("no versions", pages::remove(w, None, true)),
        ("opening", pages::opening(w, FILE, false)),
        ("Excel is silent", pages::opening(w, FILE, true)),
        ("comparing", pages::comparing(w, FILE)),
        (
            "undone, Excel has the file",
            pages::undone(w, FILE, then, now(), true),
        ),
        (
            "undone from the list of files",
            pages::undone(w, FILE, then, now(), false),
        ),
        ("forget", pages::forget(w, FILE, 1 << 20, false)),
        (
            "forget what is not written",
            pages::forget(w, FILE, 1 << 20, true),
        ),
        ("removed", pages::removed(w, "C:\\Tools\\nomangle.exe")),
        (
            "still open",
            pages::stopped(
                w,
                w.t("remove.head", &[]),
                vec![w.t("remove.open", &[("file", FILE)])],
            ),
        ),
    ]
}

#[test]
fn every_other_window_is_complete() {
    for lang in Lang::ALL {
        let pages = others(Words(lang));
        for (what, page) in &pages {
            checks::check(&format!("{what}, {}", lang.name()), page);
        }
        for name in NOT_DRAWN {
            let made = pages.iter().any(|(_, page)| page.name == name);
            assert!(made, "nobody looks at the page {name}");
        }
    }
}

#[test]
fn what_cannot_be_done_is_grey_or_not_there() {
    let w = Words(Lang::En);
    let has = |page: &Page, id: u16| {
        let mut buttons = page.buttons.iter().chain(&page.foot);
        buttons.any(|button| button.id == id && button.enabled)
    };
    // a file that was never written has no earlier version
    let never = Recent {
        name: FILE.into(),
        path: FILE.into(),
        last: None,
        always: false,
    };
    assert!(!has(&pages::home(w, &[never], 0, now()), id::UNDO));
    // no folder yet: nothing to show
    assert!(!has(
        &pages::pc(w, "x", None, true, true),
        id::SHOW_IN_FOLDER
    ));
    // while something is written nothing can be pressed twice
    let page = pages::writing(
        w,
        FILE,
        &pages::undo(w, FILE, &[Version::First(now())], 0, now()),
    );
    assert!(page.buttons.iter().all(|button| !button.enabled));
    // from a temporary folder there is no entry under "Open with", not even as a box
    assert!(
        pages::first(w, Stands::Temporary, true, None)
            .tick
            .is_none()
    );
    assert!(pages::pc(w, "x", Some(1), false, false).tick.is_none());
}

#[test]
fn the_blue_button_never_deletes_for_good() {
    let w = Words(Lang::En);
    assert_eq!(pages::forget(w, FILE, 1, false).main, Some(id::HARMLESS));
    // the box that keeps the earlier versions is ticked
    let remove = pages::remove(w, Some(1), true);
    assert_eq!(remove.tick.map(|tick| tick.on), Some(true));
}
