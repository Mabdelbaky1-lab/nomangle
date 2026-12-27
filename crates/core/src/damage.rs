//! What Excel alone would do to a file that somebody opens with a double click and saves. Chapter 12
//! of `docs/core.md`.
//!
//! It is calculated from known behaviour, with English names of months. What is not sure is not
//! counted, so the window says "at least".

use std::collections::BTreeMap;

use crate::forms::only_digits;
use crate::*;

/// So many places of every kind are shown.
const EXAMPLES: usize = 3;
/// A cell without a number form has room for so many digits beside a point. A whole number can have
/// one more, and from 100,000,000,000 on it is shown with a power.
const PLACES: usize = 10;

/// What this Windows says about numbers and days. There is no default: a list for another region
/// would be wrong.
#[derive(Clone, PartialEq, Debug)]
pub struct Region {
    pub decimal: char,
    /// Between the fields of a CSV.
    pub list: char,
    pub order: DayOrder,
    /// Between the parts of a day.
    pub sign: char,
    /// The old alphabet, for a CSV that does not say which one it has.
    pub letters: Alphabet,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DayOrder {
    DayMonth,
    MonthDay,
    YearMonth,
}

/// What happens to a cell. The order is that of the list.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Harm {
    /// 007 becomes 7.
    Zeros,
    /// +5 becomes 5.
    Plus,
    /// 123456789012 becomes 1.23457E+11.
    Long,
    /// 1-2 becomes 2-Jan.
    Date,
    /// 1E5 becomes 1.00E+05.
    Power,
    /// 2.50 becomes 2.5.
    Trail,
    /// It begins with `=`, so it is calculated.
    Formula,
    /// A 5 with a space in front becomes 5.
    Spaces,
}

/// What happens to the file as a whole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileHarm {
    /// UTF-8 without a mark is read as the old alphabet.
    Letters,
    /// This Windows separates fields with another sign. So Excel does not split the lines, and each one stands in one cell.
    Separator,
    /// Quotes that are not needed go.
    Quotes,
    /// Every line ends with CR LF.
    Lines,
}

#[derive(Clone, PartialEq, Debug)]
pub struct HarmAt {
    /// Row and column of the file, counted from 1.
    pub row: usize,
    pub column: usize,
    pub before: String,
    /// `None`: it changes, but we do not say into what.
    pub after: Option<String>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Damage {
    /// How many cells, and the first of them.
    pub cells: BTreeMap<Harm, (usize, Vec<HarmAt>)>,
    pub file: Vec<FileHarm>,
}

pub fn damage(table: &Table, region: &Region) -> Damage {
    let mut cells: BTreeMap<Harm, (usize, Vec<HarmAt>)> = BTreeMap::new();
    // in a cell with the whole line a zero in front is a letter among others
    let rows = if falls_together(table, region) {
        0
    } else {
        table.rows.len()
    };
    for row in 0..rows {
        for (column, text) in table.texts(row).enumerate() {
            let Some((harm, after)) = alone(&text, region) else {
                continue;
            };
            let (count, first) = cells.entry(harm).or_default();
            *count += 1;
            if first.len() < EXAMPLES {
                first.push(HarmAt {
                    row: row + 1,
                    column: column + 1,
                    before: text.into_owned(),
                    after,
                });
            }
        }
    }
    let file = file_harms(table, region);
    Damage { cells, file }
}

fn falls_together(table: &Table, region: &Region) -> bool {
    let is_said = table.width == 1 || !table.prefix.is_empty();
    !is_said && table.separator != region.list
}

fn file_harms(table: &Table, region: &Region) -> Vec<FileHarm> {
    let has_no_doubt = table.data.is_ascii() || !table.letters.mark.is_empty();
    let falls_together = falls_together(table, region);
    let is_other = |row: &RawRow| matches!(row.end, LineEnd::Lf | LineEnd::Cr);
    let harms = [
        (
            FileHarm::Letters,
            !has_no_doubt && table.letters.alphabet != region.letters,
        ),
        (FileHarm::Separator, falls_together),
        (
            FileHarm::Quotes,
            !falls_together && has_spare_quotes(table, region.list),
        ),
        (FileHarm::Lines, table.rows.iter().any(is_other)),
    ];
    let harms = harms.into_iter().filter(|(_, is_so)| *is_so);
    harms.map(|(harm, _)| harm).collect()
}

fn has_spare_quotes(table: &Table, list: char) -> bool {
    let needs = |text: &str| {
        text.contains([list, '"', '\r', '\n']) || text.starts_with(' ') || text.ends_with(' ')
    };
    (0..table.rows.len()).any(|row| {
        let mut texts = table.texts(row).enumerate();
        texts.any(|(column, text)| table.raw(row, column).starts_with('"') && !needs(&text))
    })
}

/// What Excel makes of a text, and which of its habits does it. `None`: the text stays as it is, or
/// we are not sure.
pub fn alone(text: &str, region: &Region) -> Option<(Harm, Option<String>)> {
    if text.len() > 1 && text.starts_with('=') {
        return Some((Harm::Formula, None));
    }
    let inner = text.trim_matches(' ');
    let (harm, after) = match Number::read(inner, region.decimal) {
        Some(number) => {
            let after = number.after()?.replace('.', &region.decimal.to_string());
            let has_spaces = inner.len() < text.len();
            let harm = if has_spaces {
                Harm::Spaces
            } else {
                number.harm()
            };
            (harm, Some(after))
        }
        None => (Harm::Date, after_as_day(inner, region)?),
    };
    (after.as_deref() != Some(text)).then_some((harm, after))
}

/// A number in any way that Excel reads: `+007`, `2.50`, `1e-5`.
struct Number<'a> {
    value: f64,
    has_plus: bool,
    has_power: bool,
    whole: &'a str,
    /// The digits behind the point.
    rest: &'a str,
}

