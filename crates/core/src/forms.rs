//! Is a column a column of numbers? And is the first row a row of titles? Chapter 4 of `docs/core.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::days::{is_iso_day, is_written_day};
use crate::{Table, as_number};

/// Why a column goes in as text, or how evenly its numbers are written.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// A column of numbers that are all written in the same way.
    #[serde(rename = "")]
    Plain,
    /// A column of numbers like 3, 1.5 and 2.25.
    Mixed,
    /// 007.
    Zeros,
    /// 4006381333931.
    Long,
    /// SKU-14, 08:30, 5 %.
    Digits,
    Words,
    Empty,
    /// 1.1 and 1.10 are versions, not amounts.
    Spelling,
}

/// What the cells of a column become.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(from = "(bool, usize, Why, usize)", into = "(bool, usize, Why, usize)")]
pub struct Form {
    pub number: bool,
    /// Behind the point, as most numbers of this column have them.
    pub decimals: usize,
    pub why: Why,
    /// The row of the text that made this a column of text, counted from 1. 0: it was not a single one.
    pub row: usize,
}

impl From<(bool, usize, Why, usize)> for Form {
    fn from((number, decimals, why, row): (bool, usize, Why, usize)) -> Form {
        Form {
            number,
            decimals,
            why,
            row,
        }
    }
}

impl From<Form> for (bool, usize, Why, usize) {
    fn from(form: Form) -> Self {
        (form.number, form.decimals, form.why, form.row)
    }
}

impl Form {
    /// Of a column in which nothing stands.
    pub(crate) const EMPTY: Form = Form::text(Why::Empty, 0);

    const fn text(why: Why, row: usize) -> Form {
        Form {
            number: false,
            decimals: 0,
            why,
            row,
        }
    }
}

/// Of two that are equally frequent the higher one.
pub(crate) fn most_frequent(counts: &BTreeMap<usize, usize>) -> Option<usize> {
    counts
        .iter()
        .max_by_key(|(number, count)| (**count, **number))
        .map(|(number, _)| *number)
}

pub(crate) fn only_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|sign| sign.is_ascii_digit())
}

/// `-0` and `-0.00`: Excel would drop the minus.
pub(crate) fn is_minus_zero(text: &str) -> bool {
    match text.strip_prefix("-0") {
        Some("") => true,
        Some(rest) => rest
            .strip_prefix('.')
            .is_some_and(|zeros| !zeros.is_empty() && zeros.bytes().all(|sign| sign == b'0')),
        None => false,
    }
}

/// A number that a machine gave: 00123, +447700900123, 10115.
fn is_code(text: &str) -> bool {
    match text.strip_prefix('+') {
        Some(digits) => only_digits(digits),
        None => only_digits(text) && (text.len() >= 5 || text.len() > 1 && text.starts_with('0')),
    }
}

/// These say by themselves that they are no title.
const KINDS: [fn(&str) -> bool; 3] = [is_iso_day, is_written_day, is_code];

/// What a column says about itself, taken in text by text from the top.
#[derive(Clone, Default)]
struct Column {
    /// Count of decimals, and how many numbers have it.
    numbers: BTreeMap<usize, usize>,
    /// The same, only of the whole numbers: 7.00 is one of them.
    wholes: BTreeMap<usize, usize>,
    /// Count of decimals, and the first row that has it with a 0 at the end.
    padded: BTreeMap<usize, usize>,
    words: usize,
    /// The first text that a number cell would damage.
    decided: Option<Form>,
    /// Texts below the first row, and how many of them are of each of the `KINDS`.
    below: usize,
    alike: [usize; 3],
}

impl Column {
    fn take(&mut self, row: usize, text: &str) {
        self.take_for_form(row, text);
        for (alike, is_kind) in self.alike.iter_mut().zip(KINDS) {
            // one other text is enough, so the rest of a long column costs nothing
            *alike += usize::from(*alike == self.below && is_kind(text));
        }
        self.below += 1;
    }

