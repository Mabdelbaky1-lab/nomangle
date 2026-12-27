//! File 12: what Excel alone would do to a file that somebody opens with a double click.

mod common;

use nomangle_core::{Alphabet, Damage, DayOrder, FileHarm, Harm, Region, alone, damage};
use serde_json::{Value, json};

fn english() -> Region {
    region(&common::json("12-damage.json")["regions"]["en-US"])
}

fn region(facts: &Value) -> Region {
    let sign = |name: &str| facts[name].as_str().unwrap().chars().next().unwrap();
    Region {
        decimal: sign("decimal"),
        list: sign("list"),
        order: match facts["dates"].as_str().unwrap() {
            "dmy" => DayOrder::DayMonth,
            "mdy" => DayOrder::MonthDay,
            _ => DayOrder::YearMonth,
        },
        sign: sign("sign"),
        letters: serde_json::from_value(facts["letters"].clone()).unwrap(),
    }
}

fn name(harm: Harm) -> &'static str {
    match harm {
        Harm::Zeros => "zeros",
        Harm::Plus => "plus",
        Harm::Long => "long",
        Harm::Date => "date",
        Harm::Power => "power",
        Harm::Trail => "trail",
        Harm::Formula => "formula",
        Harm::Spaces => "spaces",
    }
}

#[test]
fn file_12_what_excel_makes_of_a_text() {
    let file = common::json("12-damage.json");
    let cases = file["cases"].as_array().unwrap();
    for case in cases {
        let region = region(&file["regions"][case[0].as_str().unwrap()]);
        let got = alone(case[1].as_str().unwrap(), &region);
        let got = got.map_or(Value::Null, |(harm, after)| json!([name(harm), after]));
        assert_eq!(got, case[2], "{case}");
    }
    for case in file["files"].as_array().unwrap() {
        let region = region(&file["regions"][case[0].as_str().unwrap()]);
        let table = common::table(case[1].as_str().unwrap().as_bytes()).unwrap();
        let found = damage(&table, &region);
        let cells = found.cells.iter();
        let cells: Vec<Value> = cells
            .map(|(harm, (count, _))| json!([name(*harm), count]))
            .collect();
        let harms = found.file.iter().map(|harm| match harm {
            FileHarm::Letters => "letters",
            FileHarm::Separator => "sep",
            FileHarm::Quotes => "quotes",
            FileHarm::Lines => "lines",
        });
        assert_eq!(json!(cells), case[2], "{case}");
        assert_eq!(json!(harms.collect::<Vec<_>>()), case[3], "{case}");
    }
    println!("file 12: {} texts", cases.len());
    assert!(cases.len() >= 98);
}

fn becomes(text: &str, harm: Harm, after: &str) {
    let got = alone(text, &english());
    assert_eq!(got, Some((harm, Some(after.to_owned()))), "{text}");
}

/// Excel rounds a half away from zero, in decimal digits. In the computer's own number 1.005 is a
/// little less, and an exact half would go to the even digit.
#[test]
fn a_half_goes_up() {
    becomes("1.005E3", Harm::Power, "1.01E+03");
    becomes("-1.125e3", Harm::Power, "-1.13E+03");
    becomes("9.995E-7", Harm::Power, "1.00E-06");
    becomes("9.9949E99", Harm::Power, "9.99E+99");
    becomes("123456500000", Harm::Long, "1.23457E+11");
    becomes("999999500000", Harm::Long, "1E+12");
}

/// Both sides of every border in the rules for numbers.
#[test]
fn how_much_of_a_number_is_shown() {
    becomes("0.50", Harm::Trail, "0.5");
    becomes("-2.50", Harm::Trail, "-2.5");
    becomes("5.0", Harm::Trail, "5");
    becomes("1.1234567891", Harm::Long, "1.123456789");
    becomes("12345.678901", Harm::Long, "12345.6789");
    becomes("12345678901.50", Harm::Trail, "12345678902");
    becomes("100000000000", Harm::Long, "1E+11");
    becomes("123456789012.50", Harm::Long, "1.23457E+11");
    for text in ["1.123456789", "12345678901", "99999999999", "0.0001", "-7"] {
        assert_eq!(alone(text, &english()), None, "{text}");
    }
}

/// When in doubt it says nothing: the list says "at least".
#[test]
fn what_is_not_sure_is_not_said() {
    let endless = "9".repeat(400);
    let numbers = [
        "0.00001", "0.000010", "-0.0", "-0E5", "1E100", "1E", "1E+", "1e+-5", "E5", "+", "-", ".5",
        "5.", "=", "\u{a0}5", "5\t", "", " ", &endless,
    ];
    let days = [
        "2/29/2023",
        "2-29-1900",
        "2-29-2100",
        "11/31/2026",
        "01/2/1899",
        "1/2/203",
        "2024-1-0005",
        "2024/1",
        "0/5",
        "1/0",
        "123/4",
        "1/234",
        "+1/2",
        "1/+2",
        "1/2/+9",
        "2-2/2024",
        "1/2/24/5",
        "Mai 5",
        "Mar100",
        "Mar 1a",
        "Mar",
        "5 5",
    ];
    for text in numbers.into_iter().chain(days) {
        assert_eq!(alone(text, &english()), None, "{text}");
    }
}

