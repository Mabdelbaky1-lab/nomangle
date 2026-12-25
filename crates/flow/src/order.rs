//! The order of the rows, and of the columns that were added in Excel. Chapters 10.2 and 10.8 of `docs/core.md`.
//!
//! Sorting in Excel does not touch the file, unless the person asks for it. Once a new order was written, the file has it, and it never goes back by itself.

use std::collections::HashSet;

use nomangle_core::{ColName, Order, RawRow, Table, decode, read_rows};

use crate::facts::{Facts, OnDisk};

/// The order in which the new CSV has its rows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowOrder {
    /// The one of the CSV that was opened, whatever stands in Excel.
    Old,
    /// The one of Excel: the person has clicked on it in this list.
    Chosen,
    /// The one of Excel, because an earlier writing has put it into the file.
    InTheFile,
}

impl RowOrder {
    /// Read from the disk each time, and not remembered: Undo can have brought the old order back.
    pub fn of(disk: &OnDisk<'_>, is_chosen: bool) -> RowOrder {
        let was_written = !disk.sources().iter().flatten().is_sorted();
        match (was_written, is_chosen) {
            (true, _) => RowOrder::InTheFile,
            (_, true) => RowOrder::Chosen,
            (_, false) => RowOrder::Old,
        }
    }

    pub fn for_the_engine(self) -> Order {
        match self {
            RowOrder::Old => Order::Old,
            RowOrder::Chosen | RowOrder::InTheFile => Order::New,
        }
    }
}

/// What stands in another order than in the file, although nothing is changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Moved {
    Rows,
    Columns,
}

impl Facts<'_> {
    /// Do the rows that both files have follow each other in another order?
    pub fn moves_rows(&self) -> bool {
        let new: Vec<usize> = self
            .outcome
            .lines
            .iter()
            .filter_map(|line| line.source)
            .collect();
        !is_same_order(self.disk.sources().iter().flatten(), new.iter())
    }

    /// The same for the columns that were added in Excel. The others can stand in one order only.
    fn moves_columns(&self) -> bool {
        let is_new = |name: &&ColName| matches!(name, ColName::New(_));
        let new: Vec<ColName> = self
            .known
            .new_columns()
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        !is_same_order(self.disk.columns().iter().filter(is_new), new.iter())
    }

    /// `None`: everything stands where it stood.
    pub fn moved(&self) -> Option<Moved> {
        if self.moves_rows() {
            return Some(Moved::Rows);
        }
        self.moves_columns().then_some(Moved::Columns)
    }
}

/// Only what stands on both sides counts.
fn is_same_order<'a, T: Eq + std::hash::Hash + 'a>(
    one: impl Iterator<Item = &'a T>,
    other: impl Iterator<Item = &'a T>,
) -> bool {
    let (one, other): (Vec<&T>, Vec<&T>) = (one.collect(), other.collect());
    let in_one: HashSet<&T> = one.iter().copied().collect();
    let in_other: HashSet<&T> = other.iter().copied().collect();
    let one = one.iter().filter(|item| in_other.contains(*item));
    one.eq(other.iter().filter(|item| in_one.contains(*item)))
}

/// An empty list beside other bytes is right in one case only: the rows of both files are the same ones, without their line ends and in whatever order
/// (or new columns were moved). Everything else would be a change that the list does not show, and then nothing may be written.
pub fn has_the_same_rows(disk: &Table, new: &[u8]) -> bool {
    let Ok(text) = decode(new, disk.letters.alphabet) else {
        return false;
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let Some(text) = text.strip_prefix(disk.prefix.as_str()) else {
        return false;
    };
    let Ok(rows) = read_rows(text, disk.separator, 1, None) else {
        return false;
    };
    sorted(&disk.text, &disk.rows) == sorted(text, &rows)
}

fn sorted<'a>(text: &'a str, rows: &[RawRow]) -> Vec<&'a str> {
    let whole = |row: &RawRow| {
        let start = row.fields.first()?.start;
        text.get(start..row.fields.last()?.end)
    };
    let mut rows: Vec<&str> = rows.iter().filter_map(whole).collect();
    rows.sort_unstable();
    rows
}

