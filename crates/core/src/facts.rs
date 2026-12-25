//! What the old column looks like: only against it a new value can look strange. Chapter 9.1 of `docs/core.md`.

use std::collections::{BTreeMap, HashSet};

use crate::amounts::{comma_places, grouped_places, halves, is_in_brackets};
use crate::days::{DayForm, Days, LIKELY_DAYS};
use crate::forms::{most_frequent, only_digits};
use crate::signs::{has_eastern_digits, has_hidden};
use crate::*;

/// How many texts of a column have something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Share {
    No,
    Some,
    All,
}

pub struct Facts {
    /// A column of numbers.
    pub(crate) number: bool,
    /// A column that the CSV does not have: nothing to compare with, so only what is wrong everywhere counts.
    pub(crate) is_new: bool,
    /// 1.1 and 1.10 are two things here.
    pub(crate) spelling: bool,
    /// Decimals of a number with a fraction. 2.5 stays 2.5 between 1.5 and 2.25, and becomes 2.50 where 1.50 stands.
    pub(crate) decimals: usize,
    /// Decimals of a whole number: 1250.00 or 1250.
    pub(crate) whole: usize,
    pub(crate) most_places: usize,
    pub(crate) biggest: f64,
    /// Days stand here as the numbers that Excel counts them with.
    pub(crate) holds_days: bool,
    /// Codes with a fixed length. 0: the length says nothing.
    pub(crate) length: usize,
    /// Codes with zeros in front.
    pub(crate) zeros: bool,
    /// Texts like +447700900123. All: no number stands there without the sign.
    pub(crate) plus: Share,
    /// An apostrophe in front: `'0123` in all fields, or `'s-Hertogenbosch` in one.
    pub(crate) mark: Share,
    /// Is there a plain number at all, one with a point, one below zero? In an empty column nothing is strange.
    pub(crate) plain: bool,
    pub(crate) point: bool,
    pub(crate) minus: bool,
    /// (13.00) and never -13.00.
    pub(crate) brackets: bool,
    /// Decimals of amounts like 12,50.
    pub(crate) comma: Option<usize>,
    /// Decimals of amounts like 1,234.50.
    pub(crate) grouped: Option<usize>,
    /// How the column writes TRUE and FALSE.
    pub(crate) true_words: Option<[&'static str; 2]>,
    pub(crate) date: Option<DayForm>,
    /// The first and the last year of the days.
    years: Option<(u16, u16)>,
    /// Digits 0 to 9 and no others.
    pub(crate) western: bool,
    /// A text begins with `=`.
    pub(crate) equals: bool,
    /// Signs that nobody sees, or white space at an end, belong to this column.
    pub(crate) hidden: bool,
    pub(crate) edges: bool,
    /// The length of nearly all codes. 0: they have none.
    pub(crate) usual: usize,
    /// A barcode in this column is a slip of the scanner.
    pub(crate) no_barcodes: bool,
    /// Do most fields have quotes that they do not need? `None`: no field tells.
    pub(crate) quoted: Option<bool>,
    pub(crate) empty_quoted: Option<bool>,
    /// Words that the rules would ask about, and that stand here all the same.
    known: HashSet<String>,
}

const TRUE_WORDS: [[&str; 2]; 3] = [["TRUE", "FALSE"], ["true", "false"], ["True", "False"]];

impl Facts {
    pub fn of(table: &Table, column: usize) -> Facts {
        let form = table.forms.get(column).copied().unwrap_or(Form::EMPTY);
        let mut seen = Seen::default();
        for text in table.below(column) {
            seen.take(&text);
        }
        let mut facts = seen.facts(form);
        (facts.quoted, facts.empty_quoted) = quotes(table, column);
        if form.number || facts.date.is_some() || facts.comma.is_some() {
            let would_ask = |text: &str| facts.would_ask(text);
            let known = table
                .below(column)
                .filter(|text| would_ask(text))
                .map(Into::into);
            facts.known = known.collect();
        }
        facts
    }

    /// `cells`: the filled ones of the column, without its title.
    pub fn new_column(cells: &[&Cell]) -> Facts {
        let mut shown = BTreeMap::new();
        for places in cells.iter().filter_map(|cell| cell.shown_places()) {
            *shown.entry(places).or_default() += 1;
        }
        let decimals = most_frequent(&shown).unwrap_or(0);
        Facts {
            is_new: true,
            whole: decimals,
            decimals,
            most_places: shown.last_key_value().map_or(2, |(places, _)| *places),
            holds_days: true,
            ..Seen::default().facts(Form::EMPTY)
        }
    }

    /// Such a word stands there already, so nobody asks about one more. A plain number is no word.
    pub(crate) fn knows(&self, text: &str) -> bool {
        self.known.contains(text)
    }

