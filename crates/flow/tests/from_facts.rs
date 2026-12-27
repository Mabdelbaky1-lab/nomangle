//! The windows, made from plain facts. Each one that has a drawing must be the page of `samples.rs`, to the last letter; the others must be complete.
//!
//! `samples.rs` was written by hand beside the drawings, so it is the goal. This test says that the functions reach it. That the program really calls them
//! with these facts is the work of `drawn.rs`.

mod checks;
mod made;

use std::path::Path;

use made::{Made, item, keep_or};
use nomangle_core::{
    Alphabet, Choice, Col, ColumnSummary, Damage, FileHarm, Harm, HarmAt, Item, Kind, LookAt,
    Refused, Reply, Step, Stop,
};
use nomangle_flow::asking::{self, asks};
use nomangle_flow::excerpt::{self, Reading};
use nomangle_flow::folder::Stopped;
use nomangle_flow::home::NotRemoved;
use nomangle_flow::listing::{self, Listing};
use nomangle_flow::numbers::{Did, Numbers};
use nomangle_flow::own::NotKept;
use nomangle_flow::page::{Button, NAMES, NOT_DRAWN, Page, id};
use nomangle_flow::pages::{self, AfterWriting, Recent, Rescue, Same, Second, Version, Waiting};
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

/// She has pressed "Write", and the workbook is still open.
fn wrote(did: Did) -> AfterWriting {
    AfterWriting {
        did,
        open: 0,
        by_itself: false,
        in_excel: true,
        is_new: false,
        is_apart: false,
    }
}

/// The drawn window with this name, made by the program.
fn made(name: &str, w: Words) -> Page {
    let staff = pick(w, "staff.csv", "الموظفون.csv");
    match name {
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
        "same" => pages::same(w, FILE, Same::default()),
        "written" => pages::written(w, FILE, &wrote(cells(3)), false),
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
            let second = Second {
                name,
                ours: false,
                is_apart: true,
            };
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
            pages::close_unwritten(w, FILE, &[w.n("part.cells", 3)], vec![write])
        }
        "cannot-quote" => {
            let refused = Refused::OpenQuote { line: 1042 };
            let mut orders = "1,\"x\",1.00,1\n".repeat(1040);
            orders += "1041,\"Olive soap 100 g\",4.50,2\n1042,\"Clay cup, small,12.00,3\n";
            orders += "1043,Copper tray 30 cm,22.00,1\n1044,x,1.00,1\n";
            let excerpt = excerpt::open_quote(&orders, 1042);
            let why = reasons::not_opened(w, FILE, &refused);
            pages::cannot_open(w, "orders.csv", why, excerpt, false)
        }
        "cannot-rows" => {
            let why = reasons::not_opened(w, FILE, &Refused::TooManyRows(1_312_540));
            pages::cannot_open(w, "sensors-2026.csv", why, vec![], false)
        }
        "cannot-locked" => {
            let kept = Path::new("kept.csv");
            let why = not_written(w, Trouble::InUse, Some("Microsoft Excel"), kept);
            pages::cannot_write(w, FILE, false, why, true, None)
        }
        "lost" => pages::rescue(w, FILE, Rescue::Lost),
        "check-after" => pages::rescue(w, FILE, Rescue::CheckAfter),
        "damage" => damage(w),
        "pc" => {
            let folder = "C:\\Users\\Sara\\NoMangle";
            pages::pc(w, folder, Some(38 << 20), true, Stands::Firm)
        }
        "remove" => pages::remove(w, Some(38 << 20), true),
        "ask" => question(w, &unclear(w)),
        "ask-alone" => question(w, &alone(w)),
        "changed-3" => list(w, &changed_3(w)),
        "changed-300" => list(w, &changed_300(w)),
        "unclear" => list(w, &unclear(w)),
        "sorted" => list(w, &sorted(w)),
        "columns" => list(w, &columns(w)),
        "back" => list(w, &back(w)),
        _ => panic!("nobody makes the page {name}"),
    }
}

// ---- the list and the questions ----

/// The CSV has this trouble, and the finished one lies at `kept`.
fn not_written(w: Words, trouble: Trouble, holder: Option<&str>, kept: &Path) -> Vec<String> {
    let why = Stopped {
        stop: Stop::CannotWrite,
        why: Some(trouble),
    };
    reasons::not_written(w, FILE, why, holder, kept)
}

