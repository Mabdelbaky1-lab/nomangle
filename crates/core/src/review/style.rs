//! How this file writes a field and ends a line, so that a new one looks like its neighbours. Chapter 10.4 of `docs/core.md`.

use std::collections::BTreeMap;

use crate::forms::most_frequent;
use crate::*;

pub(super) struct Style {
    /// Behind a new row.
    pub(super) line_end: LineEnd,
    /// Between two lines in one cell.
    inner_break: &'static str,
    /// Do most columns have quotes that they do not need?
    mostly_quoted: bool,
    /// So many fields has a new row.
    pub(super) usual_width: usize,
}

impl Style {
    pub(super) fn of(table: &Table, facts: &[Facts]) -> Style {
        let mut ends = BTreeMap::new();
        let mut widths = BTreeMap::new();
        let (mut breaks, mut long_breaks) = (0, 0);
        for (row, fields) in table.rows.iter().enumerate() {
            *ends.entry(fields.end).or_insert(0) += 1;
            for column in 0..fields.fields.len() {
                let field = table.raw(row, column);
                breaks += usize::from(field.contains('\n'));
                long_breaks += usize::from(field.contains("\r\n"));
            }
            if row >= table.first() && !is_empty_line(table, row) {
                *widths.entry(fields.fields.len()).or_insert(0) += 1;
            }
        }
        ends.remove(&LineEnd::None);
        let most = ends.into_iter().max_by_key(|(end, count)| (*count, *end));
        let known = || facts.iter().filter_map(|facts| facts.quoted);
        Style {
            line_end: most.map_or(LineEnd::CrLf, |(end, _)| end),
            inner_break: if long_breaks * 2 > breaks {
                "\r\n"
            } else {
                "\n"
            },
            mostly_quoted: known().filter(|quoted| *quoted).count() * 2 > known().count(),
            usual_width: most_frequent(&widths).unwrap_or(table.width),
        }
    }
}

/// A line without anything: no separator and no quotes.
pub(super) fn is_empty_line(table: &Table, row: usize) -> bool {
    table.field(row, 0) == Some("") && table.field(row, 1).is_none()
}

impl Review {
    /// The text as a field: quotes as most of its neighbours have them, and always where they are needed.
    /// `column`: `None` for one that the CSV does not have. `old`: the text that stood there.
    pub(super) fn field_of(&self, text: &str, column: Option<usize>, old: Option<&str>) -> String {
        let facts = column.and_then(|column| self.facts.get(column));
        let mostly = self.style.mostly_quoted;
        let quoted = facts.and_then(|facts| facts.quoted).unwrap_or(mostly);
        if text.is_empty() {
            let empty = facts.and_then(|facts| facts.empty_quoted);
            let quoted = empty.unwrap_or(mostly && quoted);
            return if quoted { "\"\"" } else { "" }.into();
        }
        let text = self.with_breaks(text, old);
        if quoted || self.table.needs_quotes(&text) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text
        }
    }

    /// Excel knows only LF for a line break in a cell.
    fn with_breaks(&self, text: &str, old: Option<&str>) -> String {
        let plain = text.replace("\r\n", "\n");
        match old.filter(|old| old.contains('\n')) {
            Some(old) if old.contains("\r\n") => plain.replace('\n', "\r\n"),
            Some(_) => plain,
            None => plain.replace('\n', self.style.inner_break),
        }
    }

    /// Can the letters of this file write it?
    pub(super) fn fits(&self, text: &str) -> bool {
        let alphabet = self.table.letters.alphabet;
        !text.contains('\0') && (alphabet == Alphabet::Utf8 || encode(text, alphabet).is_ok())
    }
}
