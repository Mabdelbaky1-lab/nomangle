//! A CSV in memory, and the value that each of its fields gets in the workbook. Chapters 3 and 4 of `docs/core.md`.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::fields::MOST_CELLS;
use crate::forms::find_forms;
use crate::*;

/// Goes up when a rule changes. A note from a newer version is not understood, so it is refused.
pub const RULES: u32 = 1;

const MOST_COLUMNS: usize = 16_384;
const MOST_LETTERS: usize = 32_767;
const MOST_BREAKS: usize = 253;

/// The value of a cell as we put it into the workbook.
#[derive(Clone, PartialEq, Debug)]
pub enum Put<'a> {
    Empty,
    Number(f64),
    Text(Cow<'a, str>),
}

impl<'a> From<Put<'a>> for Key<'a> {
    fn from(put: Put<'a>) -> Key<'a> {
        match put {
            Put::Empty => Key::Empty,
            Put::Number(number) => Key::number(number),
            Put::Text(text) => Key::Text(text),
        }
    }
}

impl Key<'_> {
    /// There is only one zero in a sheet.
    pub(crate) fn number(number: f64) -> Self {
        Key::Number((number + 0.0).to_bits())
    }
}

/// What the way back must know. It is kept beside the untouched CSV. The forms are frozen in it, so a version with better
/// rules still understands an old workbook.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Note {
    pub rules: u32,
    pub sha256: String,
    pub bytes: u64,
    pub letters: Alphabet,
    #[serde(with = "hex")]
    pub mark: Vec<u8>,
    pub separator: char,
    pub rows: usize,
    pub columns: usize,
    pub titles: bool,
    pub forms: Vec<Form>,
}

impl Note {
    /// Does it belong to this CSV, and do we understand it?
    fn fits(&self, sha256: &str) -> Result<(), Refused> {
        if self.rules > RULES {
            return Err(Refused::NewerRules);
        }
        if self.sha256 != sha256 {
            return Err(Refused::CsvChanged);
        }
        Ok(())
    }
}

pub enum Open<'a> {
    /// `system`: the old alphabet of this Windows. The other two are there when the person has chosen them.
    First {
        system: Option<Alphabet>,
        letters: Option<Alphabet>,
        separator: Option<char>,
    },
    Again(&'a Note),
}

/// As if this CSV was never opened before.
pub(crate) const ANEW: Open<'_> = Open::First {
    system: None,
    letters: None,
    separator: None,
};

pub struct Table {
    pub data: Vec<u8>,
    pub sha256: String,
    pub letters: Letters,
    /// The line `sep=;` with its end. Excel wants it, no other program does: it is kept and not shown.
    pub prefix: String,
    pub separator: char,
    /// Everything behind the mark and the prefix.
    pub text: String,
    pub rows: Vec<RawRow>,
    pub width: usize,
    /// False: the first row holds data already.
    pub titles: bool,
    /// The row with the titles. Without titles the row before the first data, if there is one.
    pub head: Option<usize>,
    pub forms: Vec<Form>,
}

