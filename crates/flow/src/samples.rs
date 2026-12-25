//! The 27 windows and states of the drawings, as pages, with invented people, shops and numbers.
//!
//! They were written by hand beside the drawings, before the flow existed: so the windows can be built from the first day. **They are the goal and not the
//! proof:** `tests/drawn.rs` lets the real flow make each of them from real data, and the two must be the same.

use std::ops::Range;

use crate::page::{
    Answer, Button, Cell, Choice, Column, ColumnKind, Excerpt, Form, List, Page, Row, RowKind,
    Sign, Text, Tick, Tone, id,
};
use crate::texts::{counted, counted_key, isolated, line, number, text};
use crate::world::Lang;

/// One of `page::NAMES`. `None`: there is no drawing with this name.
pub fn page(name: &str, lang: Lang) -> Option<Page> {
    let w = Words(lang);
    Some(match name {
        "first" => w.first(),
        "home" => w.home(),
        "waiting" => w.waiting(),
        "changed-3" => w.changed_3(),
        "changed-300" => w.changed_300(),
        "unclear" => w.unclear(),
        "sorted" => w.sorted(),
        "columns" => w.columns(),
        "back" => w.back(),
        "same" => w.same(),
        "written" => w.written(),
        "ask" => w.ask("14.00", "2026-05-14"),
        "ask-alone" => w.ask_alone(),
        "alphabet" => w.alphabet(),
        "again" => w.again(),
        "conflict" => w.conflict(),
        "undo" => w.undo(),
        "close-early" => w.close_early(),
        "close-unwritten" => w.close_unwritten(),
        "cannot-quote" => w.cannot_quote(),
        "cannot-rows" => w.cannot_rows(),
        "cannot-locked" => w.cannot_locked(),
        "lost" => w.lost(),
        "check-after" => w.check_after(),
        "damage" => w.damage(),
        "pc" => w.pc(),
        "remove" => w.remove(),
        _ => return None,
    })
}

/// The question again, with values that Windows would like to understand: they must be seen exactly like this. For `nomangle-pictures --check`.
pub fn hard(lang: Lang) -> Page {
    Words(lang).ask("R&D <a>x</a> {n}", "&&5% \"a\\nb\"")
}

struct Words(Lang);

const FILE: &str = "products.csv";

fn button(id: u16, text: String) -> Button {
    Button {
        id,
        text,
        enabled: true,
    }
}

fn value(text: impl Into<String>) -> Cell {
    Cell {
        text: text.into(),
        ours: false,
        whole: None,
    }
}

fn ours(text: impl Into<String>) -> Cell {
    Cell {
        text: text.into(),
        ours: true,
        whole: None,
    }
}

fn row(kind: RowKind, cells: Vec<Cell>) -> Row {
    Row { kind, cells }
}

fn toned(tone: Tone, line: Text) -> Text {
    Text { tone, ..line }
}

fn plain(text: String) -> Text {
    Text {
        text,
        ..Text::default()
    }
}

fn columns(all: &[(String, u16, ColumnKind)]) -> Vec<Column> {
    let column = |(title, share, kind): &(String, u16, ColumnKind)| Column {
        title: title.clone(),
        share: *share,
        kind: *kind,
    };
    all.iter().map(column).collect()
}

