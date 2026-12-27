//! Rows and fields. Chapter 3 of `docs/core.md`.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::collections::BTreeMap;

use crate::letters::line_ends;
use crate::*;

/// What stands behind a row. The later one wins when two are there equally often.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LineEnd {
    None,
    Lf,
    Cr,
    CrLf,
}

impl LineEnd {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            LineEnd::None => "",
            LineEnd::Lf => "\n",
            LineEnd::Cr => "\r",
            LineEnd::CrLf => "\r\n",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct RawRow {
    /// Places in the text: nothing is copied.
    pub fields: Vec<std::ops::Range<usize>>,
    pub end: LineEnd,
}

pub(crate) const SEPARATORS: [char; 4] = ['\t', ';', ',', '|']; // in this order when everything else is equal
const MOST_ROWS: usize = 1_048_576;
pub(crate) const MOST_CELLS: usize = 30_000_000;

/// What speaks for a separator, the most important first.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Candidate {
    /// Every quote is closed. When another one is the best all the same, the reading says where its open quote is.
    closed: bool,
    /// Text behind a closing quote is rare: `"a"|"1,50"|"x"` read with a comma has the field `"a"|"1`.
    whole: bool,
    /// How many rows of a million have the most frequent number of fields.
    share: usize,
    is_tab: bool,
    width: usize,
    place: Reverse<usize>,
    separator: char,
    /// It stands in the first row, and in nine of ten. For the decimal commas only.
    is_everywhere: bool,
}

/// The separator that gives the most even rows, in the first 200 rows that are not empty.
pub fn find_separator(text: &str) -> char {
    let mut found = Vec::new();
    for (place, separator) in SEPARATORS.into_iter().enumerate() {
        let Ok((rows, open_quote)) = rows_before_open_quote(text, separator, Some(200)) else {
            return separator; // too many cells: the reading then says the same, with the number
        };
        let rows: Vec<Vec<&str>> = rows
            .into_iter()
            .map(|row| row.fields.into_iter().map(|field| &text[field]).collect())
            .filter(|row: &Vec<&str>| row.as_slice() != [""])
            .collect();
        let mut widths = BTreeMap::new();
        for row in &rows {
            *widths.entry(row.len()).or_insert(0) += 1;
        }
        let Some((width, count)) = widths
            .into_iter()
            .max_by_key(|(width, count)| (*count, *width))
        else {
            continue;
        };
        if width == 1 {
            continue;
        }
        let torn = |row: &&Vec<&str>| {
            row.iter()
                .any(|raw| raw.starts_with('"') && text_of(raw) == *raw)
        };
        let is_split = |row: &&Vec<&str>| row.len() > 1;
        let splits_the_first = rows.first().as_ref().is_some_and(is_split);
        found.push(Candidate {
            is_everywhere: splits_the_first
                && rows.iter().filter(is_split).count() * 10 >= rows.len() * 9,
            closed: open_quote.is_none(),
            whole: rows.iter().filter(torn).count() * 10 <= rows.len(),
            share: count * 1_000_000 / rows.len(), // at most 200 rows, so two different shares are never the same here
            is_tab: separator == '\t',
            width,
            place: Reverse(place),
            separator,
        });
    }
    let is_comma = |one: &Candidate| one.separator == ',';
    let share_of_comma = found.iter().find(|one| is_comma(one)).map(|one| one.share);
    // some rows of a list with semicolons can be shorter, and then its decimal commas look more even
    let is_as_good = |one: &Candidate| Some(one.share) >= share_of_comma || one.is_everywhere;
    let another = found.iter().any(|one| !is_comma(one) && is_as_good(one));
    if share_of_comma.is_some() && another && only_decimal_commas(text) {
        found.retain(|one| !is_comma(one));
    }
    found.into_iter().max().map_or(',', |best| best.separator)
}