impl Table {
    pub fn open(data: Vec<u8>, how: Open<'_>, limits: &Limits) -> Result<Table, Refused> {
        if data.len() as u64 > limits.csv_bytes {
            return Err(Refused::TooBig);
        }
        let sha256 = fingerprint(&data);
        if let Open::Again(note) = how {
            note.fits(&sha256)?;
            if !SEPARATORS.contains(&note.separator) {
                return Table::open(data, ANEW, limits); // a damaged note is no note
            }
        }
        find_kind(&data)?;
        let letters = letters_of(&data, &how)?;
        let mut text = read_text(&data, letters)?;
        let said = excel_line(&text);
        let prefix: String = said.map_or("", |(line, _)| line).to_owned();
        let said = said.map(|(_, separator)| separator);
        text.drain(..prefix.len());
        let separator = match how {
            Open::First { separator, .. } => separator.or(said),
            Open::Again(note) => Some(note.separator),
        };
        let separator = separator.unwrap_or_else(|| find_separator(&text));
        let rows = read_rows(&text, separator, 1 + usize::from(said.is_some()), None)?;
        let width = rows.iter().map(|row| row.fields.len()).max().unwrap_or(0);
        if width > MOST_COLUMNS {
            return Err(Refused::TooManyColumns(width));
        }
        // one very long row makes a wide sheet of all others
        let cells = rows.len().saturating_mul(width);
        if cells > MOST_CELLS * 4 {
            return Err(Refused::TooManyCells(cells));
        }
        if let Open::Again(note) = how
            && note.forms.len() != width
        {
            return Table::open(data, ANEW, limits);
        }
        let mut table = Table {
            sha256,
            data,
            letters,
            prefix,
            separator,
            text,
            rows,
            width,
            titles: true,
            head: None,
            forms: vec![],
        };
        let is_filled = |row: &usize| table.texts(*row).any(|text| !text.is_empty());
        let first = (0..table.rows.len()).find(is_filled).unwrap_or(0);
        (table.titles, table.forms) = match how {
            Open::Again(note) => (note.titles, note.forms.clone()),
            Open::First { .. } => find_forms(&table, first),
        };
        table.head = if table.titles {
            Some(first)
        } else {
            first.checked_sub(1)
        };
        table.fits_into_cells()?;
        Ok(table)
    }

    fn fits_into_cells(&self) -> Result<(), Refused> {
        for (row, fields) in self.rows.iter().enumerate() {
            for (column, field) in fields.fields.iter().enumerate() {
                if field.len() > MOST_BREAKS
                    && let Put::Text(text) = self.put(row, column)
                    && (text.matches('\n').count() > MOST_BREAKS
                        || text.encode_utf16().count() > MOST_LETTERS)
                {
                    let (row, column) = (row + 1, column + 1);
                    return Err(Refused::TextTooLong { row, column });
                }
            }
        }
        Ok(())
    }

    pub fn note(&self) -> Note {
        Note {
            rules: RULES,
            sha256: self.sha256.clone(),
            bytes: self.data.len() as u64,
            letters: self.letters.alphabet,
            mark: self.letters.mark.to_vec(),
            separator: self.separator,
            rows: self.rows.len(),
            columns: self.width,
            titles: self.titles,
            forms: self.forms.clone(),
        }
    }

    /// The number of the first row below the titles.
    pub fn first(&self) -> usize {
        self.head.map_or(0, |head| head + 1)
    }

    /// The field as it stands in the file, with its quotes. `None`: the row ends before it.
    pub fn field(&self, row: usize, column: usize) -> Option<&str> {
        let field = self.rows.get(row)?.fields.get(column)?;
        Some(&self.text[field.clone()])
    }

    pub fn raw(&self, row: usize, column: usize) -> &str {
        self.field(row, column).unwrap_or_default()
    }

    /// Every field of the file, as it stands there.
    pub(crate) fn fields(&self) -> impl Iterator<Item = &str> {
        let fields = self.rows.iter().flat_map(|row| &row.fields);
        fields.map(|field| &self.text[field.clone()])
    }

    /// A whole row as it stands in the file, without its end.
    pub(crate) fn row_text(&self, row: usize) -> &str {
        let fields = self.rows.get(row).map_or(&[][..], |row| &row.fields);
        match fields {
            [] => "",
            [only] => &self.text[only.clone()],
            [first, .., last] => &self.text[first.start..last.end],
        }
    }

