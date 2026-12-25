//! The result is broken on purpose, in one place each time. The last check has to stop every one of these files.

use super::*;

const CSV: &str = "order,day,customer,code,price\r\n\
    100001,2026-01-03,Example One,007,12.50\r\n\
    100002,2026-01-05,\"Example, Two\",1-2,0.99\r\n\
    100003,2026-02-11,Example Three,MARCH1,1250.00\r\n\
    100004,2026-02-16,Example Four,1E5,68.40\r\n\
    100005,2026-03-01,Example Five,00123,7.25\r\n\
    100006,2026-03-09,Example Six,1.10,19.90\r\n";

const DAY: usize = 1;
const CUSTOMER: usize = 2;
const PRICE: usize = 4;
/// Beside the last column.
const NEW: usize = 5;

/// A person has worked in the sheet, and every question about a new column was answered with yes.
struct Case {
    review: Review,
    outcome: Outcome,
    unlike: Unlike,
}

impl Case {
    fn new(csv: &str, work: impl FnOnce(&mut Sheet)) -> Case {
        let first = Open::First {
            system: None,
            letters: None,
            separator: None,
        };
        let limits = Limits::default();
        let table = Table::open(csv.into(), first, &limits).unwrap();
        let mut book = std::io::Cursor::new(vec![]);
        write_workbook(&table, "orders", &Layout::default(), &mut book).unwrap();
        let book = Workbook::open(book.get_ref(), &limits).unwrap();
        let places = find_places(&book, &table, Allowed::default()).unwrap();
        let mut sheet = book.sheet(0).unwrap();
        work(&mut sheet);
        let mut review = Review::beside(table, places, sheet, &book.contents, &limits);
        review.find_rows(&limits).unwrap();
        let goes_in = Answer {
            kind: Kind::Column,
            column: Some(Col::New(NEW)),
            row: None,
            reply: Reply::Choice(Choice::In),
        };
        let answers = Answers::Given(std::slice::from_ref(&goes_in));
        let (outcome, unlike) = review.outcome(answers, Order::Old, Rest::Wait).unwrap();
        Case {
            review,
            outcome,
            unlike,
        }
    }

    fn check(&self) -> Result<(), Refused> {
        check(&self.review, &self.outcome, &self.unlike, Order::Old)
    }

    fn csv(&self) -> &str {
        std::str::from_utf8(self.outcome.csv.as_ref().unwrap()).unwrap()
    }

    /// The same mistake in the lines and in the file, as if a rule were wrong.
    fn write_lines(&mut self) {
        let field = |text: &String| match text.contains([',', '"']) {
            true => format!("\"{}\"", text.replace('"', "\"\"")),
            false => text.clone(),
        };
        let line = |line: &Line| line.texts.iter().map(field).collect::<Vec<_>>().join(",");
        let lines = self.outcome.lines.iter().map(line);
        let csv: String = lines.map(|line| line + "\r\n").collect();
        self.outcome.csv = Some(csv.into());
    }
}

fn put(sheet: &mut Sheet, row: usize, column: usize, cell: Cell) {
    let at = sheet.rows.partition_point(|other| other.row < row);
    if sheet.rows.get(at).is_none_or(|found| found.row != row) {
        let cells = vec![];
        sheet.rows.insert(at, SheetRow { row, cells });
    }
    let cells = &mut sheet.rows[at].cells;
    cells.retain(|(other, _)| *other != column);
    let at = cells.partition_point(|(other, _)| *other < column);
    cells.insert(at, (column, cell));
}

fn text(text: &str) -> Cell {
    Cell::typed(text, Look::Plain)
}

fn number(value: f64, look: Look) -> Cell {
    Cell {
        value: Value::Number(value),
        ..Cell::typed("", look)
    }
}

fn a_price(sheet: &mut Sheet) {
    put(sheet, 3, PRICE, number(1251.5, Look::Plain));
}

fn a_name(sheet: &mut Sheet) {
    put(sheet, 3, CUSTOMER, text("Example, Café"));
}

fn a_new_row(sheet: &mut Sheet) {
    let texts = ["100007", "2026-04-02", "Example Seven", "0008", "3.20"];
    for (column, new) in texts.into_iter().enumerate() {
        let cell = match new.parse() {
            Ok(value) if column == 0 || column == PRICE => number(value, Look::Plain),
            _ => text(new),
        };
        put(sheet, 7, column, cell);
    }
}

fn a_new_column(sheet: &mut Sheet) {
    for row in 0..4 {
        put(sheet, row, NEW, text("paid"));
    }
}