fn list(w: Words, made: &Made) -> Page {
    let asks = asks(&made.outcome);
    made.look(|facts| Listing::new(w, facts, &asks, false).page(false, ""))
}

fn question(w: Words, made: &Made) -> Page {
    let asks = asks(&made.outcome);
    made.look(|facts| asking::page(w, facts, &asks, 0, 0, false).unwrap())
}

const PRICE: Col = Col::Old(4);
const STOCK: Col = Col::Old(5);
const PHONE: Col = Col::Old(6);

/// What stands in the rows that no drawing shows.
fn notebook(w: Words, row: usize) -> (String, String) {
    let name = pick(w, "Notebook, ruled", "دفتر ملاحظات");
    (format!("{name} {row}"), format!("{}.00", 10 + row % 7))
}

/// The invented shop with 420 rows. `known`: the rows that a drawing shows, with their name and what stands in one of their columns.
fn products(w: Words, known: &[(usize, &str, Col, &str)]) -> Made {
    let titles = [
        "No.",
        "Code",
        pick(w, "Name", "الاسم"),
        "Size",
        pick(w, "Price", "السعر"),
        pick(w, "Stock", "الكمية"),
        pick(w, "Supplier phone", "جوال المورّد"),
    ];
    let mut rows = vec![titles.map(str::to_owned)];
    for row in 2..=420 {
        let mut cells = [""; 7].map(str::to_owned);
        cells[0] = row.to_string();
        (cells[2], cells[4]) = notebook(w, row);
        for (_, name, column, text) in known.iter().filter(|one| one.0 == row) {
            cells[2] = (*name).to_owned();
            if let Col::Old(column) = column {
                cells[*column] = (*text).to_owned();
            }
        }
        rows.push(cells);
    }
    let lines = rows
        .iter()
        .map(|cells| format!("\"{}\"\n", cells.join("\",\"")));
    let mut made = Made::new(FILE, &lines.collect::<String>());
    made.name = Some(2);
    made
}

fn coffee(w: Words) -> (usize, &'static str, Col, &'static str) {
    let name = pick(w, "Cardamom coffee 250 g", "قهوة بالهيل 250 جم");
    (5, name, PRICE, "13.50")
}

fn cup(w: Words, stock: &'static str) -> (usize, &'static str, Col, &'static str) {
    let name = pick(w, "Clay cup, small", "كوب فخار، صغير");
    (9, name, STOCK, stock)
}

fn changed_3(w: Words) -> Made {
    let syrup = pick(w, "Date syrup 500 ml", "دبس تمر 500 مل");
    let rows = [coffee(w), cup(w, "0"), (14, syrup, PHONE, "07700900118")];
    let mut made = products(w, &rows);
    made.change(5, PRICE, "14.00");
    made.change(9, STOCK, "24");
    made.change(14, PHONE, "07700900161");
    made
}

/// All 300 changes: five percent more, and three that are typed wrong.
fn changed_300(w: Words) -> Made {
    let rows = [
        (
            2,
            pick(w, "Arabic coffee 500 g", "قهوة عربية 500 جم"),
            "32.00",
            "33.60",
        ),
        (
            3,
            pick(w, "Dates, box 1 kg", "تمر، علبة 1 كجم"),
            "18.00",
            "18.90",
        ),
        (5, coffee(w).1, "13.50", "14.18"),
        (
            6,
            pick(w, "Sidr honey 250 g", "عسل سدر 250 جم"),
            "45.00",
            "47.25",
        ),
        (
            7,
            pick(w, "Copper tray 30 cm", "صينية نحاس 30 سم"),
            "22.00",
            "23.10",
        ),
        (8, pick(w, "Incense burner", "مبخرة"), "9.50", "9.98"),
    ];
    let looks = [
        (
            118,
            pick(w, "Olive soap 100 g", "صابون زيت الزيتون 100 جم"),
            "4.50",
            "450.00",
            LookAt::High(100),
        ),
        (
            203,
            pick(w, "Rose water 250 ml", "ماء ورد 250 مل"),
            "9.95",
            "",
            LookAt::Empty,
        ),
        (
            251,
            pick(w, "Linen bag, blue", "حقيبة كتان، زرقاء"),
            "12.00",
            "0.00",
            LookAt::Zero,
        ),
    ];
    let known = rows
        .iter()
        .map(|(row, name, old, _)| (*row, *name, PRICE, *old));
    let known = known.chain(
        looks
            .iter()
            .map(|(row, name, old, ..)| (*row, *name, PRICE, *old)),
    );
    let mut made = products(w, &known.collect::<Vec<_>>());
    for (row, _, _, new) in rows {
        made.change(row, PRICE, new);
    }
    for row in 9..=302 {
        match looks.iter().find(|look| look.0 == row) {
            Some((_, _, _, new, look)) => made.change(row, PRICE, new).look.push(*look),
            None => {
                let new = [
                    "10.50", "11.55", "12.60", "13.65", "14.70", "15.75", "16.80",
                ];
                made.change(row, PRICE, new[row % 7]).look.clear();
            }
        }
    }
    assert_eq!(made.changed.len(), 300);
    made.sums = vec![ColumnSummary {
        column: PRICE,
        count: 300,
        look: vec![],
        filled: 0,
        emptied: 1,
        up: 298,
        down: 1,
        step: Some(Step::Percent("5".into(), 297)),
        same: vec![],
        part: None,
        examples: vec![],
    }];
    made
}

