//! The 27 windows and states of the drawings, as pages, with invented people, shops and numbers.
//!
//! They were written by hand beside the drawings, before the flow existed: so the windows can be built from the first day. **They are the goal and not the
//! proof:** `tests/drawn.rs` lets the real flow make each of them from real data, and the two must be the same.

use std::ops::Range;

use crate::listing::News;
use crate::numbers::{Did, Numbers};
use crate::page::{
    Answer, Button, Cell, Choice, Column, ColumnKind, Excerpt, Form, List, Page, Row, RowKind,
    Sign, Text, Tick, Tone, id,
};
use crate::pages::{self, AfterWriting, Same, Waiting};
use crate::texts::{Words, counted, counted_key, in_a_cell, isolated, number, size};
use crate::world::{Lang, Stands};

/// One of `page::NAMES`. `None`: there is no drawing with this name.
pub fn page(name: &str, lang: Lang) -> Option<Page> {
    let w = Words(lang);
    Some(match name {
        "first" => first(w),
        "home" => home(w),
        "waiting" => waiting(w),
        "changed-3" => changed_3(w),
        "changed-300" => changed_300(w),
        "unclear" => unclear(w),
        "sorted" => sorted(w),
        "columns" => columns(w),
        "back" => back(w),
        "same" => same(w),
        "written" => written(w),
        "ask" => ask(w, "14.00", "2026-05-14"),
        "ask-alone" => ask_alone(w),
        "alphabet" => alphabet(w),
        "again" => again(w),
        "conflict" => conflict(w),
        "undo" => undo(w),
        "close-early" => close_early(w),
        "close-unwritten" => close_unwritten(w),
        "cannot-quote" => cannot_quote(w),
        "cannot-rows" => cannot_rows(w),
        "cannot-locked" => cannot_locked(w),
        "lost" => lost(w),
        "check-after" => check_after(w),
        "damage" => damage(w),
        "pc" => pc(w),
        "remove" => remove(w),
        _ => return None,
    })
}

/// Windows and states that came after the drawings. The functions of the program itself make most of them, so they show how it is and no goal.
pub const MORE: [&str; 5] = [
    "decided",
    "waiting-more",
    "written-asks",
    "same-new",
    "first-store",
];

/// One of [`MORE`].
pub fn more(name: &str, lang: Lang) -> Option<Page> {
    let w = Words(lang);
    let numbers = |cells| Numbers {
        cells,
        ..Numbers::default()
    };
    Some(match name {
        "decided" => decided(w),
        "waiting-more" => pages::waiting(
            w,
            FILE,
            &Waiting {
                damage: 1284,
                look: Some(0),
                changed: true,
                always: Some(true),
                unwritten: Some(News {
                    numbers: numbers(2),
                    moved: None,
                    asks: 1,
                    is_right: true,
                }),
                ..Waiting::default()
            },
        ),
        "written-asks" => pages::written(
            w,
            FILE,
            &AfterWriting {
                did: Did::Changes(numbers(10)),
                open: 3,
                by_itself: false,
                in_excel: true,
                is_new: false,
                is_apart: false,
            },
            false,
        ),
        "same-new" => pages::same(
            w,
            FILE,
            Same {
                order: None,
                is_new: true,
                held: 1,
            },
        ),
        "first-store" => pages::with_another_entry(w, pages::first(w, Stands::Store, true, None)),
        _ => return None,
    })
}

/// The question again, with values that Windows would like to understand: they must be seen exactly like this. For `nomangle-pictures --check`.
pub fn hard(lang: Lang) -> Page {
    ask(Words(lang), "R&D <a>x</a> {n}", "&&5% \"a\\nb\"")
}

const FILE: &str = "products.csv";
/// All that lies in our folder.
const SIZE: u64 = 40_000_000;

fn pick(w: Words, english: &'static str, arabic: &'static str) -> &'static str {
    match w.0 {
        Lang::En => english,
        Lang::Ar => arabic,
    }
}
fn write(w: Words, n: usize) -> Button {
    Button::new(id::MAIN, w.n("changed.write", n))
}
fn harmless(w: Words, key: &str) -> Button {
    Button::new(id::HARMLESS, w.t(key, &[]))
}
fn tick(w: Words, id: u16, key: &str, on: bool) -> Option<Tick> {
    Some(Tick {
        id,
        text: w.t(key, &[]),
        on,
        help: String::new(),
    })
}
fn always(w: Words, on: bool) -> Option<Tick> {
    let help = w.t("changed.always.tip", &[]);
    tick(w, id::TICK, "changed.always", on).map(|tick| Tick { help, ..tick })
}
fn answer(w: Words, id: u16, key: &str, note: Option<&str>) -> Answer {
    Answer {
        id,
        text: w.t(key, &[]),
        note: note.map_or(String::new(), |note| w.t(note, &[])),
    }
}

// ---- the start ----

