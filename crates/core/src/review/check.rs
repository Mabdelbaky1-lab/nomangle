//! The last look before anything is written: nothing of the workbook may be missing, whatever is another one now stands in the list of
//! changes, and the new file, read again, says what the workbook holds. Chapter 10.6 of `docs/core.md`.
//!
//! It uses no rule of the modules that have made the file, or the same mistake would be made twice: the columns are counted again, the
//! days are counted the other way round, and the texts come from the bytes that will stand on the disk.

use std::borrow::Cow;
use std::collections::HashMap;

use super::lines::Unlike;
use crate::amounts::float;
use crate::days::is_iso_day;
use crate::number::Fifteen;
use crate::*;

/// The changes that no row has shown yet: old row, old column, and the new text.
type Listed<'a> = HashMap<(usize, usize), &'a str>;

pub(super) fn check(
    review: &Review,
    outcome: &Outcome,
    unlike: &Unlike,
    order: Order,
) -> Result<(), Refused> {
    let Some(csv) = &outcome.csv else {
        return Ok(());
    };
    let check = Check {
        review,
        outcome,
        unlike,
        columns: columns_of(review, outcome),
        file: File::read(&review.table, csv)?,
    };
    check.file_says_what_was_meant()?;
    check.every_cell_is_there()?;
    check.every_old_row_is_there_once(order)?;
    check.list_names_every_change()?;
    if !check.file.is_same {
        check.line_ends_are_the_old_ones()?;
        check.texts_are_those_of_the_cells()?;
    }
    Ok(())
}

fn failed<T>(why: impl Into<String>) -> Result<T, Refused> {
    Err(Refused::CheckFailed(why.into()))
}

/// The new file, read again.
struct File<'a> {
    text: Cow<'a, str>,
    rows: Cow<'a, [RawRow]>,
    /// Byte by byte the opened one.
    is_same: bool,
}

impl<'a> File<'a> {
    fn read(table: &'a Table, csv: &[u8]) -> Result<File<'a>, Refused> {
        if *csv == table.data {
            return Ok(File {
                text: (&*table.text).into(),
                rows: (&*table.rows).into(),
                is_same: true,
            });
        }
        let Some(letters) = csv.strip_prefix(table.letters.mark) else {
            return failed("the new file has lost its mark");
        };
        let Ok(mut text) = decode(letters, table.letters.alphabet) else {
            return failed("the new file has other letters");
        };
        if !text.starts_with(&table.prefix) {
            return failed("the new file has lost its first line");
        }
        text.drain(..table.prefix.len());
        let rows = match read_rows(&text, table.separator, 1, None) {
            Err(Refused::OpenQuote { .. }) => return failed("a quote stays open in the new file"),
            rows => rows?,
        };
        Ok(File {
            text: text.into(),
            rows: rows.into(),
            is_same: false,
        })
    }

    fn fields(&self, row: &'a RawRow) -> impl Iterator<Item = &str> {
        row.fields.iter().map(|field| &self.text[field.clone()])
    }

    /// The whole row, without its end.
    fn line(&self, row: &RawRow) -> &str {
        match (row.fields.first(), row.fields.last()) {
            (Some(first), Some(last)) => &self.text[first.start..last.end],
            _ => "",
        }
    }
}

struct Check<'a> {
    review: &'a Review,
    outcome: &'a Outcome,
    unlike: &'a Unlike,
    /// The place in the sheet and the column of the first field in every row, of the second, and so on.
    columns: Vec<(usize, Col)>,
    file: File<'a>,
}

/// Counted here once more, and not taken from the lines.
fn columns_of(review: &Review, outcome: &Outcome) -> Vec<(usize, Col)> {
    let old = review.places.now.iter().zip(0..);
    let old = old.filter_map(|(place, column)| Some(((*place)?, Col::Old(column))));
    let new = outcome
        .columns_in
        .iter()
        .map(|place| (*place, Col::New(*place)));
    let mut columns: Vec<(usize, Col)> = old.chain(new).collect();
    columns.sort_unstable();
    columns
}