/// Ten clear changes, and three questions.
fn unclear(w: Words) -> Made {
    let tea = pick(w, "Saffron tea 50 g", "شاي بالزعفران 50 جم");
    let sesame = pick(w, "Sesame bars, 12 pieces", "سمسمية، 12 قطعة");
    let gift = pick(w, "Gift box, large", "علبة هدايا، كبيرة");
    let prices = [
        (
            2,
            pick(w, "Arabic coffee 500 g", "قهوة عربية 500 جم"),
            "32.00",
            "33.00",
        ),
        (
            3,
            pick(w, "Dates, box 1 kg", "تمر، علبة 1 كجم"),
            "18.00",
            "18.50",
        ),
        (5, coffee(w).1, "13.50", "14.00"),
        (
            6,
            pick(w, "Sidr honey 250 g", "عسل سدر 250 جم"),
            "45.00",
            "47.00",
        ),
        (
            17,
            pick(w, "Dried mint 50 g", "نعناع مجفف 50 جم"),
            "3.25",
            "3.50",
        ),
    ];
    let mut rows = vec![
        cup(w, "0"),
        (12, tea, PRICE, "14.00"),
        (12, tea, STOCK, "18"),
        (19, sesame, PRICE, "16.00"),
        (31, gift, PRICE, "60.00"),
    ];
    rows.extend(prices.map(|(row, name, old, _)| (row, name, PRICE, old)));
    let mut made = products(w, &rows);
    let date = |row, old, new| keep_or(row, old, Choice::Form, new);
    let dates = vec![
        date(12, "14.00", "2026-05-14"),
        date(19, "16.00", "2026-05-16"),
    ];
    made.ask(Kind::Date, Some(PRICE), dates);
    made.wait(12, STOCK, "30");
    let percent = keep_or(31, "60.00", Choice::New, "10%");
    made.ask(Kind::Percent, Some(PRICE), vec![percent]);
    for (row, _, _, new) in prices {
        made.change(row, PRICE, new);
    }
    made.change(9, STOCK, "24");
    for row in [21, 24, 28, 40] {
        made.change(row, PRICE, "11.50");
    }
    made
}

/// She has said whether this new column goes into the CSV.
fn column(title: &str, said: Choice) -> Item {
    Item {
        row: None,
        old_row: None,
        reply: Some(Reply::Choice(said)),
        ..item(1, Some(""), title, &[(Choice::Out, ""), (Choice::In, "")])
    }
}

fn sorted(w: Words) -> Made {
    let mint = pick(w, "Dried mint 50 g", "نعناع مجفف 50 جم");
    let mut made = products(w, &[coffee(w), (17, mint, PRICE, "3.25")]);
    made.change(5, PRICE, "14.00");
    made.change(17, PRICE, "3.50");
    let candle = pick(w, "Beeswax candle", "شمعة من شمع العسل");
    // in the sorted sheet the last row of the file stands above the new one
    let last = made.outcome.lines.len() - 1;
    for (at, line) in made.outcome.lines.iter_mut().enumerate().skip(30) {
        line.row = Some(if at == last { 30 } else { at + 2 });
    }
    made.add(32, &["", "", candle, "", "6.75", "40", ""], &[]);
    made.outcome.moved = 29;
    made.outcome.moved_by = Some((4, false));
    made
}