fn first(w: Words) -> Page {
    Page {
        name: "first",
        width: 560,
        title: w.app(),
        sign: Sign::Ours,
        headline: w.t("home.head", &[]),
        lines: vec![w.s("home.body", &[])],
        answers: vec![
            answer(w, id::OPEN, "home.open", Some("home.open.note")),
            answer(w, id::SAMPLE, "home.sample", Some("home.sample.note")),
        ],
        tick: tick(w, id::MENU_ENTRY, "home.entry", true),
        foot: vec![Button::new(id::WHAT_CHANGES, w.t("home.pc", &[]))],
        language: Some((w.t("home.language", &[]), w.0)),
        main: Some(id::OPEN),
        close: id::HARMLESS,
        ..Page::default()
    }
}

fn home(w: Words) -> Page {
    let day = |key: &str, clock: &str| Cell::value(w.t(key, &[("clock", clock)]));
    let asks = |yes: bool| {
        Cell::value(w.t(
            ["home.recent.asks.no", "home.recent.asks.yes"][usize::from(yes)],
            &[],
        ))
    };
    let both = [w.n("part.cells", 1), w.n("part.added", 2)];
    let both = both.join(&w.t("part.join", &[]));
    let file = |name: &str| Cell {
        whole: Some(format!("C:\\Users\\Sara\\Documents\\{name}")),
        ..Cell::value(name)
    };
    let rows = vec![
        vec![
            file(FILE),
            day("time.today.start", "14:32"),
            Cell::value(w.n("part.cells", 3)),
            asks(true),
        ],
        vec![
            file(pick(w, "staff.csv", "الموظفون.csv")),
            day("time.yesterday.start", "16:48"),
            Cell::value(both),
            asks(true),
        ],
        vec![
            file("stock-week-51.csv"),
            day("time.yesterday.start", "09:15"),
            Cell::value(w.n("part.cells", 112)),
            asks(false),
        ],
        vec![
            file("countries.csv"),
            Cell::ours(w.t("home.recent.never", &[])),
            Cell::value(""),
            asks(true),
        ],
    ];
    Page {
        name: "home",
        width: 620,
        title: w.app(),
        headline: w.t("home.recent.head", &[]),
        lines: vec![w.s("home.recent.body", &[])],
        list: Some(List {
            columns: vec![
                Column::new(w.t("home.recent.file", &[]), 32, ColumnKind::Plain),
                Column::new(w.t("home.recent.last", &[]), 23, ColumnKind::Plain),
                Column::new(w.t("home.recent.what", &[]), 28, ColumnKind::Plain),
                Column::new(w.t("home.recent.asks", &[]), 17, ColumnKind::Plain),
            ],
            rows: rows
                .into_iter()
                .map(|cells| Row::new(RowKind::Plain, cells))
                .collect(),
            selected: Some(0),
            ..List::default()
        }),
        small: vec![w.link("home.forget", &[], id::FORGET)],
        tick: always(w, false), // of the selected file
        foot: vec![Button::new(id::WHAT_CHANGES, w.t("home.pc", &[]))],
        language: Some((w.t("home.language", &[]), w.0)),
        buttons: vec![
            Button::new(id::OPEN, w.t("b.open.file", &[])),
            Button::new(id::UNDO, w.t("b.undo.more", &[])),
        ],
        main: Some(id::OPEN),
        close: id::HARMLESS,
        ..Page::default()
    }
}

// ---- while Excel has the file ----

fn waiting(w: Words) -> Page {
    let n = 1284;
    let damage = counted_key("wait.damage", n, w.0);
    let look = w.link("wait.look.hidden", &[("n", "3")], id::PLAIN_LOOK);
    Page {
        name: "waiting",
        width: 560,
        title: w.titled(FILE),
        headline: w.t("wait.head", &[("file", &isolated(FILE))]),
        lines: vec![
            w.s("wait.body", &[]),
            w.link(&damage, &[("n", &number(n))], id::DAMAGE),
            look.toned(Tone::Quiet),
        ],
        close: id::HARMLESS, // the X asks first: `close-early`
        ..Page::default()
    }
}

// ---- the list of changes ----

fn name_title(w: Words) -> &'static str {
    pick(w, "Name", "الاسم")
}
fn price(w: Words) -> &'static str {
    pick(w, "Price", "السعر")
}
fn stock(w: Words) -> &'static str {
    pick(w, "Stock", "الكمية")
}
fn coffee(w: Words) -> &'static str {
    pick(w, "Cardamom coffee 250 g", "قهوة بالهيل 250 جم")
}
fn cup(w: Words) -> &'static str {
    pick(w, "Clay cup, small", "كوب فخار، صغير")
}
fn tea(w: Words) -> &'static str {
    pick(w, "Saffron tea 50 g", "شاي بالزعفران 50 جم")
}
fn arabic_coffee(w: Words) -> &'static str {
    pick(w, "Arabic coffee 500 g", "قهوة عربية 500 جم")
}
fn dates(w: Words) -> &'static str {
    pick(w, "Dates, box 1 kg", "تمر، علبة 1 كجم")
}
fn honey(w: Words) -> &'static str {
    pick(w, "Sidr honey 250 g", "عسل سدر 250 جم")
}
fn mint(w: Words) -> &'static str {
    pick(w, "Dried mint 50 g", "نعناع مجفف 50 جم")
}