/// What the person did, and one mistake.
type Break = (&'static str, fn(&mut Sheet), fn(&mut Outcome));

fn in_every_line(outcome: &mut Outcome, change: fn(&mut Vec<String>)) {
    for line in &mut outcome.lines {
        change(&mut line.texts);
    }
}

#[test]
fn a_wrong_rule_is_noticed() {
    let breaks: [Break; 17] = [
        ("one digit more", a_price, |outcome| {
            outcome.lines[3].texts[PRICE].push('1');
            outcome.changed[0].new.push('1');
        }),
        (
            "the next day",
            |sheet| put(sheet, 3, DAY, number(46_031.0, Look::Date)),
            |outcome| {
                assert_eq!(outcome.changed[0].new, "2026-01-09");
                outcome.lines[3].texts[DAY] = "2026-01-10".into();
                outcome.changed[0].new = "2026-01-10".into();
            },
        ),
        ("a new row is lost", a_new_row, |outcome| {
            outcome.lines.pop();
            outcome.added.pop();
        }),
        ("a new row that nobody sees", a_new_row, |outcome| {
            outcome.added.pop();
        }),
        ("a value of a new column is lost", a_new_column, |outcome| {
            outcome.lines[2].texts[NEW].clear();
        }),
        ("a new column ends too early", a_new_column, |outcome| {
            outcome.lines[3].texts.pop();
        }),
        ("an old row stands there twice", a_price, |outcome| {
            outcome.lines[2].source = Some(1);
        }),
        ("an old row is lost", a_price, |outcome| {
            outcome.lines.remove(5);
        }),
        (
            "two old rows have changed their places",
            a_price,
            |outcome| {
                outcome.lines.swap(4, 5);
            },
        ),
        ("a change that the list does not name", a_price, |outcome| {
            outcome.changed.pop();
        }),
        ("a change that the list names twice", a_price, |outcome| {
            outcome.changed.push(outcome.changed[0].clone());
        }),
        ("a change that is none", a_price, |outcome| {
            let mut change = outcome.changed[0].clone();
            change.old_row = 4;
            outcome.changed.push(change);
        }),
        ("the list names another text", a_price, |outcome| {
            outcome.changed[0].new = "1251.60".into();
        }),
        ("an empty field more in every row", a_price, |outcome| {
            in_every_line(outcome, |texts| texts.push(String::new()));
        }),
        ("the last field of every row is lost", a_price, |outcome| {
            in_every_line(outcome, |texts| drop(texts.pop()));
        }),
        ("a field in every row is lost", a_price, |outcome| {
            in_every_line(outcome, |texts| drop(texts.remove(3)));
        }),
        (
            "two fields stand below the title of the other one",
            a_price,
            |outcome| in_every_line(outcome, |texts| texts.swap(3, 4)),
        ),
    ];
    for (name, work, mistake) in breaks {
        let mut case = Case::new(CSV, work);
        let right = case.csv().to_owned();
        case.write_lines();
        assert_eq!(case.csv(), right, "{name}");
        assert_eq!(case.check(), Ok(()), "{name}");
        mistake(&mut case.outcome);
        case.write_lines();
        let found = case.check();
        assert!(matches!(found, Err(Refused::CheckFailed(_))), "{name}");
    }
}

/// The lines are right, and the bytes are not.
#[test]
fn a_wrong_byte_is_noticed() {
    let nothing: fn(&mut Sheet) = |_| {};
    let marked = format!("\u{feff}sep=,\r\n{CSV}");
    let cases = [
        (
            "no quotes",
            CSV,
            a_name as fn(&mut Sheet),
            "\"Example, Café\"",
            "Example, Café",
        ),
        ("another letter", CSV, a_name, "é", "e"),
        ("a quote more", CSV, a_name, "Example One", "\"Example One"),
        ("a row more", CSV, a_price, "100006", "\r\n100006"),
        ("another separator", CSV, a_price, ",", ";"),
        ("other line ends", CSV, a_price, "\r\n", "\n"),
        (
            "quotes that were not there",
            CSV,
            a_price,
            "Example One",
            "\"Example One\"",
        ),
        (
            "quotes that nobody has asked for",
            CSV,
            nothing,
            "Example One",
            "\"Example One\"",
        ),
        ("other line ends, and no change", CSV, nothing, "\r\n", "\n"),
        ("no line end at the end", CSV, a_price, "19.90\r\n", "19.90"),
        ("no mark", &marked, a_price, "\u{feff}", ""),
        ("no first line for Excel", &marked, a_price, "sep=,\r\n", ""),
    ];
    for (name, csv, work, right, wrong) in cases {
        let mut case = Case::new(csv, work);
        assert_eq!(case.check(), Ok(()), "{name}");
        let new = case.csv().replace(right, wrong);
        assert_ne!(case.csv(), new, "{name}");
        case.outcome.csv = Some(new.into());
        let found = case.check();
        assert!(
            matches!(found, Err(Refused::CheckFailed(_))),
            "{name}: {found:?}"
        );
    }
}

#[test]
fn days_are_counted_the_other_way_round() {
    for (iso, number) in [
        ("1900-01-01", 2.0),
        ("1900-03-01", 61.0),
        ("2000-02-29", 36_585.0),
        ("2026-01-09", 46_031.0),
        ("2100-03-01", 73_110.0),
    ] {
        assert_eq!(days_since_1899(iso), Some(number), "{iso}");
    }
    assert_eq!(days_since_1899("2026-00-01"), None);
}