impl Check<'_> {
    fn lines(&self) -> impl Iterator<Item = (&Line, &RawRow)> {
        self.outcome.lines.iter().zip(self.file.rows.iter())
    }

    fn file_says_what_was_meant(&self) -> Result<(), Refused> {
        let is_meant = |(line, row): (&Line, &RawRow)| {
            let fields = self.file.fields(row).map(text_of);
            row.fields.len() == line.texts.len() && fields.eq(line.texts.iter().map(String::as_str))
        };
        if self.outcome.lines.len() != self.file.rows.len() || !self.lines().all(is_meant) {
            return failed("the new file does not read as it was meant");
        }
        let most = self.columns.len().max(1);
        if self.lines().any(|(_, row)| row.fields.len() > most) {
            return failed("a row of the new file has more fields than there are columns");
        }
        Ok(())
    }

    /// Or somebody has decided that it does not go in.
    fn every_cell_is_there(&self) -> Result<(), Refused> {
        let lines = self.lines();
        let lengths = lines.filter_map(|(line, row)| Some((line.row?, row.fields.len())));
        let lengths: HashMap<usize, usize> = lengths.collect();
        for row in &self.review.sheet.rows {
            if self.unlike.rows.contains(&row.row) {
                continue;
            }
            let length = lengths.get(&row.row).copied().unwrap_or(0);
            let is_missing = |(place, cell): &(usize, Cell)| {
                let at = self
                    .columns
                    .binary_search_by_key(place, |(place, _)| *place);
                at.is_ok_and(|at| at >= length && !self.is_free(row.row, self.columns.get(at)))
                    && !matches!(&cell.value, Value::Text(text) if text.is_empty())
            };
            if row.cells.iter().any(is_missing) {
                let row = row.row + 1;
                return failed(format!(
                    "row {row} of the sheet has something that is not in the new file"
                ));
            }
        }
        Ok(())
    }

    fn is_free(&self, row: usize, column: Option<&(usize, Col)>) -> bool {
        column.is_some_and(|(_, column)| self.unlike.cells.contains(&(row, *column)))
    }

    fn every_old_row_is_there_once(&self, order: Order) -> Result<(), Refused> {
        let mut seen = vec![false; self.review.table.rows.len()];
        let here = self.outcome.lines.iter().filter_map(|line| line.source);
        let removed = self.outcome.removed.iter().map(|row| row.old_row);
        for old in here.clone().chain(removed) {
            match seen.get_mut(old) {
                Some(seen) if !*seen => *seen = true,
                _ => return failed("an old row is there twice"),
            }
        }
        if !seen.iter().all(|seen| *seen) {
            return failed("an old row is missing");
        }
        if order == Order::Old && !here.is_sorted() {
            return failed("the old rows do not stand in their order");
        }
        Ok(())
    }

    /// What is another one in the new file is in the list of changes, and what is in the list is another one in the new file.
    fn list_names_every_change(&self) -> Result<(), Refused> {
        let outcome = self.outcome;
        let mut listed = Listed::new();
        for change in &outcome.changed {
            let Col::Old(column) = change.column else {
                return failed("the list of changes names a cell in a new column");
            };
            if listed
                .insert((change.old_row, column), &change.new)
                .is_some()
            {
                return failed("the list of changes names a cell twice");
            }
        }
        let added = outcome.added.iter();
        let added = added.flat_map(|row| std::iter::repeat_n(&row.cells, row.count));
        let new = outcome.lines.iter().filter(|line| line.source.is_none());
        if !added.eq(new.map(|line| &line.texts)) {
            return failed("the list of changes has other new rows than the new file");
        }
        let table = &self.review.table;
        let has_old_columns = self.has_old_columns();
        for (line, row) in self.lines() {
            let Some(old) = line.source else { continue };
            if !(has_old_columns && self.file.line(row) == table.row_text(old)) {
                self.list_names_row(old, line, row, &mut listed)?;
            }
        }
        if !listed.is_empty() {
            return failed("the list of changes names a cell that is not another one");
        }
        let is_empty = outcome.changed.is_empty()
            && outcome.added.is_empty()
            && outcome.removed.is_empty()
            && outcome.moved == 0
            && outcome.columns_in.is_empty()
            && self.unlike.emptied.is_empty();
        if is_empty && has_old_columns && !self.file.is_same {
            return failed("the new file is another one, and the list of changes is empty");
        }
        Ok(())
    }

    fn has_old_columns(&self) -> bool {
        let old = (0..self.review.table.width).map(Col::Old);
        self.columns.iter().map(|(_, column)| *column).eq(old)
    }

    /// `old`: the number of the old row. Its cells that are named are taken off the list.
    fn list_names_row(
        &self,
        old: usize,
        line: &Line,
        row: &RawRow,
        listed: &mut Listed<'_>,
    ) -> Result<(), Refused> {
        let table = &self.review.table;
        let fields: Vec<&str> = self.file.fields(row).collect();
        let columns = self.columns.iter().zip(&fields);
        let mut there: Vec<(usize, &str)> = columns
            .filter_map(|((_, column), field)| match column {
                Col::Old(column) => Some((*column, *field)),
                Col::New(_) => None,
            })
            .collect();
        there.sort_unstable();

        let is_empty = there.iter().all(|(_, field)| text_of(field).is_empty());
        let counts = line.row.is_some_and(|row| !self.unlike.rows.contains(&row));
        if is_empty && counts && self.unlike.emptied.contains(&old) {
            return Ok(()); // named as a row that was emptied
        }
        let mut before: Vec<&str> = (0..).map_while(|column| table.field(old, column)).collect();
        let is_gone = |column: usize| self.review.places.now.get(column) == Some(&None);
        if before == [""] && table.width > 1 {
            if fields == [""] {
                return Ok(());
            }
            before.clear(); // an empty line has no field at all
        } else if fields == ["\"\""] && (0..before.len()).all(is_gone) {
            return Ok(()); // it had only columns that were deleted
        }

        // its end moves only for a text
        let last = self.columns.get(fields.len().saturating_sub(1));
        let is_longer = matches!(last, Some((_, Col::Old(last))) if *last >= before.len());
        let last_text = fields
            .last()
            .map(|field| text_of(field))
            .unwrap_or_default();
        let is_there = |column: usize| there.binary_search_by_key(&column, |(at, _)| *at);
        let lost = || {
            let fields = before.iter().enumerate();
            fields.filter(|(column, _)| is_there(*column).is_err() && !is_gone(*column))
        };
        let has_lost = lost().next().is_some();
        if is_longer && last_text.is_empty()
            || has_lost && lost().all(|(_, field)| text_of(field).is_empty())
        {
            let row = old + 1;
            return failed(format!(
                "row {row} of the old file has more or fewer empty fields at its end"
            ));
        }

        let end = there.last().map_or(0, |(column, _)| column + 1);
        for column in (0..before.len().max(end)).filter(|column| !is_gone(*column)) {
            let old_field = before.get(column).copied();
            let new_field = is_there(column)
                .ok()
                .and_then(|at| there.get(at))
                .map(|(_, new)| *new);
            let old_text = text_of(old_field.unwrap_or_default());
            let new_text = text_of(new_field.unwrap_or_default());
            let is_named = if old_text == new_text {
                // one empty field alone gets its quotes
                let is_same = old_field == new_field || fields == ["\"\""];
                is_same || old_field.is_none() || new_field.is_none()
            } else {
                listed.remove(&(old, column)) == Some(&*new_text)
            };
            if !is_named {
                let (row, column) = (old + 1, column + 1);
                return failed(format!(
                    "row {row}, column {column} of the old file is not as the list of changes says"
                ));
            }
        }
        Ok(())
    }

    /// No list names a line end, so nothing may have happened to them.
    fn line_ends_are_the_old_ones(&self) -> Result<(), Refused> {
        let (old, new) = (&self.review.table.rows, &self.file.rows);
        let has_none = |row: &RawRow| row.end == LineEnd::None;
        let had_none = old.last().is_none_or(has_none);
        let is_other = |(line, row): (&Line, &RawRow)| {
            let before = line.source.and_then(|at| old.get(at));
            !has_none(row) && before.is_some_and(|old| !has_none(old) && old.end != row.end)
        };
        // only the last row can have none. An empty line needs one, or it is no line
        let ends_otherwise =
            |row: &RawRow| has_none(row) != had_none && !self.file.line(row).is_empty();
        if self.lines().any(is_other) || new.last().is_some_and(ends_otherwise) {
            return failed("the new file has other line ends");
        }
        Ok(())
    }

    fn texts_are_those_of_the_cells(&self) -> Result<(), Refused> {
        for (line, row) in self.lines() {
            let Some(at) = line.row else { continue };
            let cells = self.review.sheet.row(at);
            let stays = self.unlike.rows.contains(&at);
            for ((place, column), field) in self.columns.iter().zip(self.file.fields(row)) {
                let text = text_of(field);
                // a row that stays has its old texts. What stands in a new column can go in all the same
                let is_old = stays && (matches!(column, Col::Old(_)) || text.is_empty());
                if is_old || self.unlike.cells.contains(&(at, *column)) {
                    continue;
                }
                let cell = cells.and_then(|cells| cells.cell(*place));
                if !self.says(cell, *column, &text) {
                    let (row, column) = (at + 1, column_letters(*place));
                    return failed(format!(
                        "cell {column}{row} of the sheet does not hold what the new file says"
                    ));
                }
            }
        }
        Ok(())
    }

    /// Is this the text of the cell? Whatever is not certain needs an answer, and with an answer it is not asked here.
    fn says(&self, cell: Option<&Cell>, column: Col, text: &str) -> bool {
        let Some(cell) = cell else {
            return text.is_empty();
        };
        let is_number_column = match column {
            Col::Old(column) => self
                .review
                .table
                .forms
                .get(column)
                .is_some_and(|form| form.number),
            Col::New(_) => false,
        };
        let is_date = cell.look == Look::Date && is_iso_day(text);
        match &cell.value {
            Value::Number(value) => match float(text) {
                Some(number) => Fifteen::of(number) == Fifteen::of(*value),
                None => is_date && days_since_1899(text) == Some(*value + self.review.shift),
            },
            Value::Text(value) => {
                let number = |text| as_number(text).map(|(number, _)| number);
                text.replace("\r\n", "\n") == value.replace("\r\n", "\n")
                    || is_number_column && number(text).is_some() && number(text) == number(value)
            }
            Value::Bool(value) => text.eq_ignore_ascii_case(if *value { "true" } else { "false" }),
            Value::Error(_) => false,
            Value::Date(value) => is_date && value.get(..10) == Some(text),
        }
    }
}

/// The other way round than the program counts them: from the day to its number. 1 is 31 December 1899.
fn days_since_1899(iso: &str) -> Option<f64> {
    let mut parts = iso.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let is_leap = |year: i64| year % 4 == 0 && year % 100 != 0 || year % 400 == 0;
    let leap_days = |year: i64| year / 4 - year / 100 + year / 400; // of all years up to this one
    let lengths = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let months = lengths.iter().take(usize::try_from(month - 1).ok()?);
    let in_year = months.sum::<i64>() + i64::from(month > 2 && is_leap(year)) + day;
    let to_new_year = |year: i64| (year - 1) * 365 + leap_days(year - 1);
    // 30 December 1899 is day 0, two days before the new year of 1900
    Some((to_new_year(year) + in_year - to_new_year(1900) + 1) as f64)
}

#[cfg(test)]
mod tests;