/// The rows that no drawing shows are notebooks, for 10.00 to 16.00. -> the name and the price
fn notebook(w: Words, at: usize) -> (String, usize) {
    let name = pick(w, "Notebook, ruled", "دفتر ملاحظات");
    (format!("{name} {at}"), 10 + at % 7)
}

fn or_empty(w: Words, text: &str) -> Cell {
    match text {
        "" => Cell::ours(w.t("changed.empty", &[])),
        text => Cell::value(text),
    }
}
/// `at`: the number of the row that Excel shows. `now`: the old value, the new one.
fn change(w: Words, kind: RowKind, at: usize, place: [&str; 2], now: [&str; 2]) -> Row {
    let mut cells = vec![
        Cell::value(at.to_string()),
        Cell::value(place[0]),
        Cell::value(place[1]),
    ];
    cells.extend(now.map(|text| or_empty(w, text)));
    Row::new(kind, cells)
}
fn plain_change(w: Words, at: usize, place: [&str; 2], now: [&str; 2]) -> Row {
    change(w, RowKind::Plain, at, place, now)
}
fn group(w: Words, key: &str, n: usize) -> Row {
    let heading = w.t(key, &[("n", &number(n))]);
    Row::new(RowKind::Group, vec![Cell::ours(heading)])
}

/// What the seven lists have in common. With notes the window is wider.
fn list(w: Words, name: &'static str, parts: &[String], rows: Vec<Row>, writes: usize) -> Page {
    let lines = rows.iter().filter(|row| row.kind != RowKind::Group);
    let notes = lines.map(|row| row.cells.len()).max() == Some(6);
    let shares: &[u16] = match notes {
        true => &[7, 32, 12, 13, 13, 23],
        false => &[8, 37, 17, 19, 19],
    };
    let titles = [
        (w.t("changed.row", &[]), ColumnKind::Number),
        (name_title(w).to_owned(), ColumnKind::Plain),
        (w.t("changed.col", &[]), ColumnKind::Plain),
        (w.t("changed.old", &[]), ColumnKind::Plain),
        (w.t("changed.new", &[]), ColumnKind::New),
        (w.t("changed.note", &[]), ColumnKind::Plain),
    ];
    let form = [
        isolated("UTF-8"),
        w.t("form.sep.comma", &[]),
        w.t("form.quotes.all", &[]),
        w.t("form.lines", &[("kind", &isolated("LF"))]),
    ];
    let form = form.join(&w.t("form.join", &[]));
    let first = rows.iter().filter(|row| row.kind == RowKind::Look).count();
    let look = (first > 0).then(|| w.t("changed.first.aloud", &[("n", &first.to_string())]));
    let aloud: Vec<String> = parts.iter().cloned().chain(look).collect();
    Page {
        name,
        width: if notes || name == "changed-300" {
            760
        } else {
            660
        },
        title: w.titled(FILE),
        headline: w.head(FILE, parts),
        aloud: Some(w.head_aloud(&aloud)),
        lines: vec![w.s("changed.body", &[])],
        list: Some(List {
            columns: titles
                .into_iter()
                .zip(shares)
                .map(|((title, kind), share)| Column::new(title, *share, kind))
                .collect(),
            rows,
            ..List::default()
        }),
        small: vec![
            w.s("changed.form", &[("form", &form)]),
            Text::all_link(w.t("b.copy", &[]), id::COPY),
        ],
        tick: always(w, false),
        buttons: vec![write(w, writes), harmless(w, "b.later")],
        main: Some(id::MAIN),
        close: id::HARMLESS,
        ..Page::default()
    }
}

fn changed_3(w: Words) -> Page {
    let phone = pick(w, "Supplier phone", "جوال المورّد");
    let syrup = pick(w, "Date syrup 500 ml", "دبس تمر 500 مل");
    let rows = vec![
        plain_change(w, 5, [coffee(w), price(w)], ["13.50", "14.00"]),
        plain_change(w, 9, [cup(w), stock(w)], ["0", "24"]),
        plain_change(w, 14, [syrup, phone], ["07700900118", "07700900161"]),
    ];
    list(w, "changed-3", &[w.n("part.cells", 3)], rows, 3)
}