    /// Every filled text of a column below the titles.
    pub fn below(&self, column: usize) -> impl Iterator<Item = Cow<'_, str>> {
        let fields = (self.first()..self.rows.len()).filter_map(move |row| self.field(row, column));
        fields.map(text_of).filter(|text| !text.is_empty())
    }

    /// What the field says.
    pub fn text_at(&self, row: usize, column: usize) -> Cow<'_, str> {
        text_of(self.raw(row, column))
    }

    pub fn texts(&self, row: usize) -> impl Iterator<Item = Cow<'_, str>> {
        let fields = self.rows.get(row).map_or(&[][..], |row| &row.fields);
        fields
            .iter()
            .map(|field| text_of(&self.text[field.clone()]))
    }

    pub fn put(&self, row: usize, column: usize) -> Put<'_> {
        let text = self.text_at(row, column);
        if text.is_empty() {
            return Put::Empty;
        }
        let in_numbers = self.forms.get(column).is_some_and(|form| form.number);
        match as_number(&text).filter(|_| in_numbers) {
            Some((value, _)) => Put::Number(value),
            None if text.contains("\r\n") => Put::Text(text.replace("\r\n", "\n").into()), // Excel's own line break in a cell
            None => Put::Text(text),
        }
    }

    /// What a person calls this column: its title, or its letter when the title is empty, only white space, or there twice.
    pub fn title(&self, column: usize) -> String {
        let titles = self.head.filter(|_| self.titles);
        let title = titles.map_or("".into(), |head| self.text_at(head, column));
        let count = titles
            .into_iter()
            .flat_map(|head| self.texts(head))
            .filter(|other| *other == title)
            .count();
        if count == 1 && !title.trim().is_empty() {
            title.into_owned()
        } else {
            column_letters(column)
        }
    }

    /// A field with this text needs quotes, or the next program reads something else.
    pub(crate) fn needs_quotes(&self, text: &str) -> bool {
        // a file with one column has no separator, so each of the four would make two columns of it
        let separates = |sign| {
            if self.width > 1 {
                sign == self.separator
            } else {
                SEPARATORS.contains(&sign)
            }
        };
        text.contains(|sign| separates(sign) || matches!(sign, '"' | '\r' | '\n'))
            || text.starts_with(' ')
            || text.ends_with(' ')
            || starts_with_sep(text)
    }
}

fn letters_of(data: &[u8], how: &Open<'_>) -> Result<Letters, Refused> {
    let (alphabet, how) = match how {
        Open::First {
            letters: None,
            system,
            ..
        } => return find_letters(data, *system),
        Open::First {
            letters: Some(chosen),
            ..
        } => (*chosen, How::Chosen),
        Open::Again(note) => (note.letters, How::Note),
    };
    let mark = alphabet.mark();
    Ok(Letters {
        alphabet,
        mark: if data.starts_with(mark) { mark } else { b"" },
        how,
    })
}

pub(crate) fn starts_with_sep(text: &str) -> bool {
    text.get(..4)
        .is_some_and(|begin| begin.eq_ignore_ascii_case("sep="))
}

/// The first line `sep=;` with its end, and the separator that it names.
fn excel_line(text: &str) -> Option<(&str, char)> {
    let behind = text.get(4..).filter(|_| starts_with_sep(text))?;
    let separator = behind
        .chars()
        .next()
        .filter(|sign| SEPARATORS.contains(sign))?;
    let end = match behind.as_bytes() {
        [_, b'\r', b'\n', ..] => 7,
        [_, b'\r' | b'\n', ..] => 6,
        [_] => 5,
        _ => return None,
    };
    Some((&text[..end], separator))
}

pub(crate) fn fingerprint(data: &[u8]) -> String {
    hex::text(&Sha256::digest(data))
}

/// Bytes as `efbbbf`.
mod hex {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub(crate) fn text(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub(super) fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&text(bytes))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<u8>, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = text.as_bytes().chunks(2).map(|pair| {
            let digits = std::str::from_utf8(pair)
                .ok()
                .filter(|digits| digits.len() == 2);
            digits.and_then(|digits| u8::from_str_radix(digits, 16).ok())
        });
        bytes
            .collect::<Option<_>>()
            .ok_or_else(|| D::Error::custom("not a line of hexadecimal numbers"))
    }
}