fn columns(w: Words) -> Made {
    let mut made = products(w, &[coffee(w), cup(w, "24")]);
    let (brown, white) = (pick(w, "brown", "بني"), pick(w, "white", "أبيض"));
    let colours = [(5, brown), (7, white), (9, brown)];
    let title = pick(w, "Colour", "اللون");
    made.add_column(7, title, &colours);
    made.decide(Kind::Column, Some(Col::New(7)), column(title, Choice::In));
    made.change(5, PRICE, "14.00");
    made.change_back(9, STOCK, "0");
    made
}

/// 18 was written over the opened value, and then a question came into this row.
fn back(w: Words) -> Made {
    let tea = pick(w, "Saffron tea 50 g", "شاي بالزعفران 50 جم");
    let mut made = products(w, &[coffee(w), (12, tea, STOCK, "18")]);
    let typed = keep_or(12, "12", Choice::Form, "2026-05-05");
    made.ask(Kind::Date, Some(STOCK), vec![typed]);
    made.change(5, PRICE, "14.00");
    made.change_back(12, STOCK, "12");
    made.since.takes_back = true;
    made
}

fn alone(w: Words) -> Made {
    let mut made = products(w, &[]);
    let moved = |row| -> Item { keep_or(row, "", Choice::New, "1.00") };
    made.ask(Kind::Alone, Some(PRICE), (2..30).map(moved).collect());
    made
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
    pages::home(w, &files, 0, now(), true)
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
    for name in NAMES {
        for lang in Lang::ALL {
            let drawn = samples::page(name, lang).unwrap();
            let page = made(name, Words(lang));
            checks::check(name, &page);
            assert_eq!(page, drawn, "{name}, {}", lang.name());
        }
    }
}