fn changed_300(w: Words) -> Page {
    let look = |at, name, old, new, note: String| {
        let mut row = change(w, RowKind::Look, at, [name, price(w)], [old, new]);
        row.cells.push(Cell::ours(note));
        row
    };
    let up = |at, name: &str, old: &str, new: &str| {
        let mut row = plain_change(w, at, [name, price(w)], [old, new]);
        row.cells.push(Cell::value(""));
        row
    };
    let soap = pick(w, "Olive soap 100 g", "صابون زيت الزيتون 100 جم");
    let rose = pick(w, "Rose water 250 ml", "ماء ورد 250 مل");
    let bag = pick(w, "Linen bag, blue", "حقيبة كتان، زرقاء");
    let tray = pick(w, "Copper tray 30 cm", "صينية نحاس 30 سم");
    let burner = pick(w, "Incense burner", "مبخرة");
    let mut rows = vec![
        group(w, "changed.group.first", 3),
        look(118, soap, "4.50", "450.00", w.n("why.high", 100)),
        look(203, rose, "9.95", "", w.t("why.empty", &[])),
        look(251, bag, "12.00", "0.00", w.t("why.zero", &[])),
        group(w, "changed.group.rest", 297),
        up(2, arabic_coffee(w), "32.00", "33.60"),
        up(3, dates(w), "18.00", "18.90"),
        up(5, coffee(w), "13.50", "14.18"),
        up(6, honey(w), "45.00", "47.25"),
        up(7, tray, "22.00", "23.10"),
        up(8, burner, "9.50", "9.98"),
    ];
    for at in (9..=302).filter(|at| ![118, 203, 251].contains(at)) {
        let (name, price) = notebook(w, at);
        let cents = price * 105;
        let new = format!("{}.{:02}", cents / 100, cents % 100);
        rows.push(up(at, &name, &format!("{price}.00"), &new));
    }
    let sum = [
        w.t("changed.sum.up", &[("n", "298")]),
        w.t("changed.sum.down", &[("n", "1")]),
        w.t("changed.sum.most", &[("step", &isolated("+5%"))]),
        w.t("changed.sum.emptied", &[("n", "1")]),
    ];
    let sum = sum.join(&w.t("form.join", &[]));
    let sum = w.s(
        "changed.sum",
        &[("col", &isolated(price(w))), ("parts", &sum)],
    );
    let mut page = list(w, "changed-300", &[w.n("part.cells", 300)], rows, 300);
    page.lines.push(sum.toned(Tone::Strong));
    if let Some(list) = &mut page.list {
        list.search = Some(w.t("changed.find", &[]));
    }
    page
}

fn unclear(w: Words) -> Page {
    let open = |at, place: [&str; 2], now: [&str; 2], note: &str| {
        let mut row = change(w, RowKind::Unclear, at, place, now);
        row.cells.push(Cell::ours(w.t(note, &[])));
        row
    };
    let clear = |at, place: [&str; 2], now: [&str; 2], note: Cell| {
        let mut row = plain_change(w, at, place, now);
        row.cells.push(note);
        row
    };
    let price = price(w);
    let sesame = pick(w, "Sesame bars, 12 pieces", "سمسمية، 12 قطعة");
    let gift = pick(w, "Gift box, large", "علبة هدايا، كبيرة");
    let none = || Cell::value("");
    let waits = Cell::ours(w.t("changed.waits", &[]));
    let mut rows = vec![
        group(w, "changed.group.asks", 3),
        open(12, [tea(w), price], ["14.00", "2026-05-14"], "q.date.note"),
        clear(12, [tea(w), stock(w)], ["18", "30"], waits),
        open(19, [sesame, price], ["16.00", "2026-05-16"], "q.date.note"),
        open(31, [gift, price], ["60.00", "10%"], "q.percent.note"),
        group(w, "changed.group.rest", 10),
        clear(2, [arabic_coffee(w), price], ["32.00", "33.00"], none()),
        clear(3, [dates(w), price], ["18.00", "18.50"], none()),
        clear(5, [coffee(w), price], ["13.50", "14.00"], none()),
        clear(6, [honey(w), price], ["45.00", "47.00"], none()),
        clear(9, [cup(w), stock(w)], ["0", "24"], none()),
        clear(17, [mint(w), price], ["3.25", "3.50"], none()),
    ];
    for at in [21, 24, 28, 40] {
        let (name, old) = notebook(w, at);
        let old = format!("{old}.00");
        rows.push(clear(at, [&name, price], [&old, "11.50"], none()));
    }
    let parts = [w.n("part.cells", 10), w.n("part.asks", 3)];
    let mut page = list(w, "unclear", &parts, rows, 10);
    page.lines = vec![w.s("changed.asks", &[])];
    asks_first(w, &mut page, 3);
    page.list.as_mut().expect("a list").selected = Some(1);
    page
}

/// While a question is open the main button leads there.
fn asks_first(w: Words, page: &mut Page, asks: usize) {
    let answer = Button::new(id::DECIDE, w.n("changed.answer", asks));
    page.buttons.insert(0, answer);
    page.main = Some(id::DECIDE);
}