    fn would_ask(&self, text: &str) -> bool {
        let is_strange = self.number
            || self.is_no_day(text)
            || self.comma.is_some() && halves(text, '.').is_some();
        is_strange && as_number(text).is_none()
    }

    /// The column holds only days, and this text is none of them, or not in their order.
    pub(crate) fn is_no_day(&self, text: &str) -> bool {
        match self.date {
            None | Some(DayForm::Compact) => false,
            Some(form) => !form.has(text) && !self.knows(text),
        }
    }

    /// More than ten years before or behind all days of this column. Of 5/1/30 Excel makes 1930, and in a column with 1447-07-05 a day
    /// in 2026 is wrong, although it is the same day.
    pub(crate) fn is_far_year(&self, day: &str) -> bool {
        let year = self
            .date
            .and_then(|form| form.year(day))
            .filter(|year| *year > 0);
        year.zip(self.years)
            .is_some_and(|(year, (first, last))| year + 10 < first || year > last + 10)
    }

    /// 2026-12-24 as this column writes it.
    pub(crate) fn day(&self, iso: &str) -> String {
        self.date
            .map_or_else(|| iso.to_owned(), |form| form.write(iso))
    }

    /// Decimals of this number, as its column writes them.
    pub(crate) fn decimals_of(&self, value: f64) -> usize {
        if value.fract() == 0.0 {
            self.whole
        } else {
            self.decimals
        }
    }
}

/// 6281000012345: twelve digits or more, and nothing else.
pub(crate) fn is_barcode(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    digits.len() >= 12 && only_digits(digits)
}

/// The length of 0501234567, SKU-0014 or 08:30.
pub(crate) fn code_length(text: &str) -> Option<usize> {
    let is_long_number = only_digits(text.strip_prefix('+').unwrap_or(text));
    let has = |kind: fn(u8) -> bool| text.bytes().any(kind);
    let is_code = text
        .bytes()
        .all(|sign| sign.is_ascii_alphanumeric() || b":_/.-".contains(&sign))
        && has(|sign| sign.is_ascii_digit())
        && has(|sign| sign.is_ascii_alphabetic() || sign == b':');
    (is_long_number || is_code).then_some(text.len())
}

type Counts = BTreeMap<usize, usize>;

/// What the texts of a column say, taken in one by one.
#[derive(Default)]
struct Seen {
    texts: usize,
    /// Plain numbers: how many, and their count of decimals. 7.00 stands in both.
    numbers: usize,
    points: Counts,
    wholes: Counts,
    padded: bool,
    most_places: usize,
    biggest: f64,
    day_numbers: usize,
    /// Lengths of texts that have only digits.
    lengths: Counts,
    zeros: bool,
    plus: usize,
    marks: usize,
    minus: bool,
    dashes: bool,
    brackets: bool,
    commas: Counts,
    grouped: Counts,
    true_words: [bool; 3],
    days: Days,
    codes: Counts,
    barcodes: bool,
    western: bool,
    eastern: bool,
    equals: bool,
    hidden: usize,
    edges: usize,
}

impl Seen {
    fn take(&mut self, text: &str) {
        let count = |counts: &mut Counts, key: Option<usize>| {
            if let Some(key) = key {
                *counts.entry(key).or_default() += 1;
            }
        };
        self.texts += 1;
        self.take_number(text);
        if only_digits(text) {
            count(&mut self.lengths, Some(text.len()));
            self.zeros |= text.len() > 1 && text.starts_with('0');
        }
        count(&mut self.commas, comma_places(text));
        count(&mut self.grouped, grouped_places(text));
        count(&mut self.codes, code_length(text));
        self.barcodes |= is_barcode(text);
        self.plus += usize::from(text.strip_prefix('+').is_some_and(only_digits));
        self.marks += usize::from(text.starts_with('\''));
        self.minus |= text.starts_with(['-', '(']);
        self.dashes |= text.starts_with('-');
        self.brackets |= is_in_brackets(text);
        self.equals |= text.starts_with('=');
        for (seen, words) in self.true_words.iter_mut().zip(TRUE_WORDS) {
            *seen |= words.contains(&text);
        }
        self.days.take(text);
        self.western |= text.contains(|sign: char| sign.is_ascii_digit());
        self.eastern |= has_eastern_digits(text);
        self.hidden += usize::from(has_hidden(text));
        self.edges += usize::from(has_edge(text));
    }

    fn take_number(&mut self, text: &str) {
        let Some((value, places)) = as_number(text) else {
            return;
        };
        self.numbers += 1;
        if value.fract() == 0.0 {
            *self.wholes.entry(places).or_default() += 1;
            self.day_numbers += usize::from(LIKELY_DAYS.contains(&(value as i64)));
        }
        if places > 0 {
            *self.points.entry(places).or_default() += 1;
            self.padded |= text.ends_with('0');
        }
        self.most_places = self.most_places.max(places);
        self.biggest = self.biggest.max(value.abs());
    }

