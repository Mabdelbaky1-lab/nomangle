//! Which sheet holds the CSV, and which column is which. Chapter 7 of `docs/core.md`.
//!
//! Every column has a hidden name of ours, and Excel moves a name with its column.

use std::collections::{BTreeSet, HashSet};

use crate::xlsx::column_number;
use crate::*;

/// What may have happened to the columns of the CSV. Both are refused until the program can write them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Allowed {
    pub deleted: bool,
    pub moved: bool,
}

pub struct Places {
    /// Its number in `Contents::sheets`.
    pub sheet: usize,
    /// For every column of the CSV its column in the sheet. `None`: it was deleted.
    pub now: Vec<Option<usize>>,
}

pub fn find_places(
    book: &Workbook<'_>,
    table: &Table,
    allowed: Allowed,
) -> Result<Places, Refused> {
    if book.contents.marks.is_empty() {
        return find_by_titles(book, table);
    }
    let (mut now, mut sheets) = (Vec::with_capacity(table.width), BTreeSet::new());
    for mark in marks_in_order(&book.contents.marks, table)? {
        now.push(match whole_column(&mark.area) {
            Some((sheet, column)) => {
                sheets.insert(sheet);
                Some(column)
            }
            None if mark.area.contains("#REF!") => None,
            None => {
                return Err(Refused::MarksBroken(
                    "a name for something else than a column".into(),
                ));
            }
        });
    }
    let alive: Vec<usize> = now.iter().copied().flatten().collect();
    if alive.is_empty() {
        return Err(Refused::SheetGone);
    }
    if sheets.len() != 1 || alive.iter().collect::<HashSet<_>>().len() != alive.len() {
        return Err(Refused::MarksBroken(
            "columns in two sheets, or two in one place".into(),
        ));
    }
    if alive.len() < table.width && !allowed.deleted {
        let is_deleted = |column: &usize| now.get(*column) == Some(&None);
        let deleted = (0..table.width)
            .filter(is_deleted)
            .map(|column| table.title(column));
        return Err(Refused::ColumnDeleted(deleted.collect()));
    }
    if !alive.is_sorted() && !allowed.moved {
        return Err(Refused::ColumnMoved);
    }
    // Excel does not let two sheets have names that differ only in small and big letters
    let is_ours = |sheet: &SheetName| {
        let name = sheet.name.to_lowercase();
        sheets.iter().any(|ours| ours.to_lowercase() == name)
    };
    let sheet = book.contents.sheets.iter().position(is_ours);
    Ok(Places {
        sheet: sheet.ok_or(Refused::SheetGone)?,
        now,
    })
}

/// One for every column, or none is worth anything.
fn marks_in_order<'a>(marks: &'a [Mark], table: &Table) -> Result<Vec<&'a Mark>, Refused> {
    let mut found = vec![None; table.width];
    for mark in marks {
        if mark
            .file
            .as_ref()
            .is_some_and(|file| !table.sha256.starts_with(file))
        {
            return Err(Refused::OtherFile);
        }
        let place = mark
            .column
            .checked_sub(1)
            .and_then(|column| found.get_mut(column));
        match place {
            Some(place @ None) => *place = Some(mark),
            _ => {
                return Err(Refused::MarksBroken(
                    "a name twice, or for no column of the CSV".into(),
                ));
            }
        }
    }
    let found: Option<Vec<_>> = found.into_iter().collect();
    found.ok_or_else(|| Refused::MarksBroken("a column without a name".into()))
}

/// `'my orders'!$C:$C` or `orders!$C$1:$C$1048576`: the sheet, and the column when it is a whole one.
fn whole_column(area: &str) -> Option<(String, usize)> {
    let (sheet, cells) = area.rsplit_once('!')?;
    let (first, last) = cells.split_once(':')?;
    let (first, last) = (first.strip_prefix('$')?, last.strip_prefix('$')?);
    let first = first.strip_suffix("$1").unwrap_or(first);
    let last = last.strip_suffix("$1048576").unwrap_or(last);
    let column = column_number(first).filter(|_| first == last)?;
    Some((sheet_name_in(sheet)?, column))
}

/// `'it''s'` is the sheet `it's`. A plain name has no quotes around it.
fn sheet_name_in(area: &str) -> Option<String> {
    let name = area
        .strip_prefix('\'')
        .and_then(|name| name.strip_suffix('\''));
    let has_wrong_sign = match name {
        Some(name) => name.split("''").any(|part| part.contains('\'')),
        None => area.contains(['\'', '!', '#']),
    };
    let name = name.map_or_else(|| area.to_owned(), |name| name.replace("''", "'"));
    (!has_wrong_sign && !name.is_empty()).then_some(name)
}

/// Some programs drop our names. Then only a sheet with exactly the titles that we wrote is good enough, all filled and all
/// different. Nothing says that columns were moved, so they have to stand where they stood.
fn find_by_titles(book: &Workbook<'_>, table: &Table) -> Result<Places, Refused> {
    let head = table
        .head
        .filter(|_| table.titles)
        .ok_or(Refused::SheetUnknown)?;
    let titles: Vec<Key> = (0..table.width)
        .map(|column| table.put(head, column).into())
        .collect();
    let different: HashSet<&Key> = titles
        .iter()
        .filter(|title| **title != Key::Empty)
        .collect();
    if different.len() != titles.len() {
        return Err(Refused::SheetUnknown);
    }
    let mut found = Err(Refused::SheetUnknown);
    for sheet in 0..book.contents.sheets.len() {
        let cells = book.sheet(sheet)?;
        let row = cells.row(head);
        let has_title = |(column, title): (usize, &Key)| {
            row.is_some_and(|row| Key::from(row.cell(column)) == *title)
        };
        if titles.iter().enumerate().all(has_title) {
            if found.is_ok() {
                return Err(Refused::SheetUnknown);
            }
            found = Ok(sheet);
        }
    }
    Ok(Places {
        sheet: found?,
        now: (0..table.width).map(Some).collect(),
    })
}