    fn take_for_form(&mut self, row: usize, text: &str) {
        if self.decided.is_some() {
            return;
        }
        if let Some((value, decimals)) = as_number(text) {
            *self.numbers.entry(decimals).or_default() += 1;
            if value.fract() == 0.0 {
                *self.wholes.entry(decimals).or_default() += 1;
            }
            if decimals > 0 && text.ends_with('0') {
                self.padded.entry(decimals).or_insert(row);
            }
        } else if is_minus_zero(text) || !text.contains(char::is_numeric) {
            self.words += 1;
        } else {
            let why = match (only_digits(text), text.starts_with('0')) {
                (true, true) => Why::Zeros,
                (true, false) => Why::Long,
                (false, _) => Why::Digits,
            };
            self.decided = Some(Form::text(why, row));
        }
    }

    fn form(&self) -> Form {
        if let Some(form) = self.decided {
            return form;
        }
        let Some(usual) = most_frequent(&self.numbers) else {
            return Form::text(
                if self.words > 0 {
                    Why::Words
                } else {
                    Why::Empty
                },
                0,
            );
        };
        let fewest = self.numbers.keys().find(|decimals| **decimals > 0);
        if let (Some(fewest), Some((most, row))) = (fewest, self.padded.last_key_value())
            && fewest < most
        {
            return Form::text(Why::Spelling, *row);
        }
        let numbers: usize = self.numbers.values().sum();
        if numbers * 5 < (numbers + self.words) * 4 {
            return Form::text(Why::Words, 0);
        }
        let whole = most_frequent(&self.wholes);
        let uneven = self.padded.is_empty() || whole.is_some_and(|whole| whole != usual);
        Form {
            number: true,
            decimals: usual,
            why: if self.numbers.len() > 1 && uneven {
                Why::Mixed
            } else {
                Why::Plain
            },
            row: 0,
        }
    }

    /// Is the first text one more of what stands below it? `None`: it says nothing, 2027 can be a title too.
    fn first_is_data(&self, first: &str, form: Form) -> Option<bool> {
        if first.is_empty() || self.below == 0 {
            return None;
        }
        if form.number {
            return match as_number(first) {
                Some((value, 0)) if (1900.0..=2100.0).contains(&value) => None,
                number => Some(number.is_some()),
            };
        }
        let all_alike = |(alike, _): &(usize, fn(&str) -> bool)| *alike == self.below;
        self.alike
            .into_iter()
            .zip(KINDS)
            .find(all_alike)
            .map(|(_, is_kind)| is_kind(first))
    }
}

/// Does the first filled row hold titles? And the form of every column. `first` is the number of this row.
pub(crate) fn find_forms(table: &Table, first: usize) -> (bool, Vec<Form>) {
    let mut columns = vec![Column::default(); table.width];
    let titles: Vec<_> = table.texts(first).collect();
    for (column, title) in columns.iter_mut().zip(&titles) {
        // a number cell would damage this title when somebody types it again
        if only_digits(title) && (title.starts_with('0') && title != "0" || title.len() > 15) {
            column.take_for_form(first + 1, title);
        }
    }
    take_rows(&mut columns, table, first + 1);
    let forms: Vec<Form> = columns.iter().map(Column::form).collect();

    let says: Vec<Option<bool>> = titles
        .iter()
        .zip(columns.iter().zip(&forms))
        .map(|(title, (column, form))| column.first_is_data(title, *form))
        .collect();
    if says.contains(&Some(false)) || !says.contains(&Some(true)) {
        return (true, forms);
    }
    let mut columns = vec![Column::default(); table.width];
    take_rows(&mut columns, table, first);
    (false, columns.iter().map(Column::form).collect())
}

fn take_rows(columns: &mut [Column], table: &Table, first: usize) {
    for row in first..table.rows.len() {
        for (column, text) in columns.iter_mut().zip(table.texts(row)) {
            if !text.is_empty() {
                column.take(row + 1, &text);
            }
        }
    }
}
