//! Why something was not possible: a sentence for every reason. The window and the terminal say the same.

use std::io;
use std::path::Path;

use nomangle_core::{OtherFile, Refused, column_letters};

use crate::shape::alphabet_name;
use crate::texts::{Words, isolated, number};
use crate::world::Trouble;

/// A sheet of Excel holds so many rows and columns, and we stop at so many cells: `CORE.md` 3.
const MOST_ROWS: usize = 1_048_576;
const MOST_COLUMNS: usize = 16_384;
const MOST_CELLS: usize = 30_000_000;

/// The engine says no: to a CSV that a person wants to open, or to the workbook that came back.
pub fn refused(w: Words, reason: &Refused) -> String {
    let say = |values: &[(&str, &str)]| w.t(&format!("no.{}", reason.code()), values);
    let at = |line: &usize| isolated(&line.to_string());
    match reason {
        Refused::NotCsv(what) => {
            let what = match what {
                OtherFile::Packed => "no.not-csv.excel",
                OtherFile::Pdf => "no.not-csv.pdf",
                OtherFile::Web => "no.not-csv.web",
            };
            say(&[("what", &w.t(what, &[]))])
        }
        Refused::LettersBroken { letters, line } => say(&[
            ("enc", &isolated(&alphabet_name(*letters))),
            ("line", &at(line)),
        ]),
        Refused::LettersNotExact(letters) => say(&[("enc", &isolated(&alphabet_name(*letters)))]),
        Refused::LettersMixed { line } | Refused::OpenQuote { line } => say(&[("line", &at(line))]),
        Refused::TooManyRows(n) => say(&[
            ("n", &number(*n)),
            ("max", &number(MOST_ROWS)),
            ("rest", &number(n.saturating_sub(MOST_ROWS))),
        ]),
        Refused::TooManyColumns(n) => say(&[("n", &number(*n)), ("max", &number(MOST_COLUMNS))]),
        Refused::TooManyCells(n) => say(&[("n", &number(*n)), ("max", &number(MOST_CELLS))]),
        Refused::TextTooLong { row, column } => say(&[
            ("row", &isolated(&row.to_string())), // as Excel shows it at the side
            ("col", &isolated(&column_letters(column.saturating_sub(1)))),
        ]),
        Refused::Broken(detail) | Refused::TooLarge(detail) | Refused::MarksBroken(detail) => {
            say(&[("detail", &isolated(detail))])
        }
        Refused::ColumnDeleted(columns) => {
            let names: Vec<String> = columns.iter().map(|name| isolated(name)).collect();
            let names = names.join(&w.t("form.join", &[]));
            match columns.len() {
                ..2 => say(&[("col", &names)]),
                _ => w.t("no.columns-deleted", &[("col", &names)]),
            }
        }
        _ => say(&[]),
    }
}

/// The same for a CSV that a person wants to open, with what helps.
pub fn not_opened(w: Words, reason: &Refused) -> Vec<String> {
    let help = matches!(reason, Refused::OpenQuote { .. }).then(|| w.t("no.open-quote.help", &[]));
    [refused(w, reason)].into_iter().chain(help).collect()
}

/// Windows did not let us read a file that a person wants to open. `holder`: the program that has it open, when Windows tells its name.
pub fn not_read(w: Words, trouble: Trouble, holder: Option<&str>) -> String {
    match (trouble, holder) {
        (Trouble::Gone, _) => w.t("no.gone", &[]),
        (Trouble::InUse, None) => w.t("no.inuse", &[]),
        (Trouble::InUse, Some(program)) => w.t("no.inuse.by", &[("program", &isolated(program))]),
        (Trouble::Network, _) => w.t("no.drive-gone", &[]),
        (Trouble::Cloud, _) => w.t("no.cloud", &[]),
        (Trouble::Full, _) => w.t("no.full", &[]),
        (Trouble::Other(number), _) => windows(w, number),
        _ => w.t("no.access", &[]),
    }
}