/// The two answers that keep something out of the CSV, with what Excel shows there.
fn decided(w: Words) -> Page {
    let rows = [
        (12, tea(w), "14.00", "2026-05-14"),
        (31, coffee(w), "60.00", "6000.00"),
    ];
    let rows = rows.map(|(at, name, old, new)| {
        let mut row = plain_change(w, at, [name, price(w)], [old, new]);
        let keep = w.t("a.keep", &[("old", &isolated(old))]);
        row.cells.push(Cell::ours(in_a_cell(&keep)));
        row
    });
    let mut page = list(w, "decided", &[], rows.into(), 0);
    if let Some(list) = &mut page.list {
        list.columns[4].title = w.t("decided.excel", &[]);
        list.columns[5].title = w.t("decided.answer", &[]);
        list.selected = Some(0);
    }
    Page {
        headline: w.t("decided.head", &[("file", &isolated(FILE))]),
        aloud: None,
        lines: vec![w.s("decided.body", &[])],
        small: vec![],
        tick: None,
        buttons: vec![
            Button::new(id::MAIN, w.t("decided.again", &[])),
            harmless(w, "b.close"),
        ],
        ..page
    }
}

fn sorted(w: Words) -> Page {
    let candle = pick(w, "Beeswax candle", "شمعة من شمع العسل");
    let new = vec![
        Cell::value("32"),
        Cell::value(candle),
        Cell::ours(w.t("changed.newrow", &[])),
        Cell::ours("–"),
        Cell::value(pick(w, "6.75, 40", "6.75، 40")),
    ];
    let rows = vec![
        plain_change(w, 5, [coffee(w), price(w)], ["13.50", "14.00"]),
        plain_change(w, 17, [mint(w), price(w)], ["3.25", "3.50"]),
        Row::new(RowKind::Plain, new),
    ];
    let parts = [w.n("part.cells", 2), w.n("part.added", 1)];
    let mut page = list(w, "sorted", &parts, rows, 3);
    let col = isolated(price(w));
    page.lines
        .push(w.link("changed.sorted", &[("col", &col)], id::ORDER));
    page
}

fn columns(w: Words) -> Page {
    let new = vec![
        Cell::value(""),
        Cell::value(""),
        Cell::value(pick(w, "Colour", "اللون")),
        Cell::ours("–"),
        Cell::value(pick(w, "brown, white", "بني، أبيض")),
        Cell::ours(w.t("changed.newcol", &[])),
    ];
    let mut price = plain_change(w, 5, [coffee(w), price(w)], ["13.50", "14.00"]);
    price.cells.push(Cell::value(""));
    let mut stock = plain_change(w, 9, [cup(w), stock(w)], ["24", "0"]);
    stock.cells.push(Cell::ours(w.t("changed.restored", &[])));
    let rows = vec![Row::new(RowKind::Summary, new), price, stock];
    let parts = [w.n("part.cells", 2), w.n("part.columns", 1)];
    let mut page = list(w, "columns", &parts, rows, 3);
    // she has said that the column goes in
    let answers = w.link("changed.decided", &[("n", "1")], id::ANSWERS);
    page.small.insert(1, answers);
    page
}

fn back(w: Words) -> Page {
    let mut open = change(
        w,
        RowKind::Unclear,
        12,
        [tea(w), stock(w)],
        ["18", "2026-05-05"],
    );
    open.cells.push(Cell::ours(w.t("q.date.note", &[])));
    let mut clear = plain_change(w, 5, [coffee(w), price(w)], ["13.50", "14.00"]);
    clear.cells.push(Cell::value(""));
    let rows = vec![
        group(w, "changed.group.asks", 1),
        open,
        group(w, "changed.group.rest", 1),
        clear,
    ];
    let parts = [w.n("part.cells", 1), w.n("part.asks", 1)];
    let mut page = list(w, "back", &parts, rows, 1);
    page.lines = vec![w.s("changed.back", &[])];
    page.list.as_mut().expect("a list").selected = Some(1);
    page.buttons[0].enabled = false; // the one place where the button that writes is grey
    asks_first(w, &mut page, 1);
    page
}

fn same(w: Words) -> Page {
    Page {
        name: "same",
        width: 560,
        title: w.titled(FILE),
        headline: w.head(FILE, &[w.t("same.part", &[])]),
        lines: vec![w.s("same.body", &[])],
        buttons: vec![Button::new(id::MINIMISE, w.t("b.hide", &[]))],
        main: Some(id::MINIMISE),
        close: id::HARMLESS,
        ..Page::default()
    }
}

fn written(w: Words) -> Page {
    Page {
        name: "written",
        width: 560,
        title: w.titled(FILE),
        sign: Sign::Done,
        headline: w.head(FILE, &[w.n("written.part", 3)]),
        lines: vec![w.s("written.body", &[]), w.s("written.goon", &[])],
        foot: vec![Button::new(id::SHOW_IN_FOLDER, w.t("b.show", &[]))],
        buttons: vec![
            Button::new(id::UNDO, w.t("b.undo", &[])),
            Button::new(id::MINIMISE, w.t("b.hide", &[])),
        ],
        main: Some(id::MINIMISE),
        close: id::HARMLESS,
        ..Page::default()
    }
}