fn without_sign(number: &str) -> &str {
    number.strip_prefix(['+', '-']).unwrap_or(number)
}

impl Number<'_> {
    fn read(text: &str, decimal: char) -> Option<Number<'_>> {
        let (digits, power) = match text.split_once(['e', 'E']) {
            Some((digits, power)) => (without_sign(digits), Some(without_sign(power))),
            None => (without_sign(text), None),
        };
        let (whole, rest) = match digits.split_once(decimal) {
            Some((whole, rest)) => (whole, Some(rest)),
            None => (digits, None),
        };
        let is_too_long = power.is_some_and(|power| power.len() > 2);
        if is_too_long || !only_digits(whole) || !rest.is_none_or(only_digits) {
            return None;
        }
        let value: f64 = text.replacen(decimal, ".", 1).parse().ok()?;
        value.is_finite().then_some(Number {
            value,
            has_plus: text.starts_with('+'),
            has_power: power.is_some(),
            whole,
            rest: rest.unwrap_or(""),
        })
    }

    fn harm(&self) -> Harm {
        if self.has_power {
            Harm::Power
        } else if self.has_plus {
            Harm::Plus
        } else if self.whole.len() > 1 && self.whole.starts_with('0') {
            Harm::Zeros
        } else if self.whole.len() <= 11 && self.rest.ends_with('0') {
            Harm::Trail
        } else {
            Harm::Long
        }
    }

    /// `None`: -0 and tiny numbers. We are not sure what Excel writes.
    fn after(&self) -> Option<String> {
        let size = self.value.abs();
        let is_tiny = size > 0.0 && size < 1e-4 && !self.has_power;
        if is_tiny || size == 0.0 && self.value.is_sign_negative() {
            return None;
        }
        if self.has_power {
            let (digits, power) = with_power(self.value, 2);
            return Some(digits + &power);
        }
        if size >= 1e11 {
            let (digits, power) = with_power(self.value, 5);
            let digits = digits.trim_end_matches('0').trim_end_matches('.');
            return Some(digits.to_owned() + &power);
        }
        Some(self.short().unwrap_or_else(|| {
            let places = PLACES.saturating_sub((size as u64).to_string().len());
            let shown = rounded(self.value, places).parse().unwrap_or(self.value);
            number_text(shown, 0)
        }))
    }

    /// Nearly every number has room for all its digits. Then only the zeros go that say nothing, and
    /// no digit is calculated: this runs for every cell of the file while the person waits.
    fn short(&self) -> Option<String> {
        let whole = match self.whole.trim_start_matches('0') {
            "" => "0",
            whole => whole,
        };
        let rest = self.rest.trim_end_matches('0');
        let sign = if self.value < 0.0 { "-" } else { "" };
        let point = if rest.is_empty() { "" } else { "." };
        (whole.len() + rest.len() <= PLACES).then(|| [sign, whole, point, rest].concat())
    }
}

/// 123456789012 with 5 places is `1.23457` and `E+11`.
fn with_power(value: f64, places: usize) -> (String, String) {
    let text = format!("{value:e}");
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let digits: f64 = digits.parse().unwrap_or(0.0);
    let mut power: i32 = power.parse().unwrap_or(0);
    let mut shown = rounded(digits, places);
    if shown.trim_start_matches('-').starts_with("10") {
        // 9.999 becomes 10.00, and that is 1.00 with one power more
        shown = rounded(digits / 10.0, places);
        power += 1;
    }
    let sign = if power < 0 { '-' } else { '+' };
    (shown, format!("E{sign}{:02}", power.abs()))
}