#[test]
fn a_day_in_every_order() {
    let after = |text, order| {
        let region = Region { order, ..english() };
        alone(text, &region).and_then(|(harm, after)| {
            assert_eq!(harm, Harm::Date);
            after
        })
    };
    let expect = |text, wanted: [Option<&str>; 3]| {
        let orders = [DayOrder::DayMonth, DayOrder::MonthDay, DayOrder::YearMonth];
        assert_eq!(
            orders.map(|order| after(text, order)),
            wanted.map(|day| day.map(str::to_owned))
        );
    };
    expect("1-2", [Some("1-Feb"), Some("2-Jan"), Some("2-Jan")]);
    expect("1-2-26", [Some("01/02/2026"), Some("1/2/2026"), None]);
    expect("1/2/1999", [Some("01/02/1999"), None, None]);
    expect("1/2/99", [Some("01/02/1999"), Some("1/2/1999"), None]);
    expect(
        "2024-2-29",
        [Some("29/02/2024"), Some("2/29/2024"), Some("2024/02/29")],
    );
    expect("4 Sept", [Some("4-Sep"); 3]);
    expect("05-March", [Some("5-Mar"); 3]);
    expect("feb29", [Some("29-Feb"); 3]);
    expect("sep45", [Some("Sep-45"); 3]);
    expect("Feb 0", [Some("Feb-00"); 3]);
    expect(
        "2024-2-9",
        [Some("09/02/2024"), Some("2/9/2024"), Some("2024/02/09")],
    );
    expect("2-29-2000", [None, Some("2/29/2000"), None]);
    expect("2-1-29", [Some("02/01/2029"), Some("2/1/2029"), None]);
    expect("2-1-30", [Some("02/01/1930"), Some("2/1/1930"), None]);
    expect("01/2/20245", [None; 3]);
    // no month has such a day. Excel takes it for a month and a year, and we do not say which one
    for text in ["31/2", "2-30", "11/31"] {
        assert_eq!(alone(text, &english()), Some((Harm::Date, None)));
    }
}

fn counts(damage: &Damage) -> Vec<(&'static str, usize, usize)> {
    let cells = damage.cells.iter();
    cells
        .map(|(harm, (count, first))| (name(*harm), *count, first.len()))
        .collect()
}

#[test]
fn a_whole_file() {
    let csv =
        "code,price,note\n\"007\",2.50,\"a,b\"\n008,2,=1+1\n009,,x\n010,1.10,1-2\n\"011\",3.0,é\n";
    let table = common::table(csv.as_bytes()).unwrap();
    let found = damage(&table, &english());
    assert_eq!(
        counts(&found),
        [
            ("zeros", 5, 3),
            ("date", 1, 1),
            ("trail", 3, 3),
            ("formula", 1, 1)
        ]
    );
    let (_, zeros) = &found.cells[&Harm::Zeros];
    let first: Vec<_> = zeros
        .iter()
        .map(|at| (at.row, at.column, at.before.as_str(), at.after.as_deref()))
        .collect();
    assert_eq!(
        first,
        [
            (2, 1, "007", Some("7")),
            (3, 1, "008", Some("8")),
            (4, 1, "009", Some("9"))
        ]
    );
    use FileHarm::*;
    assert_eq!(found.file, [Letters, Quotes, Lines]);

    // the same with a separator that this Windows does not have: every line stands in one cell, and 007 stays 007 in it
    let table = common::table(csv.replace(',', ";").as_bytes()).unwrap();
    let found = damage(&table, &english());
    assert_eq!(counts(&found), []);
    assert_eq!(found.file, [Letters, Separator, Lines]);
}

fn file_harms(csv: &[u8], region: &Region) -> Vec<FileHarm> {
    damage(&common::table(csv).unwrap(), region).file
}

#[test]
fn a_file_that_excel_leaves_as_it_is() {
    let quoted = b"code,price\r\nA,2.5\r\n\"B,C\",\" 3\"\r\n\"4 \",\"x\"\"y\"\r\n\"two\nlines\",\"or\rthree\"";
    assert_eq!(file_harms(quoted, &english()), []);
    assert_eq!(
        file_harms("\u{feff}a,b\r\né,1\r\n".as_bytes(), &english()),
        []
    );
    assert_eq!(file_harms(b"a,b\r\n\xe9,1\r\n", &english()), []);
    // the line sep= says which separator it is, and a file with one column has none
    assert_eq!(file_harms(b"sep=;\r\na;b\r\n1;2\r\n", &english()), []);
    let list = ';';
    assert_eq!(file_harms(b"a\r\nb\r\n", &Region { list, ..english() }), []);
}

#[test]
fn one_harm_for_the_whole_file() {
    let letters = Alphabet::Windows(1253);
    let greek = Region {
        letters,
        ..english()
    };
    assert_eq!(
        file_harms(b"a,b\r\n\xe9,1\r\n", &greek),
        [FileHarm::Letters]
    );
    assert_eq!(
        file_harms(b"a;b\r\n1;2\r\n", &english()),
        [FileHarm::Separator]
    );
    assert_eq!(
        file_harms(b"a,b\r\n\"1\",2\r\n", &english()),
        [FileHarm::Quotes]
    );
    assert_eq!(file_harms(b"a,b\r\n1,2\n", &english()), [FileHarm::Lines]);
    assert_eq!(file_harms(b"a,b\r1,2\r", &english()), [FileHarm::Lines]);
}