impl Words {
    fn pick(&self, english: &'static str, arabic: &'static str) -> &'static str {
        match self.0 {
            Lang::En => english,
            Lang::Ar => arabic,
        }
    }
    fn t(&self, key: &str, values: &[(&str, &str)]) -> String {
        text(key, self.0, values)
    }
    fn n(&self, key: &str, n: usize) -> String {
        counted(key, n, self.0, &[])
    }
    /// The first sentence with a link of a page has the number `LINK`, the next one `LINK + 1`.
    fn s(&self, key: &str, values: &[(&str, &str)]) -> Text {
        line(key, self.0, values, id::LINK)
    }
    fn app(&self) -> String {
        self.t("app.name", &[])
    }
    fn titled(&self, file: &str) -> String {
        format!("{} - {}", isolated(file), self.app())
    }
    fn head(&self, file: &str, parts: &[String]) -> String {
        let parts = parts.join(&self.t("part.join", &[]));
        self.t("part.head", &[("file", &isolated(file)), ("parts", &parts)])
    }
    fn write(&self, n: usize) -> Button {
        button(id::MAIN, self.n("changed.write", n))
    }
    fn harmless(&self, key: &str) -> Button {
        button(id::HARMLESS, self.t(key, &[]))
    }
    fn tick(&self, id: u16, key: &str, on: bool) -> Option<Tick> {
        Some(Tick {
            id,
            text: self.t(key, &[]),
            on,
            help: String::new(),
        })
    }
    fn always(&self, on: bool) -> Option<Tick> {
        let help = self.t("changed.always.tip", &[]);
        self.tick(id::TICK, "changed.always", on)
            .map(|tick| Tick { help, ..tick })
    }
    fn answer(&self, id: u16, key: &str, note: Option<&str>) -> Answer {
        Answer {
            id,
            text: self.t(key, &[]),
            note: note.map_or(String::new(), |note| self.t(note, &[])),
        }
    }

    // ---- the start ----

    fn first(&self) -> Page {
        Page {
            name: "first",
            width: 560,
            title: self.app(),
            sign: Sign::Ours,
            headline: self.t("home.head", &[]),
            lines: vec![self.s("home.body", &[])],
            answers: vec![
                self.answer(id::OPEN, "home.open", Some("home.open.note")),
                self.answer(id::SAMPLE, "home.sample", Some("home.sample.note")),
            ],
            tick: self.tick(id::OPEN_WITH, "home.openwith", true),
            foot: vec![button(id::WHAT_CHANGES, self.t("home.pc", &[]))],
            language: Some((self.t("home.language", &[]), self.0)),
            main: Some(id::OPEN),
            close: id::HARMLESS,
            ..Page::default()
        }
    }

    fn home(&self) -> Page {
        let day = |key: &str, clock: &str| value(self.t(key, &[("clock", &isolated(clock))]));
        let asks = |yes: bool| {
            value(self.t(
                ["home.recent.asks.no", "home.recent.asks.yes"][usize::from(yes)],
                &[],
            ))
        };
        let both = [self.n("part.cells", 1), self.n("part.added", 2)];
        let both = both.join(&self.t("part.join", &[]));
        let rows = vec![
            vec![
                value(FILE),
                day("time.today.start", "14:32"),
                value(self.n("part.cells", 3)),
                asks(true),
            ],
            vec![
                value(self.pick("staff.csv", "الموظفون.csv")),
                day("time.yesterday.start", "16:48"),
                value(both),
                asks(true),
            ],
            vec![
                value("stock-week-51.csv"),
                day("time.yesterday.start", "09:15"),
                value(self.n("part.cells", 112)),
                asks(false),
            ],
            vec![
                value("countries.csv"),
                ours(self.t("home.recent.never", &[])),
                value(""),
                asks(true),
            ],
        ];
        Page {
            name: "home",
            width: 620,
            title: self.app(),
            headline: self.t("home.recent.head", &[]),
            lines: vec![self.s("home.recent.body", &[])],
            list: Some(List {
                columns: columns(&[
                    (self.t("home.recent.file", &[]), 32, ColumnKind::Plain),
                    (self.t("home.recent.last", &[]), 23, ColumnKind::Plain),
                    (self.t("home.recent.what", &[]), 28, ColumnKind::Plain),
                    (self.t("home.recent.asks", &[]), 17, ColumnKind::Plain),
                ]),
                rows: rows
                    .into_iter()
                    .map(|cells| row(RowKind::Plain, cells))
                    .collect(),
                selected: Some(0),
                search: None,
            }),
            small: vec![line("home.forget", self.0, &[], id::FORGET)],
            tick: self.always(false), // of the selected file
            foot: vec![button(id::WHAT_CHANGES, self.t("home.pc", &[]))],
            language: Some((self.t("home.language", &[]), self.0)),
            buttons: vec![
                button(id::OPEN, self.t("b.open.file", &[])),
                button(id::UNDO, self.t("b.undo.more", &[])),
            ],
            main: Some(id::OPEN),
            close: id::HARMLESS,
            ..Page::default()
        }
    }

    // ---- while Excel has the file ----

    fn waiting(&self) -> Page {
        let n = 1284;
        let damage = counted_key("wait.damage", n, self.0);
        let look = line("wait.look.hidden", self.0, &[("n", "3")], id::LINK + 1);
        Page {
            name: "waiting",
            width: 560,
            title: self.titled(FILE),
            headline: self.t("wait.head", &[("file", &isolated(FILE))]),
            lines: vec![
                self.s("wait.body", &[]),
                self.s(&damage, &[("n", &number(n))]),
                toned(Tone::Quiet, look),
            ],
            close: id::HARMLESS, // the X asks first: `close-early`
            ..Page::default()
        }
    }

    // ---- the list of changes ----

    fn name(&self) -> &'static str {
        self.pick("Name", "الاسم")
    }
    fn price(&self) -> &'static str {
        self.pick("Price", "السعر")
    }
    fn stock(&self) -> &'static str {
        self.pick("Stock", "الكمية")
    }
    fn coffee(&self) -> &'static str {
        self.pick("Cardamom coffee 250 g", "قهوة بالهيل 250 جم")
    }
    fn cup(&self) -> &'static str {
        self.pick("Clay cup, small", "كوب فخار، صغير")
    }
    fn tea(&self) -> &'static str {
        self.pick("Saffron tea 50 g", "شاي بالزعفران 50 جم")
    }
    fn arabic_coffee(&self) -> &'static str {
        self.pick("Arabic coffee 500 g", "قهوة عربية 500 جم")
    }
    fn dates(&self) -> &'static str {
        self.pick("Dates, box 1 kg", "تمر، علبة 1 كجم")
    }
    fn honey(&self) -> &'static str {
        self.pick("Sidr honey 250 g", "عسل سدر 250 جم")
    }
    fn mint(&self) -> &'static str {
        self.pick("Dried mint 50 g", "نعناع مجفف 50 جم")
    }

    fn or_empty(&self, text: &str) -> Cell {
        match text {
            "" => ours(self.t("changed.empty", &[])),
            text => value(text),
        }
    }
    /// `at`: the number of the row that Excel shows. `now`: the old value, the new one.
    fn change(&self, kind: RowKind, at: usize, place: [&str; 2], now: [&str; 2]) -> Row {
        let mut cells = vec![value(number(at)), value(place[0]), value(place[1])];
        cells.extend(now.map(|text| self.or_empty(text)));
        row(kind, cells)
    }
    fn plain(&self, at: usize, place: [&str; 2], now: [&str; 2]) -> Row {
        self.change(RowKind::Plain, at, place, now)
    }
    fn group(&self, key: &str, n: usize) -> Row {
        let heading = self.t(key, &[("n", &number(n))]);
        row(RowKind::Group, vec![ours(heading)])
    }

    /// What the seven lists have in common. With notes the window is wider.
    fn list(&self, name: &'static str, parts: &[String], rows: Vec<Row>, writes: usize) -> Page {
        let lines = rows.iter().filter(|row| row.kind != RowKind::Group);
        let notes = lines.map(|row| row.cells.len()).max() == Some(6);
        let shares: &[u16] = match notes {
            true => &[7, 32, 12, 13, 13, 23],
            false => &[8, 37, 17, 19, 19],
        };
        let titles = [
            (self.t("changed.row", &[]), ColumnKind::Number),
            (self.name().to_owned(), ColumnKind::Plain),
            (self.t("changed.col", &[]), ColumnKind::Plain),
            (self.t("changed.old", &[]), ColumnKind::Plain),
            (self.t("changed.new", &[]), ColumnKind::New),
            (self.t("changed.note", &[]), ColumnKind::Plain),
        ];
        let form = [
            isolated("UTF-8"),
            self.t("form.sep.comma", &[]),
            self.t("form.quotes.all", &[]),
            self.t("form.lines", &[("kind", &isolated("LF"))]),
        ];
        let form = form.join(&self.t("form.join", &[]));
        Page {
            name,
            width: if notes || name == "changed-300" {
                760
            } else {
                660
            },
            title: self.titled(FILE),
            headline: self.head(FILE, parts),
            lines: vec![self.s("changed.body", &[])],
            list: Some(List {
                columns: titles
                    .into_iter()
                    .zip(shares)
                    .map(|((title, kind), share)| Column {
                        title,
                        share: *share,
                        kind,
                    })
                    .collect(),
                rows,
                selected: None,
                search: None,
            }),
            small: vec![
                self.s("changed.form", &[("form", &form)]),
                Text {
                    link: Some((id::COPY, 0..self.t("b.copy", &[]).len())),
                    ..plain(self.t("b.copy", &[]))
                },
            ],
            tick: self.always(false),
            buttons: vec![self.write(writes), self.harmless("b.later")],
            main: Some(id::MAIN),
            close: id::HARMLESS,
            ..Page::default()
        }
    }

    fn changed_3(&self) -> Page {
        let phone = self.pick("Supplier phone", "جوال المورّد");
        let syrup = self.pick("Date syrup 500 ml", "دبس تمر 500 مل");
        let rows = vec![
            self.plain(5, [self.coffee(), self.price()], ["13.50", "14.00"]),
            self.plain(9, [self.cup(), self.stock()], ["0", "24"]),
            self.plain(14, [syrup, phone], ["07700900118", "07700900161"]),
        ];
        self.list("changed-3", &[self.n("part.cells", 3)], rows, 3)
    }

    fn changed_300(&self) -> Page {
        let look = |at, name, old, new, note: String| {
            let mut row = self.change(RowKind::Look, at, [name, self.price()], [old, new]);
            row.cells.push(ours(note));
            row
        };
        let up = |at, name, old, new| {
            let mut row = self.plain(at, [name, self.price()], [old, new]);
            row.cells.push(value(""));
            row
        };
        let soap = self.pick("Olive soap 100 g", "صابون زيت الزيتون 100 جم");
        let rose = self.pick("Rose water 250 ml", "ماء ورد 250 مل");
        let bag = self.pick("Linen bag, blue", "حقيبة كتان، زرقاء");
        let tray = self.pick("Copper tray 30 cm", "صينية نحاس 30 سم");
        let burner = self.pick("Incense burner", "مبخرة");
        let rows = vec![
            self.group("changed.group.first", 3),
            look(118, soap, "4.50", "450.00", self.n("why.high", 100)),
            look(203, rose, "9.95", "", self.t("why.empty", &[])),
            look(251, bag, "12.00", "0.00", self.t("why.zero", &[])),
            self.group("changed.group.rest", 297),
            up(2, self.arabic_coffee(), "32.00", "33.60"),
            up(3, self.dates(), "18.00", "18.90"),
            up(5, self.coffee(), "13.50", "14.18"),
            up(6, self.honey(), "45.00", "47.25"),
            up(7, tray, "22.00", "23.10"),
            up(8, burner, "9.50", "9.98"),
        ];
        let sum = [
            self.t("changed.sum.up", &[("n", "298")]),
            self.t("changed.sum.down", &[("n", "1")]),
            self.t("changed.sum.most", &[("step", &isolated("+5%"))]),
            self.t("changed.sum.emptied", &[("n", "1")]),
        ];
        let sum = sum.join(&self.t("form.join", &[]));
        let sum = self.s(
            "changed.sum",
            &[("col", &isolated(self.price())), ("parts", &sum)],
        );
        let mut page = self.list("changed-300", &[self.n("part.cells", 300)], rows, 300);
        page.lines.push(toned(Tone::Strong, sum));
        if let Some(list) = &mut page.list {
            list.search = Some(self.t("changed.find", &[]));
        }
        page
    }

    fn unclear(&self) -> Page {
        let open = |at, place: [&str; 2], now: [&str; 2], note: &str| {
            let mut row = self.change(RowKind::Unclear, at, place, now);
            row.cells.push(ours(self.t(note, &[])));
            row
        };
        let clear = |at, place: [&str; 2], now: [&str; 2], note: String| {
            let mut row = self.plain(at, place, now);
            row.cells.push(ours(note));
            row
        };
        let price = self.price();
        let sesame = self.pick("Sesame bars, 12 pieces", "سمسمية، 12 قطعة");
        let gift = self.pick("Gift box, large", "علبة هدايا، كبيرة");
        let none = String::new;
        let waits = self.t("changed.waits", &[]);
        let rows = vec![
            self.group("changed.group.asks", 3),
            open(
                12,
                [self.tea(), price],
                ["14.00", "2026-05-14"],
                "q.date.note",
            ),
            clear(12, [self.tea(), self.stock()], ["18", "30"], waits),
            open(19, [sesame, price], ["16.00", "2026-05-16"], "q.date.note"),
            open(31, [gift, self.stock()], ["40", "#VALUE!"], "q.error.note"),
            self.group("changed.group.rest", 10),
            clear(2, [self.arabic_coffee(), price], ["32.00", "33.00"], none()),
            clear(3, [self.dates(), price], ["18.00", "18.50"], none()),
            clear(5, [self.coffee(), price], ["13.50", "14.00"], none()),
            clear(6, [self.honey(), price], ["45.00", "47.00"], none()),
            clear(9, [self.cup(), self.stock()], ["0", "24"], none()),
            clear(17, [self.mint(), price], ["3.25", "3.50"], none()),
        ];
        let parts = [self.n("part.cells", 10), self.n("part.asks", 3)];
        let mut page = self.list("unclear", &parts, rows, 10);
        page.lines = vec![self.s("changed.asks", &[])];
        page.list.as_mut().expect("a list").selected = Some(1);
        page
    }

    fn sorted(&self) -> Page {
        let candle = self.pick("Beeswax candle", "شمعة من شمع العسل");
        let new = vec![
            value("32"),
            value(candle),
            ours(self.t("changed.newrow", &[])),
            ours("–"),
            value("6.75, 40"),
        ];
        let rows = vec![
            self.plain(5, [self.coffee(), self.price()], ["13.50", "14.00"]),
            self.plain(17, [self.mint(), self.price()], ["3.25", "3.50"]),
            row(RowKind::Plain, new),
        ];
        let parts = [self.n("part.cells", 2), self.n("part.added", 1)];
        let mut page = self.list("sorted", &parts, rows, 3);
        let col = isolated(self.price());
        page.lines.push(self.s("changed.sorted", &[("col", &col)]));
        page
    }

    fn columns(&self) -> Page {
        let new = vec![
            value(""),
            value(""),
            value(self.pick("Colour", "اللون")),
            ours("–"),
            value(self.pick("brown, white", "بني، أبيض")),
            ours(self.t("changed.newcol", &[])),
        ];
        let mut price = self.plain(5, [self.coffee(), self.price()], ["13.50", "14.00"]);
        price.cells.push(value(""));
        let mut stock = self.plain(9, [self.cup(), self.stock()], ["24", "0"]);
        stock.cells.push(ours(self.t("changed.restored", &[])));
        let rows = vec![row(RowKind::Summary, new), price, stock];
        let parts = [self.n("part.cells", 2), self.n("part.columns", 1)];
        self.list("columns", &parts, rows, 3)
    }

    fn back(&self) -> Page {
        let mut open = self.change(
            RowKind::Unclear,
            12,
            [self.tea(), self.stock()],
            ["18", "2026-05-05"],
        );
        open.cells.push(ours(self.t("q.date.note", &[])));
        let mut clear = self.plain(5, [self.coffee(), self.price()], ["13.50", "14.00"]);
        clear.cells.push(value(""));
        let rows = vec![
            self.group("changed.group.asks", 1),
            open,
            self.group("changed.group.rest", 1),
            clear,
        ];
        let parts = [self.n("part.cells", 1), self.n("part.asks", 1)];
        let mut page = self.list("back", &parts, rows, 1);
        page.lines = vec![self.s("changed.back", &[])];
        page.list.as_mut().expect("a list").selected = Some(1);
        page.buttons[0].enabled = false; // the one place where the main button is grey
        page
    }

    fn same(&self) -> Page {
        Page {
            name: "same",
            width: 560,
            title: self.titled(FILE),
            headline: self.head(FILE, &[self.t("same.part", &[])]),
            lines: vec![self.s("same.body", &[])],
            buttons: vec![button(id::MINIMISE, self.t("b.hide", &[]))],
            main: Some(id::MINIMISE),
            close: id::HARMLESS,
            ..Page::default()
        }
    }

    fn written(&self) -> Page {
        Page {
            name: "written",
            width: 560,
            title: self.titled(FILE),
            sign: Sign::Done,
            headline: self.head(FILE, &[self.n("written.part", 3)]),
            lines: vec![self.s("written.body", &[]), self.s("written.goon", &[])],
            foot: vec![button(id::SHOW_IN_FOLDER, self.t("b.show", &[]))],
            buttons: vec![
                button(id::UNDO, self.t("b.undo", &[])),
                button(id::MINIMISE, self.t("b.hide", &[])),
            ],
            main: Some(id::MINIMISE),
            close: id::HARMLESS,
            ..Page::default()
        }
    }

    // ---- questions ----

    fn question(&self, name: &'static str, width: u16, sign: Sign, title: String) -> Page {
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

    fn ask(&self, old: &str, new: &str) -> Page {
        let place = [
            ("row", "12"),
            ("name", &isolated(self.tea())),
            ("col", &isolated(self.price())),
        ];
        let (old, new) = (&isolated(old), &isolated(new));
        let title = self.t("ask.count", &[("i", "1"), ("n", "3")]);
        Page {
            headline: self.t("q.date.head", &[]),
            lines: vec![
                self.s("ask.where", &place),
                toned(Tone::Value, self.s("ask.old", &[("old", old)])),
                toned(Tone::Value, self.s("ask.new", &[("new", new)])),
                self.s("q.date.why", &[]),
            ],
            answers: vec![
                Answer {
                    id: id::ANSWER,
                    text: self.t("a.keep", &[("old", old)]),
                    note: self.t("a.keep.note", &[]),
                },
                Answer {
                    id: id::ANSWER + 1,
                    text: self.t("a.new", &[("new", new)]),
                    note: self.t("a.new.note.date", &[]),
                },
                Answer {
                    id: id::ANSWER + 2,
                    text: self.t("a.again", &[]),
                    note: self.t("a.again.note", &[("cell", &isolated("E12"))]),
                },
            ],
            tick: Some(Tick {
                id: id::TICK,
                text: self.t("ask.same", &[("n", "1")]),
                on: false,
                help: String::new(),
            }),
            buttons: vec![self.harmless("b.cancel")],
            main: Some(id::ANSWER),
            ..self.question("ask", 470, Sign::Ask, title)
        }
    }

    fn ask_alone(&self) -> Page {
        let col = isolated(self.price());
        let answers = ["keep", "new", "again"].iter().zip(id::ANSWER..);
        Page {
            headline: self.t("q.alone.head", &[("col", &col)]),
            lines: vec![self.s("q.alone.why", &[("n", "28")])],
            answers: answers
                .map(|(what, id)| {
                    let key = format!("q.alone.{what}");
                    self.answer(id, &key, Some(&format!("{key}.note")))
                })
                .collect(),
            buttons: vec![self.harmless("b.cancel")],
            main: Some(id::ANSWER),
            ..self.question("ask-alone", 470, Sign::Ask, self.titled(FILE))
        }
    }

    fn alphabet(&self) -> Page {
        let file = self.pick("staff.csv", "الموظفون.csv");
        let read = |text: &str, letters: &str| Choice {
            text: text.to_owned(),
            note: letters.to_owned(),
        };
        Page {
            headline: self.t("abc.head", &[]),
            lines: vec![self.s("abc.body", &[("file", &isolated(file))])],
            choices: vec![
                read("سمير النموذجي;المحاسبة;007", "Windows-1256"),
                read("ÓãíÑ ÇáäãæÐÌí;ÇáãÍÇÓÈÉ;007", "Windows-1252"),
                read("ΣγνΡ ΗαδγζΠΜν;ΗαγΝΗΣΘΙ;007", "Windows-1253"),
            ],
            small: vec![
                self.s("abc.more", &[]),
                toned(Tone::Quiet, self.s("abc.keep", &[])),
            ],
            buttons: vec![
                button(id::MAIN, self.t("b.open", &[])),
                self.harmless("b.cancel"),
            ],
            main: Some(id::MAIN),
            ..self.question("alphabet", 470, Sign::Ask, self.app())
        }
    }

    fn again(&self) -> Page {
        let time = self.t("time.yesterday", &[("clock", &isolated("16:48"))]);
        Page {
            headline: self.t("again.head", &[("file", &isolated(FILE))]),
            lines: vec![self.s("again.body", &[("time", &time)])],
            answers: vec![
                self.answer(id::ANSWER, "again.go", None),
                self.answer(id::ANSWER + 1, "again.new", Some("again.new.note")),
            ],
            buttons: vec![self.harmless("b.cancel")],
            main: Some(id::ANSWER),
            ..self.question("again", 470, Sign::Ask, self.titled(FILE))
        }
    }

    fn conflict(&self) -> Page {
        let file = self.pick("staff.csv", "الموظفون.csv");
        let name = self.pick("staff", "الموظفون");
        let second = self.t("conflict.newname", &[("name", name), ("ext", ".csv")]);
        Page {
            headline: self.t("conflict.head", &[("file", &isolated(file))]),
            lines: vec![self.s("conflict.body", &[("clock", &isolated("14:36"))])],
            answers: vec![
                Answer {
                    id: id::ANSWER,
                    text: self.t("conflict.second", &[]),
                    note: self.t("conflict.second.note", &[("newfile", &isolated(&second))]),
                },
                self.answer(id::HARMLESS, "conflict.later", Some("conflict.later.note")),
            ],
            main: Some(id::ANSWER),
            ..self.question("conflict", 470, Sign::Warning, self.titled(file))
        }
    }

    fn undo(&self) -> Page {
        let version = |day: &str, clock: &str, n: usize| {
            let time = self.t(day, &[("clock", &isolated(clock))]);
            Choice {
                text: counted("undo.item", n, self.0, &[("time", &time)]),
                note: String::new(),
            }
        };
        let opened = self.pick("21 Dec 2026, 09:10", "21 ديسمبر 2026، 09:10");
        Page {
            headline: self.t("undo.head", &[("file", &isolated(FILE))]),
            lines: vec![self.s("undo.body", &[])],
            choices: vec![
                version("time.today.start", "14:32", 3),
                version("time.today.start", "11:05", 40),
                version("time.yesterday.start", "16:48", 1),
                Choice {
                    text: self.t("undo.item.first", &[("time", opened)]),
                    note: String::new(),
                },
            ],
            buttons: vec![
                button(id::MAIN, self.t("undo.do", &[])),
                self.harmless("b.cancel"),
            ],
            main: Some(id::MAIN),
            ..self.question("undo", 470, Sign::Back, self.app())
        }
    }

    fn close_early(&self) -> Page {
        Page {
            headline: self.t("wait.close.head", &[("file", &isolated(FILE))]),
            lines: vec![self.s("wait.close.body", &[])],
            buttons: vec![
                self.harmless("wait.close.stay"),
                button(id::ANSWER, self.t("wait.close.go", &[])),
            ],
            main: Some(id::HARMLESS),
            ..self.question("close-early", 470, Sign::Warning, self.titled(FILE))
        }
    }

    fn close_unwritten(&self) -> Page {
        let parts = self.n("part.cells", 3);
        Page {
            headline: self.t("changed.close.head", &[("parts", &parts)]),
            lines: vec![self.s("changed.close.body", &[("file", &isolated(FILE))])],
            buttons: vec![self.write(3), self.harmless("changed.close.go")],
            main: Some(id::MAIN),
            ..self.question("close-unwritten", 470, Sign::Ask, self.titled(FILE))
        }
    }

    // ---- when it is not possible ----

    /// Not opened: only "Close".
    fn refused(&self, name: &'static str, width: u16, file: &str, lines: Vec<Text>) -> Page {
        Page {
            headline: self.t("no.open", &[("file", &isolated(file))]),
            lines,
            buttons: vec![self.harmless("b.close")],
            main: Some(id::HARMLESS),
            ..self.question(name, width, Sign::Warning, self.app())
        }
    }

    fn cannot_quote(&self) -> Page {
        let excerpt = |line: usize, text: &str, mark: Option<Range<usize>>| Excerpt {
            line,
            text: text.to_owned(),
            mark,
        };
        let lines = vec![
            self.s("no.open-quote", &[("line", &isolated("1042"))]),
            self.s("no.open-quote.help", &[]),
            self.s("no.open.safe", &[]),
        ];
        Page {
            excerpt: vec![
                excerpt(1041, "1041,\"Olive soap 100 g\",4.50,2", None),
                excerpt(1042, "1042,\"Clay cup, small,12.00,3", Some(5..6)),
                excerpt(1043, "1043,\"Dates, box 1 kg\",18.00,1", None),
            ],
            ..self.refused("cannot-quote", 500, "orders.csv", lines)
        }
    }

    fn cannot_rows(&self) -> Page {
        let (n, max) = (1_312_540, 1_048_576);
        let numbers = [
            ("n", &*number(n)),
            ("max", &*number(max)),
            ("rest", &*number(n - max)),
        ];
        let lines = vec![
            self.s("no.too-many-rows", &numbers),
            self.s("no.open.safe", &[]),
        ];
        self.refused("cannot-rows", 470, "sensors-2026.csv", lines)
    }

    fn cannot_locked(&self) -> Page {
        let program = isolated("Microsoft Excel");
        Page {
            headline: self.head(FILE, &[self.t("no.write", &[])]),
            lines: vec![
                self.s("no.csv-in-use.by", &[("program", &program)]),
                self.s("no.write.safe", &[]),
            ],
            buttons: vec![
                button(id::MAIN, self.t("b.retry", &[])),
                self.harmless("b.close"),
            ],
            main: Some(id::MAIN),
            ..self.question("cannot-locked", 470, Sign::Warning, self.titled(FILE))
        }
    }

    /// `lost` and `check-after`: one way out, and the folder.
    fn rescue(&self, name: &'static str, key: &str) -> Page {
        let file = isolated(FILE);
        Page {
            headline: self.t(&format!("{key}.head"), &[("file", &file)]),
            lines: vec![self.s(key, &[("file", &file)])],
            buttons: vec![
                button(id::MAIN, self.t(&format!("{key}.do"), &[])),
                button(id::SHOW_IN_FOLDER, self.t("b.show", &[])),
            ],
            main: Some(id::MAIN),
            ..self.question(name, 500, Sign::Warning, self.titled(FILE))
        }
    }

    fn lost(&self) -> Page {
        self.rescue("lost", "no.csv-lost")
    }

    fn check_after(&self) -> Page {
        self.rescue("check-after", "no.check-after")
    }

    // ---- what Excel alone would do, and our own traces ----

    fn damage(&self) -> Page {
        let cells = |what: &str, n: usize, old: &str, new: &str| {
            let n = match n {
                0 => ours(self.t("damage.whole", &[])),
                n => value(number(n)),
            };
            let what = value(self.t(&format!("damage.{what}"), &[]));
            row(RowKind::Plain, vec![what, n, value(old), value(new)])
        };
        let heading = |key: &str| row(RowKind::Group, vec![ours(self.t(key, &[]))]);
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
                self.pick("\"Gift box\"", "\"مبخرة\""),
                self.pick("Gift box", "مبخرة"),
            ),
            cells("lines", 0, "LF", "CRLF"),
            cells(
                "letters",
                0,
                self.pick("Café", "قهوة"),
                self.pick("CafÃ©", "Ù‚Ù‡ÙˆØ©"),
            ),
        ];
        let copy = self.t("b.copy", &[]);
        Page {
            name: "damage",
            width: 700,
            title: self.t("damage.title", &[]),
            headline: counted("damage.head", 1284, self.0, &[("file", &isolated(FILE))]),
            lines: vec![self.s("damage.body", &[])],
            list: Some(List {
                columns: columns(&[
                    (self.t("damage.col.what", &[]), 40, ColumnKind::Plain),
                    (self.t("damage.col.cells", &[]), 13, ColumnKind::Number),
                    (self.t("damage.col.old", &[]), 23, ColumnKind::Plain),
                    (self.t("damage.col.new", &[]), 24, ColumnKind::New),
                ]),
                rows,
                selected: None,
                search: None,
            }),
            small: vec![
                self.s("damage.note", &[]),
                Text {
                    link: Some((id::COPY, 0..copy.len())),
                    ..plain(copy)
                },
            ],
            buttons: vec![self.harmless("b.close")],
            main: Some(id::HARMLESS),
            close: id::HARMLESS,
            ..Page::default()
        }
    }

    fn pc(&self) -> Page {
        let path = format!("C:\\Users\\Sara\\{}", self.app());
        let size = self.t("pc.size", &[("size", &isolated("38 MB"))]);
        let folder = self.t("pc.folder", &[("path", &isolated(&path))]);
        let entry = self.t("pc.openwith", &[]);
        Page {
            headline: self.t("pc.head", &[]),
            lines: vec![
                plain(format!("1. {folder} {size}")),
                plain(format!("2. {entry}")), // only when the entry is there
                self.s("pc.nothing", &[]),
            ],
            tick: self.tick(id::OPEN_WITH, "home.openwith", true), // as it is now
            foot: vec![
                button(id::REMOVE, self.t("home.remove", &[])),
                button(id::LICENCES, self.t("pc.licences", &[])),
            ],
            buttons: vec![
                button(id::SHOW_IN_FOLDER, self.t("pc.show", &[])),
                self.harmless("b.close"),
            ],
            main: Some(id::HARMLESS),
            ..self.question("pc", 470, Sign::Info, self.app())
        }
    }

    fn remove(&self) -> Page {
        let size = isolated("38 MB");
        Page {
            headline: self.t("remove.head", &[]),
            lines: vec![self.s("remove.body", &[])],
            tick: Some(Tick {
                id: id::TICK,
                text: self.t("remove.keep", &[("size", &size)]),
                on: true,
                help: String::new(),
            }),
            buttons: vec![
                button(id::MAIN, self.t("remove.do", &[])),
                self.harmless("b.cancel"),
            ],
            main: Some(id::MAIN),
            ..self.question("remove", 470, Sign::Ask, self.app())
        }
    }
}