/// Nothing was written into the CSV: the reason, and last what is safe. `kept`: here lies the finished CSV.
pub fn not_written(w: Words, trouble: Trouble, holder: Option<&str>, kept: &Path) -> Vec<String> {
    let reason = match (trouble, holder) {
        (Trouble::Gone, _) => w.t("no.csv-gone", &[]),
        (Trouble::ReadOnly | Trouble::NoRight, _) => w.t("no.readonly", &[]),
        (Trouble::InUse, None) => w.t("no.csv-in-use", &[]),
        (Trouble::InUse, Some(program)) => {
            w.t("no.csv-in-use.by", &[("program", &isolated(program))])
        }
        (Trouble::Full, _) => w.t("no.full", &[]),
        (Trouble::Network, _) => w.t("no.drive-gone", &[]),
        (Trouble::Cloud, _) => w.t("no.cloud", &[]),
        (Trouble::Protected, _) => w.t("no.protected", &[("path", &path(kept))]),
        (Trouble::OwnRights, _) => w.t("no.own-rights", &[]),
        (Trouble::SecondName, _) => w.t("no.second-name", &[]),
        (Trouble::Other(_), _) => w.t("no.cannot-write", &[]),
    };
    let safe = match trouble {
        Trouble::Gone => "no.csv-gone.safe", // nobody knows whether it was touched
        _ => "no.write.safe",
    };
    let mut lines = vec![reason];
    if let Trouble::Other(number) = trouble {
        lines.push(windows(w, number));
    }
    lines.push(w.t(safe, &[]));
    lines
}

/// Our own folder cannot be written: nothing works without it.
pub fn own_folder(w: Words, trouble: Trouble, folder: &Path) -> Vec<String> {
    let mut lines = vec![w.t("no.own-folder", &[("path", &path(folder))])];
    match trouble {
        Trouble::Full => lines.push(w.t("no.full", &[])),
        Trouble::Network => lines.push(w.t("no.drive-gone", &[])),
        Trouble::Other(number) => lines.push(windows(w, number)),
        _ => {}
    }
    lines
}

/// A reason without a sentence of its own, in the words of Windows and in its language.
pub fn windows(w: Words, number: i32) -> String {
    let said = io::Error::from_raw_os_error(number).to_string();
    let said = said.split(" (os error").next().unwrap_or(&said);
    let said = said.trim_end().trim_end_matches('.');
    let values = [
        ("message", &*isolated(said)),
        ("number", &*isolated(&number.to_string())),
    ];
    w.t("no.windows", &values)
}

/// A path as one value. What is no text in it is shown as `�`: it is only looked at, never opened.
pub fn path(path: &Path) -> String {
    isolated(&path.to_string_lossy())
}

#[cfg(test)]
mod tests {
    use nomangle_core::Alphabet;

    use super::*;
    use crate::texts::unframed;
    use crate::world::Lang;

    fn plain(text: String) -> String {
        unframed(&text)
    }