#[cfg(test)]
mod tests {
    use nomangle_core::{Limits, Open};

    use super::*;

    fn table(data: &[u8]) -> Table {
        let how = Open::First {
            system: None,
            letters: None,
            separator: None,
        };
        Table::open(data.to_vec(), how, &Limits::default()).unwrap()
    }

    #[test]
    fn the_order_is_read_from_the_disk() {
        let table = table(b"no,name\n1,a\n2,b\n3,c\n");
        let order = |sources: &[Option<usize>], is_chosen| {
            RowOrder::of(&OnDisk::new(&table, sources, &[]), is_chosen)
        };
        let old = [Some(0), Some(1), Some(3), None];
        assert_eq!(order(&old, false), RowOrder::Old);
        assert_eq!(order(&old, true), RowOrder::Chosen);
        let new = [Some(0), None, Some(3), Some(1)];
        assert_eq!(order(&new, false), RowOrder::InTheFile);
        assert_eq!(order(&new, true), RowOrder::InTheFile);
        for (order, engine) in [
            (RowOrder::Old, Order::Old),
            (RowOrder::Chosen, Order::New),
            (RowOrder::InTheFile, Order::New),
        ] {
            assert_eq!(order.for_the_engine(), engine);
        }
    }

    #[test]
    fn only_what_both_have_can_stand_in_another_order() {
        for (one, other, is_same) in [
            (&[1, 2, 3][..], &[1, 2, 3][..], true),
            (&[1, 2, 3], &[1, 3], true),
            (&[1, 3], &[1, 2, 3], true),
            (&[1, 2, 3], &[1, 3, 2], false),
            (&[1, 2, 3], &[3, 1], false),
            (&[], &[2, 1], true),
        ] {
            let same = is_same_order(one.iter(), other.iter());
            assert_eq!(same, is_same, "{one:?} {other:?}");
        }
    }

    #[test]
    fn the_same_rows_in_another_order_are_no_change_in_a_value() {
        let disk = table(b"\xef\xbb\xbfsep=;\r\nno;name\r\n1;\"a\r\nb\"\r\n\r\n2;c");
        let has = |text: &str| has_the_same_rows(&disk, text.as_bytes());
        assert!(has("\u{feff}sep=;\r\nno;name\r\n2;c\n1;\"a\r\nb\"\r\n\r\n"));
        assert!(has(
            "\u{feff}sep=;\r\nno;name\r\n1;\"a\r\nb\"\r\n\r\n2;c\r\n"
        ));
        for (what, other) in [
            (
                "a value",
                "\u{feff}sep=;\r\nno;name\r\n1;\"a\r\nb\"\r\n\r\n2;d",
            ),
            (
                "quotation marks",
                "\u{feff}sep=;\r\nno;name\r\n1;\"a\r\nb\"\r\n\r\n2;\"c\"",
            ),
            (
                "an empty row less",
                "\u{feff}sep=;\r\nno;name\r\n1;\"a\r\nb\"\r\n2;c",
            ),
            (
                "a row twice",
                "\u{feff}sep=;\r\nno;name\r\n1;\"a\r\nb\"\r\n\r\n2;c\r\n2;c",
            ),
            (
                "the first line",
                "\u{feff}no;name\r\n1;\"a\r\nb\"\r\n\r\n2;c",
            ),
            (
                "a quotation mark that is never closed",
                "\u{feff}sep=;\r\nno;name\r\n1;\"a\r\nb\r\n\r\n2;c",
            ),
        ] {
            assert!(!has(other), "{what}");
        }
        assert!(!has_the_same_rows(&disk, b"\xff\xfe"), "other letters");
    }
}