// ---- questions ----

fn question(name: &'static str, width: u16, sign: Sign, title: String) -> Page {
    Page {
        name,
        form: Form::Question,
        width,
        title,
        sign,
        close: id::HARMLESS,
        ..Page::default()
    }
}

fn ask(w: Words, old: &str, new: &str) -> Page {
    let place = [
        ("row", "12"),
        ("name", &isolated(tea(w))),
        ("col", &isolated(price(w))),
    ];
    let (old, new) = (&isolated(old), &isolated(new));
    let title = w.t("ask.count", &[("i", "1"), ("n", "3")]);
    Page {
        headline: w.t("q.date.head", &[]),
        lines: vec![
            w.s("ask.where", &place),
            w.s("ask.old", &[("old", old)]).toned(Tone::Value),
            w.s("ask.new", &[("new", new)]).toned(Tone::Value),
            w.s("q.date.why", &[]),
        ],
        answers: vec![
            Answer {
                id: id::ANSWER,
                text: w.t("a.keep", &[("old", old)]),
                note: w.t("a.keep.note", &[]),
            },
            Answer {
                id: id::ANSWER + 1,
                text: w.t("a.new", &[("new", new)]),
                note: w.t("a.new.note.date", &[]),
            },
            Answer {
                id: id::ANSWER + 2,
                text: w.t("a.again", &[]),
                note: w.t("a.again.note", &[("cell", &isolated("E12"))]),
            },
        ],
        tick: Some(Tick {
            id: id::TICK,
            text: w.t("ask.same", &[("n", "1")]),
            on: false,
            help: String::new(),
        }),
        buttons: vec![harmless(w, "b.cancel")],
        main: Some(id::ANSWER),
        ..question("ask", 470, Sign::Ask, title)
    }
}

fn ask_alone(w: Words) -> Page {
    let col = isolated(price(w));
    let answers = ["keep", "new", "again"].iter().zip(id::ANSWER..);
    Page {
        headline: w.t("q.alone.head", &[("col", &col)]),
        lines: vec![w.s("q.alone.why", &[("n", "28")])],
        answers: answers
            .map(|(what, id)| {
                let key = format!("q.alone.{what}");
                answer(w, id, &key, Some(&format!("{key}.note")))
            })
            .collect(),
        buttons: vec![harmless(w, "b.cancel")],
        main: Some(id::ANSWER),
        ..question("ask-alone", 470, Sign::Ask, w.titled(FILE))
    }
}

fn alphabet(w: Words) -> Page {
    let file = pick(w, "staff.csv", "الموظفون.csv");
    let read = |text: &str, letters: &str| Choice {
        text: isolated(text),
        note: letters.to_owned(),
    };
    Page {
        headline: w.t("abc.head", &[]),
        lines: vec![w.s("abc.body", &[("file", &isolated(file))])],
        choices: vec![
            read("سمير النموذجي;المحاسبة;007", "Windows-1256"),
            read("ÓãíÑ ÇáäãæÐÌí;ÇáãÍÇÓÈÉ;007", "Windows-1252"),
            read("ΣγνΡ ΗαδγζΠΜν;ΗαγΝΗΣΘΙ;007", "Windows-1253"),
        ],
        small: vec![
            w.link("abc.more", &[], id::ALPHABETS),
            w.s("abc.keep", &[]).toned(Tone::Quiet),
        ],
        buttons: vec![
            Button::new(id::MAIN, w.t("b.open", &[])),
            harmless(w, "b.cancel"),
        ],
        main: Some(id::MAIN),
        ..question("alphabet", 470, Sign::Ask, w.app())
    }
}

fn again(w: Words) -> Page {
    let time = w.t("time.yesterday", &[("clock", &isolated("16:48"))]);
    Page {
        headline: w.t("again.head", &[("file", &isolated(FILE))]),
        lines: vec![w.s("again.body", &[("time", &time)])],
        answers: vec![
            answer(w, id::ANSWER, "again.go", None),
            answer(w, id::ANSWER + 1, "again.new", Some("again.new.note")),
        ],
        buttons: vec![harmless(w, "b.cancel")],
        main: Some(id::ANSWER),
        ..question("again", 470, Sign::Ask, w.titled(FILE))
    }
}

fn conflict(w: Words) -> Page {
    let file = pick(w, "staff.csv", "الموظفون.csv");
    let name = pick(w, "staff", "الموظفون");
    let second = w.t("conflict.newname", &[("name", name), ("ext", ".csv")]);
    Page {
        headline: w.t("conflict.head", &[("file", &isolated(file))]),
        lines: vec![w.s("conflict.body", &[("clock", &isolated("14:36"))])],
        answers: vec![
            Answer {
                id: id::ANSWER,
                text: w.t("conflict.second", &[]),
                note: w.t(
                    "conflict.second.note.apart",
                    &[("newfile", &isolated(&second))],
                ),
            },
            answer(
                w,
                id::HARMLESS,
                "conflict.later",
                Some("conflict.later.note"),
            ),
        ],
        main: Some(id::ANSWER),
        ..question("conflict", 470, Sign::Warning, w.titled(file))
    }
}