    #[test]
    fn every_refusal_has_a_sentence_with_its_facts() {
        let some = || "x".to_owned();
        let all = [
            (Refused::Empty, "The file is empty."),
            (Refused::TooBig, "It is bigger than 256 MB."),
            (
                Refused::NotCsv(OtherFile::Pdf),
                "This is a PDF, only its name ends with .csv.",
            ),
            (
                Refused::NotCsv(OtherFile::Packed),
                "This is an Excel file or a packed file, only",
            ),
            (
                Refused::NotCsv(OtherFile::Web),
                "This is a web page, only its name",
            ),
            (Refused::ZeroBytes, "It holds bytes that no text file has."),
            (
                Refused::LettersBroken {
                    letters: Alphabet::Utf16Le,
                    line: 1042,
                },
                "It should be written in UTF-16 LE, but line 1042 is not.",
            ),
            (Refused::LettersMixed { line: 7 }, "but line 7 is not."),
            (
                Refused::LettersNotExact(Alphabet::Windows(1255)),
                "In the alphabet Windows-1255 the file",
            ),
            (
                Refused::OpenQuote { line: 1042 },
                "In line 1042 a quotation mark",
            ),
            (
                Refused::TooManyRows(1_312_540),
                "It has 1,312,540 rows, and an Excel sheet holds 1,048,576. The other 263,964 rows",
            ),
            (
                Refused::TooManyColumns(20_000),
                "It has 20,000 columns, and an Excel sheet holds 16,384.",
            ),
            (
                Refused::TooManyCells(30_000_001),
                "It has 30,000,001 cells. NoMangle stops at 30,000,000.",
            ),
            (
                Refused::TextTooLong {
                    row: 1042,
                    column: 28,
                },
                "The text in row 1042, column AB is too long",
            ),
            (Refused::NewerRules, "a newer version of NoMangle"),
            (Refused::CsvChanged, "The CSV was changed in the meantime."),
            (Refused::NotXlsx, "The Excel file has a password now"),
            (Refused::NotComplete, "Excel did not finish saving."),
            (Refused::Broken(some()), "this form of an Excel file (x)"),
            (
                Refused::TooLarge(some()),
                "far bigger than this list can be (x)",
            ),
            (Refused::OtherFile, "belongs to another CSV"),
            (Refused::SheetGone, "The sheet with the list is missing"),
            (Refused::SheetEmpty, "The sheet is empty."),
            (
                Refused::SheetUnknown,
                "cannot find the list in the Excel file any more",
            ),
            (
                Refused::MarksBroken(some()),
                "do not fit together any more (x)",
            ),
            (
                Refused::ColumnDeleted(vec!["Price".into()]),
                "The column Price is missing.",
            ),
            (
                Refused::ColumnDeleted(vec!["Price".into(), "Stock".into()]),
                "These columns are missing: Price, Stock. NoMangle never removes a column.",
            ),
            (Refused::ColumnMoved, "The columns are in a new order."),
            (
                Refused::CheckFailed(some()),
                "found a difference that NoMangle cannot explain",
            ),
        ];
        for (reason, part) in all {
            let said = plain(refused(Words(Lang::En), &reason));
            assert!(said.contains(part), "{reason:?}: {said}");
            assert!(!refused(Words(Lang::Ar), &reason).is_empty());
        }
    }

    #[test]
    fn what_windows_says_is_said_without_its_number_twice() {
        let said = plain(windows(Words(Lang::En), 2));
        assert!(said.starts_with("Windows says: "), "{said}");
        assert!(said.ends_with(" (2)"), "{said}");
        assert_eq!(said.matches('2').count(), 1, "{said}");
        assert!(!said.contains("os error"), "{said}");
    }

    #[test]
    fn a_reason_for_not_writing_ends_with_what_is_safe() {
        let kept = Path::new("C:\\Users\\Sara\\NoMangle\\files\\a\\products.csv");
        for trouble in [
            Trouble::Gone,
            Trouble::ReadOnly,
            Trouble::NoRight,
            Trouble::InUse,
            Trouble::Full,
            Trouble::Network,
            Trouble::Cloud,
            Trouble::Protected,
            Trouble::OwnRights,
            Trouble::SecondName,
            Trouble::Other(1117),
        ] {
            let lines = not_written(Words(Lang::En), trouble, None, kept);
            let last = lines.last().unwrap();
            assert!(
                last.contains("your work is still in the Excel file")
                    || last.contains("Your work is still")
            );
            // it is gone: nobody may say that it was not touched
            assert_eq!(last.contains("was not touched"), trouble != Trouble::Gone);
            assert!(lines.len() >= 2);
        }
        let by = not_written(
            Words(Lang::En),
            Trouble::InUse,
            Some("Microsoft Excel"),
            kept,
        );
        assert!(plain(by[0].clone()).starts_with("Microsoft Excel has the CSV open."));
        let protected = not_written(Words(Lang::En), Trouble::Protected, None, kept);
        assert!(protected[0].contains("NoMangle\\files\\a\\products.csv"));
    }
}
