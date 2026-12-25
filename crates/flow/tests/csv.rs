//! From a path to a table: what the file says about its alphabet, what a person has to say, and what happens in between. The reasons why a file cannot be
//! opened stand in `terminal.rs`, for `check` says them all.

#[allow(dead_code)] // every test file uses other parts of it
mod fake;
#[allow(dead_code)]
mod work;

use std::path::Path;

use fake::{Break, EXCEL, Hold, Pc};
use nomangle_core::{Alphabet, How, OtherFile, Refused, Table, encode};
use nomangle_flow::csv::{Csv, NotOpened, read};
use nomangle_flow::world::Trouble;
use work::{CSV, ONE};

const ARABIC: Alphabet = Alphabet::Windows(1256);
const GREEK: Alphabet = Alphabet::Windows(1253);
const WESTERN: Alphabet = Alphabet::Windows(1252);

/// Somebody opens the CSV. `chosen`: what she has said about its alphabet before.
fn open(pc: &Pc, chosen: Option<Alphabet>) -> Result<Csv, NotOpened> {
    pc.run(|world| read(&world, Path::new(CSV), chosen))
        .unwrap()
}

fn table(pc: &Pc, chosen: Option<Alphabet>) -> Box<Table> {
    match open(pc, chosen) {
        Ok(Csv::Table(table)) => table,
        Ok(Csv::Letters { guess, .. }) => panic!("asks, and guesses {guess:?}"),
        Err(why) => panic!("{why:?}"),
    }
}

/// -> the likely one
fn asked(pc: &Pc, chosen: Option<Alphabet>) -> Alphabet {
    match open(pc, chosen) {
        Ok(Csv::Letters { data, guess }) => {
            assert_eq!(data, pc.read(CSV).unwrap(), "the window shows lines of it");
            guess
        }
        Ok(Csv::Table(table)) => panic!("{:?} without a question", table.letters),
        Err(why) => panic!("{why:?}"),
    }
}

#[test]
fn an_old_alphabet_is_asked_for_once() {
    let pc = Pc::new();
    pc.write(CSV, encode("الاسم;الرقم\r\nسمير;007\r\n", ARABIC).unwrap());
    assert_eq!(asked(&pc, None), ARABIC);
    let table = table(&pc, Some(ARABIC));
    assert_eq!(table.letters.alphabet, ARABIC);
    assert_eq!(table.letters.how, How::Chosen);
    assert_eq!(table.text_at(1, 0), "سمير");

    // likely is only what fits the letters. This Windows is a Western one
    pc.write(CSV, encode("name\r\nZürich\r\n", WESTERN).unwrap());
    assert_eq!(asked(&pc, None), WESTERN);
    pc.write(CSV, encode("name\r\nΖυρίχη\r\n", GREEK).unwrap());
    assert_eq!(asked(&pc, None), WESTERN);
    pc.set(|settings| settings.system_alphabet = Some(GREEK));
    assert_eq!(asked(&pc, None), GREEK);
}

/// Most of them have bytes in their second line that are no UTF-8.
#[test]
fn nobody_is_asked_for_the_alphabet_of_a_pdf() {
    let pc = Pc::new();
    pc.write(CSV, b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n");
    let refused = Refused::NotCsv(OtherFile::Pdf);
    assert_eq!(open(&pc, None).err(), Some(refused.into()));
}

/// Excel has the file open, but it is not Excel that keeps us out.
#[test]
fn a_program_is_named_only_when_it_is_in_the_way() {
    for (trouble, holder) in [
        (Trouble::InUse, Some(EXCEL.to_owned())),
        (Trouble::NoRight, None),
    ] {
        let pc = Pc::new();
        pc.write(CSV, ONE);
        pc.open(CSV, EXCEL, Hold::Firm);
        pc.at("read products.csv", Break::Error(trouble));
        let refused = NotOpened::Windows { trouble, holder };
        assert_eq!(open(&pc, None).err(), Some(refused));
    }
}

#[test]
fn a_choice_does_not_count_against_the_file() {
    let pc = Pc::new();
    pc.write(CSV, "name\r\nسمير\r\n");
    let letters = table(&pc, Some(ARABIC)).letters;
    assert_eq!(
        (letters.alphabet, letters.how),
        (Alphabet::Utf8, How::Valid)
    );
    pc.write(CSV, "\u{feff}name\r\nسمير\r\n");
    let letters = table(&pc, Some(ARABIC)).letters;
    assert_eq!((letters.alphabet, letters.how), (Alphabet::Utf8, How::Mark));
}

/// The CSV was exported anew, and now it holds a byte that is no letter in the alphabet from last time.
#[test]
fn a_choice_that_does_not_fit_any_more_is_asked_for_again() {
    let pc = Pc::new();
    pc.write(CSV, encode("name\r\nΖυρίχη\r\n", GREEK).unwrap());
    assert_eq!(table(&pc, Some(GREEK)).letters.alphabet, GREEK);
    pc.write(CSV, b"name\r\nZ\xd2rich\r\n");
    assert_eq!(asked(&pc, Some(GREEK)), WESTERN);
    // that one says it in its first bytes, so it is never a choice
    asked(&pc, Some(Alphabet::Utf16Le));
}

const OPEN_QUOTE: &str = "الاسم,اللون\nكوب,\"أحمر\nصحن,أزرق\n";

#[test]
fn the_lines_around_a_mistake_are_read_with_the_same_alphabet() {
    let pc = Pc::new();
    pc.write(CSV, encode(OPEN_QUOTE, ARABIC).unwrap());
    let Err(why) = open(&pc, Some(ARABIC)) else {
        panic!("the quotation mark is never closed")
    };
    assert_eq!(why.line(), Some((2, "كوب,\"أحمر")));
    let NotOpened::Refused { place, .. } = why else {
        panic!("{why:?}")
    };
    let lines: Vec<&str> = place.iter().map(|shown| &*shown.text).collect();
    assert_eq!(lines, ["الاسم,اللون", "كوب,\"أحمر", "صحن,أزرق"]);
}

/// The file is read once more to show the place of the mistake, and at this moment it goes or becomes another one.
#[test]
fn no_other_lines_are_shown_when_the_file_changes_in_between() {
    type Act = fn(&Pc);
    let cases: [Act; 4] = [
        |pc| pc.delete(CSV),
        |pc| pc.write(CSV, b"name\r\n\xff\xff\r\n"),
        |pc| pc.write(CSV, ""),
        |pc| pc.write(CSV, "a;b\n1;2\n"),
    ];
    for act in cases {
        let pc = Pc::new();
        pc.write(CSV, OPEN_QUOTE);
        pc.after("read products.csv", act);
        let refused = Refused::OpenQuote { line: 2 };
        assert_eq!(open(&pc, None).err(), Some(refused.into()));
    }
}
