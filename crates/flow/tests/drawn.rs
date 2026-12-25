//! The 27 windows of the drawings, made by the whole program from real files: somebody opens a CSV, works in Excel, saves and presses what stands in the window.
//!
//! `samples.rs` was written by hand beside the drawings. Each of its pages comes up here in one of the stories below, in both languages and the same to the
//! last letter.

mod checks;
mod fake;
mod office;
mod real;
mod window;
mod work;

use std::collections::BTreeMap;

use nomangle_core::Alphabet;
use nomangle_flow::page::{NAMES, Page, id};
use nomangle_flow::samples;
use nomangle_flow::world::{Lang, Trouble};
use serde_json::{Value, json};

use fake::{Break, EXCEL, Hold, Pc};
use office::{Office, SHOP, price, typed};
use real::common;
use window::Window;
use work::{CSV, FOREIGN, folder_of};

// The columns of the shop, as Excel counts them.
const NAME: usize = 3;
const PRICE: usize = 5;
const STOCK: usize = 6;
const PHONE: usize = 7;

type Seen = BTreeMap<&'static str, Page>;

fn pick(lang: Lang, english: &'static str, arabic: &'static str) -> &'static str {
    match lang {
        Lang::En => english,
        Lang::Ar => arabic,
    }
}

// ---- the files

/// A shop with so many rows, the titles among them. What no drawing shows is plain, and no two rows are alike.
struct Shop {
    lang: Lang,
    rows: Vec<[String; 7]>,
}

impl Shop {
    fn new(lang: Lang, rows: usize) -> Shop {
        let titles = [
            "No.",
            "Code",
            pick(lang, "Name", "الاسم"),
            "Size",
            pick(lang, "Price", "السعر"),
            pick(lang, "Stock", "الكمية"),
            pick(lang, "Supplier phone", "جوال المورّد"),
        ];
        let plain = |row: usize| {
            [
                (1000 + row).to_string(),
                format!("A-{row:03}"),
                format!("{} {row}", pick(lang, "Notebook, ruled", "دفتر ملاحظات")),
                ["S", "M", "L"][row % 3].to_owned(),
                format!("{}.00", 10 + row % 7),
                (12 + row % 30).to_string(),
                format!("0770090{row:04}"),
            ]
        };
        let rows = (2..=rows).map(plain);
        Shop {
            lang,
            rows: [titles.map(str::to_owned)]
                .into_iter()
                .chain(rows)
                .collect(),
        }
    }