/// Short, and in full.
const MONTHS: [[&str; 2]; 12] = [
    ["Jan", "January"],
    ["Feb", "February"],
    ["Mar", "March"],
    ["Apr", "April"],
    ["May", "May"],
    ["Jun", "June"],
    ["Jul", "July"],
    ["Aug", "August"],
    ["Sep", "September"],
    ["Oct", "October"],
    ["Nov", "November"],
    ["Dec", "December"],
];

fn month_named(name: &str) -> Option<u32> {
    let name = if name.eq_ignore_ascii_case("sept") {
        "Sep"
    } else {
        name
    };
    let is_it = |names: [&str; 2]| names.iter().any(|one| name.eq_ignore_ascii_case(one));
    let mut months = (1..).zip(MONTHS);
    months
        .find(|(_, names)| is_it(*names))
        .map(|(month, _)| month)
}

fn short_name(month: u32) -> &'static str {
    let mut months = (1..).zip(MONTHS);
    let found = months.find(|(number, _)| *number == month);
    found.map_or("", |(_, [short, _])| short)
}

/// What a text becomes that Excel takes for a day. `None`: it does not. `Some(None)`: it does, but
/// this text is no day of any month, and then the year decides what is shown.
fn after_as_day(text: &str, region: &Region) -> Option<Option<String>> {
    named_day(text).map(Some).or_else(|| {
        let sign = if text.contains('-') { '-' } else { '/' };
        let mut parts = text.split(sign);
        let (first, second, third) = (parts.next()?, parts.next()?, parts.next());
        let are_numbers =
            only_digits(first) && only_digits(second) && third.is_none_or(only_digits);
        if !are_numbers || second.len() > 2 || parts.next().is_some() {
            return None;
        }
        match third {
            Some(third) => full_day([first, second, third], region).map(Some),
            None => short_day(first, second, region.order),
        }
    })
}

/// `MARCH1`, `1 Mar`, `Sep-45`: a month, and a day or else a year.
fn named_day(text: &str) -> Option<String> {
    let start = text.find(|sign: char| sign.is_ascii_digit())?;
    let (name, number) = if start > 0 {
        let (name, number) = text.split_at(start);
        (name.strip_suffix([' ', '-']).unwrap_or(name), number)
    } else {
        let (number, name) = text.split_at(text.find(|sign: char| !sign.is_ascii_digit())?);
        (name.strip_prefix([' ', '-']).unwrap_or(name), number)
    };
    let month = month_named(name)?;
    if number.len() > 2 {
        return None;
    }
    let (number, name) = (number.parse().ok()?, short_name(month));
    Some(if is_day_of(LEAP_YEAR, month, number) {
        format!("{number}-{name}")
    } else {
        format!("{name}-{number:02}")
    })
}

/// `1-2`, `3/4`.
fn short_day(first: &str, second: &str, order: DayOrder) -> Option<Option<String>> {
    if first.len() > 2 {
        return None;
    }
    let (first, second) = (first.parse().ok()?, second.parse().ok()?);
    let (day, month) = match order {
        DayOrder::DayMonth => (first, second),
        DayOrder::MonthDay | DayOrder::YearMonth => (second, first),
    };
    if is_day_of(LEAP_YEAR, month, day) {
        return Some(Some(format!("{day}-{}", short_name(month))));
    }
    (1..=12).contains(&day.min(month)).then_some(None)
}

/// `2026-12-24`, `24/12/26`.
fn full_day(parts: [&str; 3], region: &Region) -> Option<String> {
    let lengths = parts.map(str::len);
    let [first, second, third] = parts.map(|part| part.parse::<u32>().unwrap_or(0));
    let (year, month, day) = match (lengths, region.order) {
        ([4, _, 1 | 2], _) => (first, second, third),
        ([1 | 2, _, 2 | 4], DayOrder::DayMonth) => (third, second, first),
        ([1 | 2, _, 2 | 4], DayOrder::MonthDay) => (third, first, second),
        _ => return None,
    };
    let year = match (lengths, year) {
        ([1 | 2, _, 2], 0..30) => 2000 + year,
        ([1 | 2, _, 2], _) => 1900 + year,
        _ => year,
    };
    if year < 1900 || !is_day_of(year, month, day) {
        return None;
    }
    let sign = region.sign;
    Some(match region.order {
        DayOrder::DayMonth => format!("{day:02}{sign}{month:02}{sign}{year}"),
        DayOrder::MonthDay => format!("{month}{sign}{day}{sign}{year}"),
        DayOrder::YearMonth => format!("{year}{sign}{month:02}{sign}{day:02}"),
    })
}

/// For a day without a year: 29 February is one.
const LEAP_YEAR: u32 = 2024;

fn is_day_of(year: u32, month: u32, day: u32) -> bool {
    let is_leap = year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    let last = match month {
        2 if is_leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return false,
    };
    (1..=last).contains(&day)
}