/// The states that no drawing shows: each window with other facts, and the pages of `NOT_DRAWN`.
fn others(w: Words) -> Vec<(&'static str, Page)> {
    let held = Stopped {
        stop: Stop::NotReadAgain,
        why: Some(Trouble::InUse),
    };
    let not_read_again = reasons::not_written(w, FILE, held, None, Path::new(""));
    let then = at("2026-12-21T09:10:00");
    let kept = Path::new("C:\\Users\\Sara\\NoMangle\\files\\a\\products.csv");
    let second = |ours| Second {
        name: "products (my changes) 2.csv",
        ours,
        is_apart: false,
    };
    let apart = Second {
        is_apart: true,
        ..second(false)
    };
    let mut two = products(w, &[coffee(w), cup(w, "24")]);
    two.change(5, PRICE, "14.00");
    two.change(9, STOCK, "0");
    let two = two.look(|facts| Listing::new(w, facts, &[], false)).news;
    let mut answered = products(w, &[coffee(w), cup(w, "24")]);
    answered.decide(
        Kind::Date,
        Some(PRICE),
        Item {
            reply: Some(Reply::Choice(Choice::Keep)),
            ..keep_or(5, "13.50", Choice::Form, "2026-05-13")
        },
    );
    let waiting = Waiting {
        damage: 1,
        falls_together: false,
        look: Some(0),
        marked: true,
        read_only: true,
        changed: true,
        kept: true,
        always: Some(true),
        unwritten: Some(two),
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
    let unsaid_changes = reasons::not_removed(w, &NotRemoved::Pending(FILE.into()));
    let still_open = reasons::not_removed(w, &NotRemoved::Open(FILE.into()));
    let locked = not_written(w, Trouble::Gone, None, kept);
    let own_rights = not_written(w, Trouble::OwnRights, None, kept);
    let own_folder = reasons::own_folder(
        w,
        &NotKept {
            trouble: Trouble::Full,
            path: kept.into(),
        },
    );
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
            pages::same(
                w,
                FILE,
                Same {
                    order: Some(w.link("changed.moved", &[], id::ORDER)),
                    ..Same::default()
                },
            ),
        ),
        (
            "a question is open",
            pages::written(
                w,
                FILE,
                &AfterWriting {
                    open: 2,
                    by_itself: true,
                    ..wrote(Did::Order)
                },
                true,
            ),
        ),
        (
            "two files, and none has everything",
            pages::written(
                w,
                FILE,
                &AfterWriting {
                    is_new: true,
                    is_apart: true,
                    ..wrote(cells(1))
                },
                false,
            ),
        ),
        (
            "nothing new after a writing",
            pages::same(
                w,
                FILE,
                Same {
                    is_new: true,
                    ..Same::default()
                },
            ),
        ),
        (
            "nothing new but an answer",
            pages::same(
                w,
                FILE,
                Same {
                    held: 1,
                    ..Same::default()
                },
            ),
        ),
        (
            "decided",
            answered
                .look(|facts| listing::decided(w, facts, &asking::decided(facts.outcome), None)),
        ),
        (
            "brought back",
            pages::written(w, FILE, &wrote(Did::Back), false),
        ),
        (
            "a second file",
            pages::written(
                w,
                FILE,
                &AfterWriting {
                    is_new: true,
                    ..wrote(cells(1))
                },
                false,
            ),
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
            pages::conflict(w, FILE, then, now(), apart),
        ),
        (
            "she has brought back an older version",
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
            pages::close_unwritten(w, FILE, &[w.n("part.asks", 1)], vec![write]),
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
            pages::cannot_write(w, FILE, false, locked, true, Some(second(true))),
        ),
        (
            "only a second file helps",
            pages::cannot_write(w, FILE, false, own_rights, false, Some(second(false))),
        ),
        (
            "cannot-locked",
            pages::cannot_write(w, FILE, true, not_read_again, true, None),
        ),
        (
            "nothing helps",
            pages::cannot_write(w, FILE, false, own_folder, false, None),
        ),
        (
            "it depends on the day",
            pages::damage(w, FILE, &unsaid, &[(FileHarm::Lines, Default::default())]),
        ),
        ("no damage", pages::damage(w, FILE, &harmless, &[])),
        (
            "no folder, no entry",
            pages::pc(
                w,
                "C:\\Users\\Sara\\NoMangle",
                None,
                false,
                Stands::Temporary,
            ),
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
        ("forget", pages::forget(w, FILE, 1 << 20, &[])),
        (
            "forget what is not written",
            pages::forget(w, FILE, 1 << 20, &unsaid_changes),
        ),
        (
            "removed",
            pages::removed(w, "C:\\Tools\\nomangle.exe", Stands::Firm),
        ),
        (
            "from the Store, the first window",
            pages::first(w, Stands::Store, true, None),
        ),
        (
            "from the Store, what it changes",
            pages::pc(
                w,
                "C:\\Users\\Sara\\NoMangle",
                Some(1 << 20),
                true,
                Stands::Store,
            ),
        ),
        (
            "from the Store, removed",
            pages::removed(
                w,
                "C:\\Program Files\\WindowsApps\\nomangle.exe",
                Stands::Store,
            ),
        ),
        (
            "still open",
            pages::with_reason(pages::remove(w, None, true), &still_open),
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
    assert!(!has(&pages::home(w, &[never], 0, now(), true), id::UNDO));
    // no folder yet: nothing to show
    assert!(!has(
        &pages::pc(w, "x", None, true, Stands::Firm),
        id::SHOW_IN_FOLDER
    ));
    // while something is written nothing can be pressed twice
    let page = pages::writing(
        w,
        FILE,
        &pages::undo(w, FILE, &[Version::First(now())], 0, now()),
    );
    assert!(page.buttons.iter().all(|button| !button.enabled));
    // from a temporary folder nothing goes into the right-click menu, and there is no box for it
    assert!(
        pages::first(w, Stands::Temporary, true, None)
            .tick
            .is_none()
    );
    let page = pages::pc(w, "x", Some(1), false, Stands::Temporary);
    assert!(page.tick.is_none());
    // Windows takes a program from the Store away, so nobody is sent to its file
    assert!(has(
        &pages::removed(w, "x", Stands::Firm),
        id::SHOW_IN_FOLDER
    ));
    let page = pages::removed(w, "x", Stands::Store);
    assert!(!has(&page, id::SHOW_IN_FOLDER) && page.headline.contains("Uninstall"));
}

#[test]
fn the_blue_button_never_deletes_for_good() {
    let w = Words(Lang::En);
    assert_eq!(pages::forget(w, FILE, 1, &[]).main, Some(id::HARMLESS));
    // the box that keeps the earlier versions is ticked
    let remove = pages::remove(w, Some(1), true);
    assert_eq!(remove.tick.map(|tick| tick.on), Some(true));
}
