//! Why something was not possible: a sentence for every reason. The window and the terminal say the same.

use std::io;
use std::path::Path;

use nomangle_core::{OtherFile, Refused, Stop, column_letters};

use crate::folder::{Folder, Stopped};
use crate::home::NotRemoved;
use crate::names::name_of;
use crate::own::NotKept;
use crate::shape::alphabet_name;
use crate::texts::{Words, counted, isolated, number};
use crate::world::Trouble;

/// A sheet of Excel holds so many rows and columns, and we stop at so many cells: chapter 3 of `docs/core.md`.
const MOST_ROWS: usize = 1_048_576;
const MOST_COLUMNS: usize = 16_384;
const MOST_CELLS: usize = 30_000_000;

/// The engine says no: to a CSV that a person wants to open, or to the workbook that came back.
pub fn refused(w: Words, reason: &Refused) -> String {
    let say = |values: &[(&str, &str)]| w.t(&format!("no.{}", reason.code()), values);
    let at = |line: &usize| isolated(&line.to_string());
    match reason {
        Refused::NotCsv(what) => say(&[("what", &other_file(w, *what))]),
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

fn other_file(w: Words, what: OtherFile) -> String {
    let key = match what {
        OtherFile::Packed => "no.not-csv.excel",
        OtherFile::Pdf => "no.not-csv.pdf",
        OtherFile::Web => "no.not-csv.web",
    };
    w.t(key, &[])
}

/// The same for a file that a person wants to open, with what helps. `file`: its name. The window takes whatever is dropped on it, so not every one says that it is
/// a CSV.
pub fn not_opened(w: Words, file: &str, reason: &Refused) -> Vec<String> {
    let ends_with = |end: &&str| file.to_lowercase().ends_with(*end);
    if let Refused::NotCsv(what) = reason
        && ![".csv", ".tsv", ".txt"].iter().any(ends_with)
    {
        let said = w.t("no.not-csv.unlike", &[("what", &other_file(w, *what))]);
        let opens_itself = *what == OtherFile::Packed && ends_with(&".xlsx");
        let help = opens_itself.then(|| w.t("no.not-csv.xlsx", &[]));
        return [said].into_iter().chain(help).collect();
    }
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

/// Why a CSV called `file` was not written. `holder`: the program that has it open, when Windows tells its name. `kept`: here lies what it should hold.
pub fn stopped(
    w: Words,
    file: &str,
    why: Stopped,
    holder: Option<&str>,
    kept: &Path,
) -> Vec<String> {
    let said = |key: &str| w.t(key, &[]);
    let named = |key: &str| w.t(key, &[("file", &isolated(file))]);
    let windows = |usual| cannot_write(w, why.why.unwrap_or(usual), holder, kept);
    match why.stop {
        Stop::CsvGone => windows(Trouble::Gone),
        Stop::CsvInUse => windows(Trouble::InUse),
        Stop::CannotWrite => match why.why {
            Some(trouble) => cannot_write(w, trouble, holder, kept),
            None => vec![said("no.cannot-write")],
        },
        Stop::NoBackup => with_more(w, said("no.no-backup"), why.why),
        Stop::CsvChanged => vec![said("no.csv-changed")],
        Stop::CsvLost => vec![named("no.csv-lost.head"), said("no.csv-lost")],
        Stop::CheckAfter => vec![named("no.check-after.head"), said("no.check-after")],
        Stop::NotReadAgain => vec![said("no.not-read-again")],
        Stop::NothingToUndo => vec![named("no.nothing-to-undo")],
        Stop::BackupChanged => vec![said("no.backup-changed")],
    }
}

/// The same for a window: last what is safe.
pub fn not_written(
    w: Words,
    file: &str,
    why: Stopped,
    holder: Option<&str>,
    kept: &Path,
) -> Vec<String> {
    let safe = match why.stop {
        Stop::NotReadAgain => "no.not-read-again.safe",
        _ if why.stop == Stop::CsvGone || why.why == Some(Trouble::Gone) => "no.csv-gone.safe", // nobody knows whether it was touched
        _ => "no.write.safe",
    };
    let mut lines = stopped(w, file, why, holder, kept);
    lines.push(w.t(safe, &[]));
    lines
}

/// Why no earlier version came back, and where they are when trying again would not help.
pub fn not_undone(
    w: Words,
    folder: &Folder,
    why: Stopped,
    holder: Option<&str>,
    kept: &Path,
) -> Vec<String> {
    let file = name_of(&folder.card.csv);
    let mut lines = match why.stop {
        Stop::CsvChanged => vec![w.t("undo.newer", &[("file", &isolated(&file))])],
        _ => stopped(w, &file, why, holder, kept),
    };
    let does_not_pass = matches!(
        why.stop,
        Stop::CsvChanged | Stop::CsvGone | Stop::BackupChanged | Stop::CsvLost | Stop::CheckAfter
    ) || matches!(
        why.why,
        Some(Trouble::OwnRights | Trouble::SecondName | Trouble::Private)
    );
    if does_not_pass {
        lines.push(versions_are_in(w, &folder.path));
    }
    lines
}

/// The window says already that the CSV is lost or not right. Why did the old file not come back either?
pub fn not_put_back(w: Words, why: Stopped, holder: Option<&str>, kept: &Path) -> Vec<String> {
    match why.why {
        Some(trouble) => cannot_write(w, trouble, holder, kept),
        None => vec![w.t("no.cannot-write", &[])],
    }
}

/// So a person can take one out of the folder herself.
fn versions_are_in(w: Words, folder: &Path) -> String {
    w.t("undo.where", &[("path", &path(folder))])
}

fn cannot_write(w: Words, trouble: Trouble, holder: Option<&str>, kept: &Path) -> Vec<String> {
    let said = |key: &str| w.t(key, &[]);
    let reason = match (trouble, holder) {
        (Trouble::Gone, _) => said("no.csv-gone"),
        (Trouble::ReadOnly | Trouble::NoRight, _) => said("no.readonly"),
        (Trouble::InUse, None) => said("no.csv-in-use"),
        (Trouble::InUse, Some(program)) => {
            w.t("no.csv-in-use.by", &[("program", &isolated(program))])
        }
        (Trouble::Full, _) => said("no.full"),
        (Trouble::Network, _) => said("no.drive-gone"),
        (Trouble::Cloud, _) => said("no.cloud"),
        (Trouble::Protected, _) => w.t("no.protected", &[("path", &path(kept))]),
        (Trouble::OwnRights, _) => said("no.own-rights"),
        (Trouble::SecondName, _) => said("no.second-name"),
        (Trouble::Private, _) => said("no.private"),
        (Trouble::Other(_), _) => return with_more(w, said("no.cannot-write"), Some(trouble)),
    };
    vec![reason]
}

/// Windows has not opened the workbook, and `number` is its reason.
pub fn not_started(w: Words, number: i32) -> Vec<String> {
    const NO_PROGRAM_FOR_IT: i32 = 1155;
    vec![match number {
        NO_PROGRAM_FOR_IT => w.t("no.noexcel", &[]),
        _ => windows(w, number),
    }]
}

/// Why "Remove" and "Delete the copies of this file" have deleted nothing.
pub fn not_removed(w: Words, why: &NotRemoved) -> Vec<String> {
    match why {
        NotRemoved::Open(file) => vec![w.t("remove.open", &[("file", &isolated(file))])],
        NotRemoved::Pending(file) => vec![not_written_yet(w, file), w.t("remove.pending.way", &[])],
        NotRemoved::Broken { file, folder, why } => {
            let mut lines = stopped(w, file, *why, None, folder);
            lines.push(versions_are_in(w, folder));
            lines
        }
        NotRemoved::Entry(trouble) => no_entry(w, *trouble),
        NotRemoved::NotKept(why) => own_folder(w, why),
    }
}

/// The Excel file holds changes that are not in the CSV.
pub fn not_written_yet(w: Words, file: &str) -> String {
    w.t("remove.pending", &[("file", &isolated(file))])
}

/// The entry in the right-click menu could not be made or taken away.
pub fn no_entry(w: Words, trouble: Trouble) -> Vec<String> {
    with_more(w, w.t("no.entry", &[]), Some(trouble))
}

/// Our own folder cannot be written: nothing works without it.
pub fn own_folder(w: Words, why: &NotKept) -> Vec<String> {
    let reason = w.t("no.own-folder", &[("path", &path(&why.path))]);
    with_more(w, reason, Some(why.trouble))
}

/// A sentence of ours for what is not possible, and what Windows says about it when that says more.
fn with_more(w: Words, reason: String, trouble: Option<Trouble>) -> Vec<String> {
    let more = match trouble {
        Some(Trouble::Full) => Some(w.t("no.full", &[])),
        Some(Trouble::Network) => Some(w.t("no.drive-gone", &[])),
        Some(Trouble::Other(number)) => Some(windows(w, number)),
        _ => None,
    };
    [reason].into_iter().chain(more).collect()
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

/// "Copy list" did not get the clipboard. Without a word somebody would paste what lay there before.
pub fn not_copied(w: Words) -> String {
    w.t("no.copied", &[])
}

/// `left`: so many files were dropped at once and get no window, because only `most` do.
pub fn too_many(w: Words, most: usize, left: usize) -> String {
    counted("no.too-many", left, w.0, &[("most", &number(most))])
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
                "In the encoding Windows-1255 the file",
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

    const KEPT: &str = "C:\\Users\\Sara\\NoMangle\\files\\a\\products.csv";

    fn why(stop: Stop, why: Option<Trouble>, holder: Option<&str>) -> Vec<String> {
        let why = Stopped { stop, why };
        let lines = not_written(Words(Lang::En), "a.csv", why, holder, Path::new(KEPT));
        lines.into_iter().map(plain).collect()
    }

    #[test]
    fn who_cannot_delete_the_copies_of_a_lost_csv_learns_where_they_are() {
        let broken = NotRemoved::Broken {
            file: "a.csv".into(),
            folder: "C:\\ours\\a".into(),
            why: Stopped {
                stop: Stop::CsvLost,
                why: None,
            },
        };
        let lines = not_removed(Words(Lang::En), &broken);
        let lines: Vec<String> = lines.into_iter().map(plain).collect();
        assert_eq!(lines[0], "a.csv is not in its place at the moment");
        assert_eq!(lines[2], "The earlier versions are here: C:\\ours\\a");
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn a_pc_without_excel_is_told_what_is_missing() {
        let said = |number| plain(not_started(Words(Lang::En), number).swap_remove(0));
        assert!(said(1155).contains("no program for Excel files (.xlsx)"));
        assert!(said(5).starts_with("Windows says: ") && said(5).ends_with("(5)"));
    }

    #[test]
    fn a_reason_for_not_writing_ends_with_what_is_safe() {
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
            Trouble::Private,
            Trouble::Other(1117),
        ] {
            let lines = why(Stop::CannotWrite, Some(trouble), None);
            assert_eq!(
                lines.len(),
                2 + usize::from(trouble == Trouble::Other(1117))
            );
            let last = lines.last().unwrap();
            assert!(
                last.to_lowercase()
                    .contains("your work is still in the excel file")
            );
            // it is gone: nobody may say that it was not touched
            assert_eq!(last.contains("was not touched"), trouble != Trouble::Gone);
        }
    }

    #[test]
    fn what_windows_said_decides_the_reason() {
        let first = |stop, trouble, holder| why(stop, trouble, holder).swap_remove(0);
        let excel = Some("Microsoft Excel");
        for (stop, trouble, holder, reason) in [
            (
                Stop::CsvInUse,
                None,
                None,
                "Another program has the CSV open.",
            ),
            (
                Stop::CsvInUse,
                Some(Trouble::InUse),
                excel,
                "Microsoft Excel has the CSV open.",
            ),
            // the engine only knows that it could not take the place of the CSV
            (
                Stop::CsvInUse,
                Some(Trouble::ReadOnly),
                excel,
                "The CSV is write-protected",
            ),
            (
                Stop::CsvGone,
                None,
                None,
                "The CSV is not in its place any more.",
            ),
            (
                Stop::CsvGone,
                Some(Trouble::Network),
                None,
                "The drive or the network folder",
            ),
            (
                Stop::CannotWrite,
                None,
                None,
                "The new file could not be written into",
            ),
            (Stop::NoBackup, None, None, "The backup could not be made"),
            (
                Stop::CsvChanged,
                None,
                None,
                "The CSV was changed in the meantime.",
            ),
        ] {
            let said = first(stop, trouble, holder);
            assert!(said.starts_with(reason), "{stop:?} {trouble:?}: {said}");
        }
        assert!(first(Stop::CannotWrite, Some(Trouble::Protected), None).ends_with(KEPT));
        let full = why(Stop::NoBackup, Some(Trouble::Full), None);
        assert_eq!(full[1], "There is not enough space on the disk.");
    }
}