fn undo(w: Words) -> Page {
    let version = |day: &str, clock: &str, n: usize| {
        let time = w.t(day, &[("clock", &isolated(clock))]);
        Choice {
            text: counted("undo.item", n, w.0, &[("time", &time)]),
            note: String::new(),
        }
    };
    let opened = [
        ("day", "21"),
        ("month", &w.t("month.12", &[])),
        ("year", "2026"),
        ("clock", &isolated("09:10")),
    ];
    let opened = w.t("time.date.start", &opened);
    Page {
        headline: w.t("undo.head", &[("file", &isolated(FILE))]),
        lines: vec![w.s("undo.body", &[])],
        choices: vec![
            version("time.today.start", "14:32", 3),
            version("time.today.start", "11:05", 40),
            version("time.yesterday.start", "16:48", 1),
            Choice {
                text: w.t("undo.item.first", &[("time", &opened)]),
                note: String::new(),
            },
        ],
        buttons: vec![
            Button::new(id::MAIN, w.t("undo.do", &[])),
            harmless(w, "b.cancel"),
        ],
        main: Some(id::MAIN),
        ..question("undo", 470, Sign::Back, w.app())
    }
}

fn close_early(w: Words) -> Page {
    Page {
        headline: w.t("wait.close.head", &[("file", &isolated(FILE))]),
        lines: vec![w.s("wait.close.body", &[])],
        buttons: vec![
            harmless(w, "wait.close.stay"),
            Button::new(id::ANSWER, w.t("wait.close.go", &[])),
        ],
        main: Some(id::HARMLESS),
        ..question("close-early", 470, Sign::Warning, w.titled(FILE))
    }
}

fn close_unwritten(w: Words) -> Page {
    let parts = w.n("part.cells", 3);
    Page {
        headline: w.t("changed.close.head", &[("parts", &parts)]),
        lines: vec![w.s("changed.close.body", &[("file", &isolated(FILE))])],
        buttons: vec![write(w, 3), harmless(w, "changed.close.go")],
        main: Some(id::MAIN),
        ..question("close-unwritten", 470, Sign::Ask, w.titled(FILE))
    }
}

// ---- when it is not possible ----

/// Not opened: only "Close".
fn refused(w: Words, name: &'static str, width: u16, file: &str, lines: Vec<Text>) -> Page {
    Page {
        headline: w.t("no.open", &[("file", &isolated(file))]),
        lines,
        buttons: vec![harmless(w, "b.close")],
        main: Some(id::HARMLESS),
        ..question(name, width, Sign::Warning, w.app())
    }
}

fn cannot_quote(w: Words) -> Page {
    let excerpt = |line: usize, text: &str, mark: Option<Range<usize>>| Excerpt {
        line,
        text: text.to_owned(),
        mark,
    };
    let lines = vec![
        w.s("no.open-quote", &[("line", &isolated("1042"))]),
        w.s("no.open-quote.help", &[]),
        w.s("no.open.safe", &[]),
    ];
    Page {
        excerpt: vec![
            excerpt(1041, "1041,\"Olive soap 100 g\",4.50,2", None),
            excerpt(1042, "1042,\"Clay cup, small,12.00,3", Some(5..6)),
            // no quotation mark can stand behind the open one: it would close it
            excerpt(1043, "1043,Copper tray 30 cm,22.00,1", None),
        ],
        ..refused(w, "cannot-quote", 500, "orders.csv", lines)
    }
}

fn cannot_rows(w: Words) -> Page {
    let (n, max) = (1_312_540, 1_048_576);
    let numbers = [
        ("n", &*number(n)),
        ("max", &*number(max)),
        ("rest", &*number(n - max)),
    ];
    let lines = vec![w.s("no.too-many-rows", &numbers), w.s("no.open.safe", &[])];
    refused(w, "cannot-rows", 470, "sensors-2026.csv", lines)
}

fn cannot_locked(w: Words) -> Page {
    let program = isolated("Microsoft Excel");
    Page {
        headline: w.head(FILE, &[w.t("no.write", &[])]),
        lines: vec![
            w.s("no.csv-in-use.by", &[("program", &program)]),
            w.s("no.write.safe", &[]),
        ],
        buttons: vec![
            Button::new(id::MAIN, w.t("b.retry", &[])),
            harmless(w, "b.close"),
        ],
        main: Some(id::MAIN),
        ..question("cannot-locked", 470, Sign::Warning, w.titled(FILE))
    }
}