    fn facts(self, form: Form) -> Facts {
        let is_empty = self.texts == 0;
        let digits: usize = self.lengths.values().sum();
        let share = |part: usize, is_all: bool| match (part, is_all) {
            (0, _) => Share::No,
            (_, false) => Share::Some,
            (_, true) => Share::All,
        };
        // one in ten: then it belongs to this column
        let is_usual = |count: usize, of: usize| count * 10 >= of.max(1);
        let with_point: usize = self.points.values().sum();
        let is_mostly_comma = !form.number && self.commas.values().sum::<usize>() > with_point;
        let comma = most_frequent(&self.commas).filter(|_| is_mostly_comma);
        let grouped = most_frequent(&self.grouped);
        let is_even = self.points.len() == 1 || self.padded;
        let (date, years) = self.days.form().unzip();
        Facts {
            number: form.number,
            is_new: false,
            spelling: form.why == Why::Spelling,
            decimals: match most_frequent(&self.points) {
                Some(places) if is_even => places,
                Some(_) => 0,
                None => form.decimals,
            },
            whole: most_frequent(&self.wholes).unwrap_or(form.decimals),
            most_places: self.most_places,
            biggest: self.biggest,
            holds_days: is_usual(
                self.day_numbers,
                if form.number {
                    self.numbers
                } else {
                    self.texts
                },
            ),
            length: self.code_length(form.number, digits),
            zeros: self.zeros,
            plus: share(self.plus, digits == 0),
            mark: share(self.marks, self.marks == self.texts),
            plain: is_empty || digits > 0 || self.numbers > 0,
            point: is_empty || with_point > 0,
            minus: is_empty || self.minus,
            brackets: self.brackets && !self.dashes,
            comma,
            grouped: grouped.filter(|_| comma.is_none() && self.biggest < 1000.0),
            true_words: TRUE_WORDS
                .into_iter()
                .zip(self.true_words)
                .find(|(_, seen)| *seen)
                .map(|(words, _)| words),
            date,
            years: years.flatten(),
            western: self.western && !self.eastern,
            equals: self.equals,
            hidden: is_usual(self.hidden, self.texts),
            edges: is_usual(self.edges, self.texts),
            usual: self.usual_code(),
            no_barcodes: form.number || self.texts >= 3 && !self.barcodes,
            quoted: None,
            empty_quoted: None,
            known: HashSet::new(),
        }
    }

    /// A shorter number has perhaps lost a zero. Without any zero in front the length must be the same everywhere to say something.
    fn code_length(&self, in_numbers: bool, digits: usize) -> usize {
        let enough = if in_numbers { 10 } else { 2 };
        let is_fixed = self.lengths.len() == 1
            && self.lengths.keys().all(|length| *length > 4)
            && digits >= enough
            && (!in_numbers || digits == self.numbers);
        most_frequent(&self.lengths)
            .filter(|_| self.zeros || is_fixed)
            .unwrap_or(0)
    }

    fn usual_code(&self) -> usize {
        let codes: usize = self.codes.values().sum();
        let is_usual = |length: &usize| {
            *length > 4
                && self
                    .codes
                    .get(length)
                    .is_some_and(|count| count * 10 >= codes * 9)
        };
        most_frequent(&self.codes)
            .filter(|_| codes >= 3 && codes * 2 >= self.texts)
            .filter(is_usual)
            .unwrap_or(0)
    }
}

pub(crate) fn has_edge(text: &str) -> bool {
    text.starts_with(char::is_whitespace) || text.ends_with(char::is_whitespace)
}

/// Do most fields of the column have quotes without a need? The filled ones, and the empty ones.
fn quotes(table: &Table, column: usize) -> (Option<bool>, Option<bool>) {
    let first = if table.rows.len() == 1 {
        0
    } else {
        table.first()
    };
    let (mut free, mut quoted, mut empty, mut empty_quoted) = (0, 0, 0, 0);
    for row in first..table.rows.len() {
        let Some(field) = table.field(row, column) else {
            continue;
        };
        if field.is_empty() || field == "\"\"" {
            empty += 1;
            empty_quoted += usize::from(!field.is_empty());
        } else if !table.needs_quotes(&text_of(field)) {
            free += 1;
            quoted += usize::from(field.starts_with('"'));
        }
    }
    let is_most = |part: usize, of: usize| (of > 0).then_some(part * 2 > of);
    (is_most(quoted, free), is_most(empty_quoted, empty))
}