    /// `row`: as Excel counts them.
    fn with(mut self, row: usize, name: [&'static str; 2], column: usize, text: &str) -> Shop {
        let row = &mut self.rows[row - 1];
        row[NAME - 1] = pick(self.lang, name[0], name[1]).to_owned();
        row[column - 1] = text.to_owned();
        self
    }

    fn csv(&self) -> String {
        let rows = self.rows.iter();
        rows.map(|cells| format!("\"{}\"\n", cells.join("\",\"")))
            .collect()
    }
}

const COFFEE: [&str; 2] = ["Cardamom coffee 250 g", "قهوة بالهيل 250 جم"];
const CUP: [&str; 2] = ["Clay cup, small", "كوب فخار، صغير"];
const TEA: [&str; 2] = ["Saffron tea 50 g", "شاي بالزعفران 50 جم"];
const MINT: [&str; 2] = ["Dried mint 50 g", "نعناع مجفف 50 جم"];
const ARABIC_COFFEE: [&str; 2] = ["Arabic coffee 500 g", "قهوة عربية 500 جم"];
const DATES: [&str; 2] = ["Dates, box 1 kg", "تمر، علبة 1 كجم"];
const HONEY: [&str; 2] = ["Sidr honey 250 g", "عسل سدر 250 جم"];

/// A PC on which nobody has worked with the program yet.
fn new_pc(lang: Lang) -> Pc {
    let pc = Pc::new();
    pc.set(|settings| {
        settings.language = lang;
        settings.knows_who_holds = true;
        settings.program = Some(EXCEL.to_owned());
    });
    pc
}

/// Here somebody has seen a list of changes before. The first one explains itself in one sentence more.
fn pc(lang: Lang) -> Pc {
    let pc = new_pc(lang);
    let csv = "C:/Users/Sara/Documents/an-earlier-one.csv";
    pc.write(csv, SHOP);
    let mut office = Office::open(&pc, csv);
    office.types(&[(2, 3, price("3.5"))]);
    office.writes();
    office.closes_excel();
    pc
}

fn open(shop: &Shop) -> Office {
    let pc = pc(shop.lang);
    pc.write(CSV, shop.csv());
    Office::open(&pc, CSV)
}

fn text(text: &str) -> Value {
    json!(["s", text])
}

/// What Excel makes of an entry like 14-5: so many days after the end of 1899.
fn date(days: u32) -> Value {
    json!(["n", days.to_string(), "date"])
}

// ---- the stories

/// A double click on the program, for the first time on this PC.
fn first_day(lang: Lang, seen: &mut Seen) {
    seen.insert("first", Window::start(&new_pc(lang)).page);
}

/// Four files, and each one has another past. Then she looks at what the program has left on her PC.
fn some_days_later(lang: Lang, seen: &mut Seen) {
    let pc = new_pc(lang);
    pc.set(|settings| settings.open_with = true);
    let documents = |name: &str| format!("C:/Users/Sara/Documents/{name}");
    let shop = Shop::new(lang, 130);
    let dearer = |rows: std::ops::Range<usize>| -> Vec<_> {
        rows.map(|row| (row, PRICE, price("8.5"))).collect()
    };

    // opened, and never written
    pc.clock("2026-12-23T08:00:00");
    pc.write(documents("countries.csv"), shop.csv());
    let mut office = Office::open(&pc, &documents("countries.csv"));
    office.closes_excel();

    // this one is written without a question from now on
    pc.clock("2026-12-24T09:10:00");
    let stock = documents("stock-week-51.csv");
    pc.write(&stock, shop.csv());
    let mut office = Office::open(&pc, &stock);
    office.types(&dearer(2..114));
    office.window.tick();
    pc.clock("2026-12-24T09:15:00");
    office.writes();
    office.closes_excel();

    let staff = documents(pick(lang, "staff.csv", "الموظفون.csv"));
    pc.write(&staff, shop.csv());
    let mut office = Office::open(&pc, &staff);
    let mut sheet: Vec<Value> = (1..=130).map(|row| json!(row)).collect();
    sheet[1] = json!([2, {"5": price("8.5")}]);
    for (number, name) in [("1131", "Fern"), ("1132", "Cactus")] {
        let code = format!("A-{}", &number[1..]);
        let phone = format!("0770090{number}");
        sheet.push(json!([null, {
            "1": ["n", number], "2": text(&code), "3": text(name), "4": text("M"),
            "5": price("8"), "6": ["n", "20"], "7": text(&phone),
        }]));
    }
    office.makes(&sheet);
    pc.clock("2026-12-24T16:48:00");
    office.writes();
    office.closes_excel();

    pc.write(CSV, shop.csv());
    let mut office = Office::open(&pc, CSV);
    office.types(&dearer(2..5));
    pc.clock("2026-12-25T14:32:00");
    office.writes();
    office.closes_excel();

    pc.clock("2026-12-25T14:40:00");
    let old = folder_of(CSV).join("workbooks/2026-12-23 07.14.xlsx");
    pc.write(old, vec![0; 38 << 20]);
    let mut window = Window::start(&pc);
    seen.insert("home", window.page.clone());
    window.press(id::WHAT_CHANGES);
    seen.insert("pc", window.page.clone());
    window.press(id::REMOVE);
    seen.insert("remove", window.page.clone());
}

/// 1,284 cells of this file would be other ones after Excel alone had saved it.
fn a_file_that_excel_would_change(lang: Lang) -> String {
    let titles = Shop::new(lang, 1).rows[0].join(",");
    let gift = pick(lang, "\"Gift box\"", "\"مبخرة\"");
    let cafe = pick(lang, "Café", "قهوة");
    let mut csv = titles + "\n";
    for row in 0..614 {
        let or = |last: usize, harmed: &'static str, plain: &'static str| match row < last {
            true => harmed,
            false => plain,
        };
        let number = or(230, "281000004512345678", "4512");
        let code = or(7, "1E5", "A7");
        let name = match row {
            0 => cafe.to_owned(),
            1 => gift.to_owned(),
            row => format!("{} {row}", pick(lang, "Item", "صنف")),
        };
        let size = or(31, "1-2", "M");
        let price = or(402, "13.50", "13.75");
        let phone = "07700900118";
        csv += &format!("{number},{code},{name},{size},{price},{row},{phone}\n");
    }
    csv
}

/// She has hidden three columns the last time. Now she opens the file again, and later she wants to close our window too early.
fn while_excel_has_the_file(lang: Lang, seen: &mut Seen) {
    let pc = pc(lang);
    pc.write(CSV, a_file_that_excel_would_change(lang));
    let mut office = Office::open(&pc, CSV);
    let workbook = typed(&office.table(), &[]);
    let mut parts: Value = common::parts_of(&workbook).into_iter().collect();
    let sheet = parts["xl/worksheets/sheet1.xml"].as_str().unwrap();
    let hidden = "<cols><col min=\"1\" max=\"3\" width=\"9\" hidden=\"1\" customWidth=\"1\"/></cols><sheetData>";
    parts["xl/worksheets/sheet1.xml"] = json!(sheet.replacen("<sheetData>", hidden, 1));
    office.saves(common::workbook(&parts));
    seen.insert("same", office.window.page.clone());
    office.closes_excel();

    let mut office = Office::open(&pc, CSV);
    seen.insert("waiting", office.window.page.clone());
    office.window.press(id::DAMAGE);
    seen.insert("damage", office.window.page.clone());
    office.window.press(id::HARMLESS);
    office.window.close();
    seen.insert("close-early", office.window.page.clone());
}

/// Three changes, and everything that can happen to them on the way into the CSV.
fn three_changes(lang: Lang, seen: &mut Seen) {
    let syrup = ["Date syrup 500 ml", "دبس تمر 500 مل"];
    let shop = Shop::new(lang, 20)
        .with(5, COFFEE, PRICE, "13.50")
        .with(9, CUP, STOCK, "0")
        .with(14, syrup, PHONE, "07700900118");
    let changed = || {
        let mut office = open(&shop);
        office.types(&[
            (5, PRICE, price("14")),
            (9, STOCK, json!(["n", "24"])),
            (14, PHONE, text("07700900161")),
        ]);
        office
    };
    let mut office = changed();
    seen.insert("changed-3", office.window.page.clone());
    office.writes();
    seen.insert("written", office.window.page.clone());

    let mut office = changed();
    office.window.press(id::HARMLESS);
    office.closes_excel();
    seen.insert("close-unwritten", office.window.page.clone());

    let mut office = changed();
    office.pc.open(CSV, EXCEL, Hold::Firm);
    office.writes();
    seen.insert("cannot-locked", office.window.page.clone());

    let mut office = changed();
    office.pc.at("swap products.csv", Break::Lost);
    let gone = Break::Error(Trouble::Network);
    office.pc.at("place products.csv", gone);
    office.writes();
    seen.insert("lost", office.window.page.clone());

    let mut office = changed();
    office
        .pc
        .after("swap products.csv", |pc| pc.write(CSV, FOREIGN));
    office.writes();
    seen.insert("check-after", office.window.page.clone());

    // yesterday she has saved in Excel and has not written it
    let pc = pc(lang);
    pc.clock("2026-12-24T16:40:00");
    pc.write(CSV, shop.csv());
    let mut office = Office::open(&pc, CSV);
    let workbook = typed(&office.table(), &[(5, PRICE, price("14"))]);
    pc.clock("2026-12-24T16:48:10");
    office.saves(workbook);
    office.window.press(id::HARMLESS);
    office.closes_excel();
    office.window.press(id::HARMLESS);
    pc.clock("2026-12-25T08:00:00");
    seen.insert("again", Window::open(pc.start(), CSV, None).page);
}

/// All prices went up by five percent, and three of them are typed wrong.
fn three_hundred_changes(lang: Lang, seen: &mut Seen) {
    let soap = ["Olive soap 100 g", "صابون زيت الزيتون 100 جم"];
    let rose = ["Rose water 250 ml", "ماء ورد 250 مل"];
    let bag = ["Linen bag, blue", "حقيبة كتان، زرقاء"];
    let tray = ["Copper tray 30 cm", "صينية نحاس 30 سم"];
    let burner = ["Incense burner", "مبخرة"];
    let shop = Shop::new(lang, 420)
        .with(2, ARABIC_COFFEE, PRICE, "32.00")
        .with(3, DATES, PRICE, "18.00")
        .with(5, COFFEE, PRICE, "13.50")
        .with(6, HONEY, PRICE, "45.00")
        .with(7, tray, PRICE, "22.00")
        .with(8, burner, PRICE, "9.50")
        .with(118, soap, PRICE, "4.50")
        .with(203, rose, PRICE, "9.95")
        .with(251, bag, PRICE, "12.00");
    let mut cells = vec![];
    for row in [2, 3].into_iter().chain(5..=302) {
        let old = shop.rows[row - 1][PRICE - 1].replace('.', "");
        let cents: u32 = old.parse().unwrap();
        let cents = (cents * 105 + 50) / 100;
        let new = match row {
            118 => price("450"),
            203 => Value::Null,
            251 => price("0"),
            _ => price(&format!("{}.{:02}", cents / 100, cents % 100)),
        };
        cells.push((row, PRICE, new));
    }
    assert_eq!(cells.len(), 300);
    let mut office = open(&shop);
    office.types(&cells);
    seen.insert("changed-300", office.window.page.clone());
}

/// Excel has made something else of three prices.
fn three_questions(lang: Lang, seen: &mut Seen) {
    let sesame = ["Sesame bars, 12 pieces", "سمسمية، 12 قطعة"];
    let gift = ["Gift box, large", "علبة هدايا، كبيرة"];
    let shop = Shop::new(lang, 60)
        .with(2, ARABIC_COFFEE, PRICE, "32.00")
        .with(3, DATES, PRICE, "18.00")
        .with(5, COFFEE, PRICE, "13.50")
        .with(6, HONEY, PRICE, "45.00")
        .with(9, CUP, STOCK, "0")
        .with(12, TEA, PRICE, "14.00")
        .with(12, TEA, STOCK, "18")
        .with(17, MINT, PRICE, "3.25")
        .with(19, sesame, PRICE, "16.00")
        .with(31, gift, PRICE, "60.00");
    let mut office = open(&shop);
    office.types(&[
        (2, PRICE, price("33")),
        (3, PRICE, price("18.5")),
        (5, PRICE, price("14")),
        (6, PRICE, price("47")),
        (9, STOCK, json!(["n", "24"])),
        (12, PRICE, date(46156)),
        (12, STOCK, json!(["n", "30"])),
        (17, PRICE, price("3.5")),
        (19, PRICE, date(46158)),
        (21, PRICE, price("11.5")),
        (24, PRICE, price("11.5")),
        (28, PRICE, price("11.5")),
        (31, PRICE, json!(["n", "0.1", "percent"])),
        (40, PRICE, price("11.5")),
    ]);
    seen.insert("unclear", office.window.page.clone());
    office.window.press(id::DECIDE);
    seen.insert("ask", office.window.page.clone());
}

/// She has sorted the list by price, highest first, changed two prices, and typed a new product below it.
fn a_sorted_list(lang: Lang, seen: &mut Seen) {
    let mut shop = Shop::new(lang, 31)
        .with(20, COFFEE, PRICE, "13.50")
        .with(4, MINT, PRICE, "3.25");
    // three are dearer than the coffee, and eleven stand between the two
    let others = (2..=31).filter(|row| ![20, 4].contains(row));
    for (at, row) in others.enumerate() {
        let cents = match at {
            0..3 => 4100 - at * 700,
            3..14 => 1290 - at * 40,
            _ => 310 - at * 7,
        };
        shop.rows[row - 1][PRICE - 1] = format!("{}.{:02}", cents / 100, cents % 100);
    }
    let cents = |row: usize| -> u32 {
        shop.rows[row - 1][PRICE - 1]
            .replace('.', "")
            .parse()
            .unwrap()
    };
    let mut order: Vec<usize> = (2..=31).collect();
    order.sort_by_key(|row| std::cmp::Reverse(cents(*row)));
    let mut sheet = vec![json!(1)];
    sheet.extend(order.iter().map(|row| match row {
        20 => json!([20, {"5": price("14")}]),
        4 => json!([4, {"5": price("3.5")}]),
        row => json!(row),
    }));
    let candle = pick(lang, "Beeswax candle", "شمعة من شمع العسل");
    sheet.push(json!([null, {"3": text(candle), "5": price("6.75"), "6": ["n", "40"]}]));
    let mut office = open(&shop);
    office.makes(&sheet);
    seen.insert("sorted", office.window.page.clone());
}

/// A new column. And a stock that was changed and written this morning is back to its first value.
fn a_new_column(lang: Lang, seen: &mut Seen) {
    let shop = Shop::new(lang, 20)
        .with(5, COFFEE, PRICE, "13.50")
        .with(9, CUP, STOCK, "0");
    let mut office = open(&shop);
    office.types(&[(9, STOCK, json!(["n", "24"]))]);
    office.writes();
    let colour = pick(lang, "Colour", "اللون");
    let (brown, white) = (pick(lang, "brown", "بني"), pick(lang, "white", "أبيض"));
    office.types(&[
        (1, 8, text(colour)),
        (5, PRICE, price("14")),
        (5, 8, text(brown)),
        (7, 8, text(white)),
        (9, 8, text(brown)),
    ]);
    office.window.press(id::DECIDE);
    office.window.press(id::ANSWER + 1);
    seen.insert("columns", office.window.page.clone());
}

/// 18 stands in the file since this morning, and it was 12 when the file was opened. Now Excel has made a date of it: without an answer, 12 would go back in.
fn a_step_back(lang: Lang, seen: &mut Seen) {
    let shop = Shop::new(lang, 20)
        .with(5, COFFEE, PRICE, "13.50")
        .with(12, TEA, STOCK, "12");
    let mut office = open(&shop);
    office.types(&[(12, STOCK, json!(["n", "18"]))]);
    office.writes();
    office.types(&[(5, PRICE, price("14")), (12, STOCK, date(46147))]);
    seen.insert("back", office.window.page.clone());
}

/// Somebody has sorted one column without the others.
fn one_column_alone(lang: Lang, seen: &mut Seen) {
    let mut shop = Shop::new(lang, 31);
    // the first two stand in their place, and the last one belongs before the others
    let cents = |row: usize| match row {
        2 | 3 => 1000 + row * 25,
        31 => 1100,
        row => 1100 + row * 25,
    };
    for row in 2..=31 {
        shop.rows[row - 1][PRICE - 1] = format!("{}.{:02}", cents(row) / 100, cents(row) % 100);
    }
    let mut sorted: Vec<usize> = (2..=31).map(cents).collect();
    sorted.sort_unstable();
    let cells: Vec<_> = (2..=31)
        .zip(sorted)
        .filter(|(row, new)| cents(*row) != *new)
        .map(|(row, new)| {
            (
                row,
                PRICE,
                price(&format!("{}.{:02}", new / 100, new % 100)),
            )
        })
        .collect();
    assert_eq!(cells.len(), 28);
    let mut office = open(&shop);
    office.types(&cells);
    office.window.press(id::DECIDE);
    seen.insert("ask-alone", office.window.page.clone());
}

/// The list of the staff: it does not say its alphabet, and somebody else works with it too.
fn the_staff(lang: Lang, seen: &mut Seen) {
    let staff = pick(
        lang,
        "C:/Users/Sara/Documents/staff.csv",
        "C:/Users/Sara/Documents/الموظفون.csv",
    );
    let pc = pc(lang);
    pc.set(|settings| settings.system_alphabet = Some(Alphabet::Windows(1256)));
    // the Arabic line as somebody reads it who takes it for a Western one: so each letter is one byte
    let line = "ÓãíÑ ÇáäãæÐÌí;ÇáãÍÇÓÈÉ;007\r\n";
    let line = line.chars().map(|letter| u8::try_from(letter).unwrap());
    let titles = b"name;team;no\r\n".iter().copied();
    pc.write(staff, titles.chain(line).collect::<Vec<u8>>());
    let window = Window::open(pc.start(), staff, None);
    seen.insert("alphabet", window.page);

    let pc = self::pc(lang);
    pc.write(staff, SHOP);
    let mut office = Office::open(&pc, staff);
    office.types(&[(2, 3, price("3.5"))]);
    pc.clock("2026-12-25T14:36:59");
    pc.write(staff, FOREIGN);
    pc.clock("2026-12-25T14:40:00");
    office.writes();
    seen.insert("conflict", office.window.page.clone());
}

/// Written four times, and one of these versions shall come back.
fn four_versions(lang: Lang, seen: &mut Seen) {
    let shop = Shop::new(lang, 60);
    let pc = pc(lang);
    pc.clock("2026-12-21T09:10:00");
    pc.write(CSV, shop.csv());
    let mut office = Office::open(&pc, CSV);
    let mut cells = vec![];
    let writings = [
        ("2026-12-21T09:25:00", 2..4),
        ("2026-12-24T16:48:00", 4..5),
        ("2026-12-25T11:05:00", 5..45),
        ("2026-12-25T14:32:00", 45..48),
    ];
    for (time, rows) in writings {
        cells.extend(rows.map(|row| (row, PRICE, price("8.5"))));
        office.types(&cells);
        pc.clock(time);
        office.writes();
    }
    pc.clock("2026-12-25T14:40:00");
    office.window.press(id::UNDO);
    seen.insert("undo", office.window.page.clone());
}

/// Two files that cannot be opened.
fn refused(lang: Lang, seen: &mut Seen) {
    let pc = pc(lang);
    let mut orders = "1,\"x\",1.00,1\n".repeat(1040);
    orders += "1041,\"Olive soap 100 g\",4.50,2\n1042,\"Clay cup, small,12.00,3\n";
    orders += "1043,Copper tray 30 cm,22.00,1\n1044,x,1.00,1\n";
    pc.write("C:/Users/Sara/Documents/orders.csv", orders);
    let window = Window::open(pc.start(), "C:/Users/Sara/Documents/orders.csv", None);
    seen.insert("cannot-quote", window.page);
    let sensors = "C:/Users/Sara/Documents/sensors-2026.csv";
    pc.write(sensors, "1\n".repeat(1_312_540));
    seen.insert("cannot-rows", Window::open(pc.start(), sensors, None).page);
}

// ---- the proof

fn all_windows(lang: Lang) -> Seen {
    let stories = [
        first_day,
        some_days_later,
        while_excel_has_the_file,
        three_changes,
        three_hundred_changes,
        three_questions,
        a_sorted_list,
        a_new_column,
        a_step_back,
        one_column_alone,
        the_staff,
        four_versions,
        refused,
    ];
    let mut seen = Seen::new();
    stories.iter().for_each(|story| story(lang, &mut seen));
    seen
}

/// The page without what is different on every PC and in every run: its number, and the sign between two folders.
fn as_drawn(mut page: Page) -> Page {
    let slashes = |text: &mut String| *text = text.replace('\\', "/");
    page.turn = 0;
    page.lines
        .iter_mut()
        .for_each(|line| slashes(&mut line.text));
    let rows = page.list.iter_mut().flat_map(|list| &mut list.rows);
    let cells = rows.flat_map(|row| &mut row.cells);
    cells
        .filter_map(|cell| cell.whole.as_mut())
        .for_each(slashes);
    page
}

#[test]
fn the_program_makes_every_window_that_was_drawn() {
    let mut wrong = vec![];
    for lang in Lang::ALL {
        let mut seen = all_windows(lang);
        for name in NAMES {
            let page = seen.remove(name);
            let mut page = as_drawn(page.unwrap_or_else(|| panic!("no story shows {name}")));
            let drawn = as_drawn(samples::page(name, lang).unwrap());
            // a drawing shows the first lines of a long list
            if let (Some(list), Some(drawn)) = (&mut page.list, &drawn.list) {
                let is_long = ["changed-300", "unclear"].contains(&name);
                assert!(
                    list.rows.len() == drawn.rows.len() || is_long,
                    "{name}: {:#?}",
                    list.rows
                );
                list.rows.truncate(drawn.rows.len());
            }
            if page != drawn {
                wrong.push(format!(
                    "{name}, {}\n{}",
                    lang.name(),
                    difference(&page, &drawn)
                ));
            }
        }
        assert!(seen.is_empty(), "nobody has drawn {:?}", seen.keys());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

fn difference(page: &Page, drawn: &Page) -> String {
    let [page, drawn] = [page, drawn].map(|page| format!("{page:#?}"));
    let lines = page.lines().zip(drawn.lines());
    let lines = lines.filter(|(is, must)| is != must).take(6);
    lines
        .map(|(is, must)| format!("  is   {is}\n  must {must}\n"))
        .collect()
}