/// `lost` and `check-after`: one way out, and the folder.
fn rescue(w: Words, name: &'static str, key: &str) -> Page {
    let file = isolated(FILE);
    Page {
        headline: w.t(&format!("{key}.head"), &[("file", &file)]),
        lines: vec![w.s(key, &[("file", &file)])],
        buttons: vec![
            Button::new(id::MAIN, w.t(&format!("{key}.do"), &[])),
            Button::new(id::SHOW_IN_FOLDER, w.t("b.show", &[])),
        ],
        main: Some(id::MAIN),
        ..question(name, 500, Sign::Warning, w.titled(FILE))
    }
}

fn lost(w: Words) -> Page {
    rescue(w, "lost", "no.csv-lost")
}

fn check_after(w: Words) -> Page {
    rescue(w, "check-after", "no.check-after")
}

// ---- what Excel alone would do, and our own traces ----

fn damage(w: Words) -> Page {
    let cells = |what: &str, n: usize, old: &str, new: &str| {
        let n = match n {
            0 => Cell::ours(w.t("damage.whole", &[])),
            n => Cell::value(number(n)),
        };
        let what = Cell::value(w.t(&format!("damage.{what}"), &[]));
        Row::new(
            RowKind::Plain,
            vec![what, n, Cell::value(old), Cell::value(new)],
        )
    };
    let heading = |key: &str| Row::new(RowKind::Group, vec![Cell::ours(w.t(key, &[]))]);
    let rows = vec![
        heading("damage.group.values"),
        cells("zeros", 614, "07700900118", "7700900118"),
        cells("trail", 402, "13.50", "13.5"),
        cells("long", 230, "281000004512345678", "2.81E+17"),
        cells("date", 31, "1-2", "2-Jan"),
        cells("power", 7, "1E5", "1.00E+05"),
        heading("damage.group.file"),
        cells(
            "quotes",
            0,
            pick(w, "\"Gift box\"", "\"مبخرة\""),
            pick(w, "Gift box", "مبخرة"),
        ),
        cells("lines", 0, "LF", "CRLF"),
        cells(
            "letters",
            0,
            pick(w, "Café", "قهوة"),
            pick(w, "CafÃ©", "Ù‚Ù‡ÙˆØ©"),
        ),
    ];
    Page {
        name: "damage",
        width: 700,
        title: w.t("damage.title", &[]),
        headline: counted("damage.head", 1284, w.0, &[("file", &isolated(FILE))]),
        lines: vec![w.s("damage.body", &[])],
        list: Some(List {
            columns: vec![
                Column::new(w.t("damage.col.what", &[]), 40, ColumnKind::Plain),
                Column::new(w.t("damage.col.cells", &[]), 13, ColumnKind::Number),
                Column::new(w.t("damage.col.old", &[]), 23, ColumnKind::Plain),
                Column::new(w.t("damage.col.new", &[]), 24, ColumnKind::New),
            ],
            rows,
            ..List::default()
        }),
        small: vec![
            w.s("damage.note", &[]),
            Text::all_link(w.t("b.copy", &[]), id::COPY),
        ],
        buttons: vec![harmless(w, "b.close")],
        main: Some(id::HARMLESS),
        close: id::HARMLESS,
        ..Page::default()
    }
}

fn pc(w: Words) -> Page {
    let path = format!("C:\\Users\\Sara\\{}", w.app());
    let size = w.t("pc.size", &[("size", &isolated(&size(SIZE)))]);
    let folder = w.t("pc.folder", &[("path", &isolated(&path))]);
    let entry = w.t("pc.entry", &[]);
    Page {
        headline: w.t("pc.head", &[]),
        lines: vec![
            Text::plain(format!("1. {folder} {size}")),
            Text::plain(format!("2. {entry}")), // only when the entry is there
            w.s("pc.nothing", &[]),
        ],
        tick: tick(w, id::MENU_ENTRY, "home.entry", true), // as it is now
        foot: vec![
            Button::new(id::REMOVE, w.t("home.remove", &[])),
            Button::new(id::LICENCES, w.t("pc.licences", &[])),
        ],
        buttons: vec![
            Button::new(id::SHOW_IN_FOLDER, w.t("pc.show", &[])),
            harmless(w, "b.close"),
        ],
        main: Some(id::HARMLESS),
        ..question("pc", 470, Sign::Info, w.app())
    }
}

fn remove(w: Words) -> Page {
    let size = isolated(&size(SIZE));
    Page {
        headline: w.t("remove.head", &[]),
        lines: vec![w.s("remove.body", &[])],
        tick: Some(Tick {
            id: id::TICK,
            text: w.t("remove.keep", &[("size", &size)]),
            on: true,
            help: String::new(),
        }),
        buttons: vec![
            Button::new(id::MAIN, w.t("remove.do", &[])),
            harmless(w, "b.cancel"),
        ],
        main: Some(id::MAIN),
        ..question("remove", 470, Sign::Ask, w.app())
    }
}
