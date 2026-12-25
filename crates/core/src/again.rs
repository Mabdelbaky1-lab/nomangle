//! The save after a writing.
//!
//! The engine always compares the workbook with the CSV that was *opened*: only that one tells which value we put into which
//! cell. But once something is written, another CSV stands on the disk. What the person sees, and whether anything may be
//! written at all, is measured against that one.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// A column that is the same one in every version of the file: an old one by its place, a new one by its title.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum ColName {
    Old(usize),
    New(String),
}

impl ColName {
    /// The names of all new columns of a sheet, from left to right. The second one with the same title is known by title and number,
    /// or a change in one of the two would be written, and the list would say nothing about it.
    pub fn new_ones<'a>(titles: impl IntoIterator<Item = &'a str>) -> Vec<ColName> {
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        let mut name = |title: &'a str| {
            let count = seen.entry(title).or_default();
            *count += 1;
            match *count {
                1 => title.to_owned(),
                more => format!("{title}\0{more}"), // no cell holds a U+0000
            }
        };
        titles
            .into_iter()
            .map(|title| ColName::New(name(title)))
            .collect()
    }
    /// The title of a new column as a person knows it. An old one has its title in the table.
    pub fn title(&self) -> Option<&str> {
        match self {
            ColName::Old(_) => None,
            ColName::New(name) => name.split('\0').next(),
        }
    }
}

/// One row of a CSV that we wrote or would write. Empty fields are left out: a field that is empty and one that is not there say the same.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Standing {
    /// The row of the opened CSV, or `None` for a row that was added in Excel.
    pub source: Option<usize>,
    pub cells: BTreeMap<ColName, String>,
    /// It stands there as it was opened, because a question about it is open.
    pub waits: bool,
}

/// What a new CSV would change in the one that stands on the disk.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Since {
    /// Old row, column, text on the disk, new text.
    pub changed: Vec<(usize, ColName, String, String)>,
    /// Places in the new list: rows that the disk does not have.
    pub added: Vec<usize>,
    /// Places in the list of the disk: rows that the new CSV does not have.
    pub removed: Vec<usize>,
    pub columns_in: Vec<ColName>,
    pub columns_out: Vec<ColName>,
    /// Something that is on the disk already would go back to the opened state, only because a question is open. Then nothing may be written.
    pub takes_back: bool,
}

impl Since {
    /// Nothing to show. When the bytes are other ones all the same, only the order of the rows is new.
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty()
            && self.added.is_empty()
            && self.removed.is_empty()
            && self.columns_in.is_empty()
            && self.columns_out.is_empty()
    }
}

/// `disk`: the rows of the CSV on the disk now. `new`: the rows that we would write. `open`: is a question open?
pub fn since(disk: &[Standing], new: &[Standing], open: bool) -> Since {
    let by_source = |rows: &[Standing]| -> BTreeMap<usize, usize> {
        rows.iter()
            .enumerate()
            .filter_map(|(at, row)| Some((row.source?, at)))
            .collect()
    };
    let columns = |rows: &[Standing]| -> BTreeSet<ColName> {
        rows.iter()
            .flat_map(|row| row.cells.keys())
            .filter(|name| matches!(name, ColName::New(_)))
            .cloned()
            .collect()
    };
    let (was, now) = (by_source(disk), by_source(new));
    let (columns_was, columns_now) = (columns(disk), columns(new));
    let mut out = Since {
        columns_in: columns_now.difference(&columns_was).cloned().collect(),
        columns_out: columns_was.difference(&columns_now).cloned().collect(),
        ..Since::default()
    };

    for (source, &at) in &was {
        let Some(&there) = now.get(source) else {
            out.removed.push(at);
            continue;
        };
        let (old, row) = (&disk[at].cells, &new[there].cells);
        let names: BTreeSet<&ColName> = old.keys().chain(row.keys()).collect();
        for name in names {
            let (before, after) = (
                old.get(name).map_or("", String::as_str),
                row.get(name).map_or("", String::as_str),
            );
            if before != after {
                out.takes_back |= new[there].waits;
                // A column that comes or goes is one line for the person, not one for each cell
                if !out.columns_in.contains(name) && !out.columns_out.contains(name) {
                    out.changed
                        .push((*source, name.clone(), before.into(), after.into()));
                }
            }
        }
    }
    for (source, &at) in &now {
        if !was.contains_key(source) {
            out.added.push(at);
            out.takes_back |= new[at].waits;
        }
    }

    // Rows from Excel have no number. Equal contents, equal row
    let mut free: BTreeMap<&BTreeMap<ColName, String>, Vec<usize>> = BTreeMap::new();
    for (at, row) in disk
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, row)| row.source.is_none())
    {
        free.entry(&row.cells).or_default().push(at);
    }
    for (at, row) in new
        .iter()
        .enumerate()
        .filter(|(_, row)| row.source.is_none())
    {
        if free.get_mut(&row.cells).and_then(Vec::pop).is_none() {
            out.added.push(at);
        }
    }
    let gone: Vec<usize> = free.into_values().flatten().collect();
    out.takes_back = open && (out.takes_back || !gone.is_empty() || !out.columns_out.is_empty());
    out.removed.extend(gone);
    out.added.sort_unstable();
    out.removed.sort_unstable();
    out
}