/// In the first 200 lines every comma stands between two digits: `12,50;13,20`. Commas between two quotes of a line are not looked at.
fn only_decimal_commas(text: &str) -> bool {
    let mut rest = Some(text);
    for _ in 0..200 {
        let Some(from_here) = rest else { break };
        let (line, next) = match from_here.find(['\r', '\n']) {
            Some(end) => (&from_here[..end], Some(&from_here[end..])),
            None => (from_here, None),
        };
        rest = next.map(|next| next.strip_prefix("\r\n").unwrap_or_else(|| &next[1..]));
        let (mut seen, mut open) = (String::new(), line);
        while let Some((before, inside)) = open.split_once('"') {
            let Some((_, behind)) = inside.split_once('"') else {
                break;
            };
            seen.push_str(before);
            open = behind;
        }
        seen.push_str(open);
        let seen = seen.as_bytes();
        let digit = |at: Option<usize>| {
            at.and_then(|at| seen.get(at))
                .is_some_and(u8::is_ascii_digit)
        };
        if (0..seen.len())
            .any(|at| seen[at] == b',' && !(digit(at.checked_sub(1)) && digit(Some(at + 1))))
        {
            return false;
        }
    }
    true
}

/// The rows of `text`, at most `limit`. `first_line` is the number of its first line, for what is said about an open quote.
pub fn read_rows(
    text: &str,
    separator: char,
    first_line: usize,
    limit: Option<usize>,
) -> Result<Vec<RawRow>, Refused> {
    match rows_before_open_quote(text, separator, limit)? {
        (rows, None) => Ok(rows),
        (_, Some(quote)) => Err(Refused::OpenQuote {
            line: first_line + line_ends(&text.as_bytes()[..quote]),
        }),
    }
}

/// The rows, at most `limit`, and the place of a quote behind them that is opened and never closed.
/// What a sheet cannot hold is only counted from there on and not kept: a file of nothing but line ends must not fill the memory.
fn rows_before_open_quote(
    text: &str,
    separator: char,
    limit: Option<usize>,
) -> Result<(Vec<RawRow>, Option<usize>), Refused> {
    debug_assert!(SEPARATORS.contains(&separator));
    let (bytes, separator) = (text.as_bytes(), separator as u8);
    let (mut rows, mut fields) = (Vec::new(), Vec::new());
    let (mut row_count, mut field_count, mut at) = (0, 0, 0);
    while at < bytes.len() {
        let start = at;
        if bytes[at] == b'"' {
            let Some(behind) = behind_quotes(bytes, at) else {
                return Ok((rows, Some(start)));
            };
            at = behind;
        }
        while at < bytes.len()
            && !(bytes[at] == separator || bytes[at] == b'\n' || bytes[at] == b'\r')
        {
            at += 1;
        }
        let keep = row_count < MOST_ROWS && field_count < MOST_CELLS;
        field_count += 1;
        if keep {
            fields.push(start..at);
        }
        let end = match (bytes.get(at), bytes.get(at + 1)) {
            (Some(sign), next) if *sign == separator => {
                at += 1;
                if next.is_some() {
                    continue;
                }
                field_count += 1; // the file ends with a separator: one more empty field
                if keep {
                    fields.push(at..at);
                }
                LineEnd::None
            }
            (Some(b'\r'), Some(b'\n')) => LineEnd::CrLf,
            (Some(b'\r'), _) => LineEnd::Cr,
            (Some(_), _) => LineEnd::Lf,
            (None, _) => LineEnd::None,
        };
        at += match end {
            LineEnd::None => 0,
            LineEnd::Lf | LineEnd::Cr => 1,
            LineEnd::CrLf => 2,
        };
        row_count += 1;
        if keep {
            // a copy has no spare room, and there can be a million of them
            rows.push(RawRow {
                fields: fields.clone(),
                end,
            });
            fields.clear();
        }
        if limit == Some(row_count) {
            break;
        }
    }
    if row_count > MOST_ROWS {
        return Err(Refused::TooManyRows(row_count));
    }
    if field_count > MOST_CELLS {
        return Err(Refused::TooManyCells(field_count));
    }
    Ok((rows, None))
}

/// `at` is the place of a quote. The place behind its closing quote; `""` is a quote inside.
fn behind_quotes(bytes: &[u8], mut at: usize) -> Option<usize> {
    loop {
        at += 1;
        at += bytes.get(at..)?.iter().position(|sign| *sign == b'"')? + 1;
        if bytes.get(at) != Some(&b'"') {
            return Some(at);
        }
    }
}

/// What a field says. Something behind the closing quote is no legal CSV: such a field says what stands there.
pub fn text_of(raw: &str) -> Cow<'_, str> {
    match raw
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
    {
        Some(inside) if !inside.contains('"') => Cow::Borrowed(inside),
        Some(inside) if !inside.split("\"\"").any(|part| part.contains('"')) => {
            Cow::Owned(inside.replace("\"\"", "\""))
        }
        _ => Cow::Borrowed(raw),
    }
}
