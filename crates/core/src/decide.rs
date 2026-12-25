//! What a changed cell becomes. Chapter 9 of `docs/core.md`.
//!
//! A cell that still holds exactly the value that we put there never comes here: its old field goes into the new file.

use serde::{Deserialize, Serialize};

use crate::amounts::{halves, in_groups, loose_numbers};
use crate::days::{DayForm, LIKELY_DAYS, is_iso_day};
use crate::facts::Share;
use crate::forms::is_minus_zero;
use crate::number::Fifteen;
use crate::signs::{
    has_eastern_digits, has_hidden, with_western_digits, without_hidden, without_spaces,
};
use crate::*;

/// What is not clear about a cell, a row or a column. In the order in which the window shows them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Head,
    Alone,
    Column,
    Error,
    NoResult,
    Stale,
    Long,
    Twin,
    Zeros,
    Plus,
    Apostrophe,
    Date,
    MaybeDate,
    Percent,
    Truth,
    Form,
    Decimals,
    Comma,
    Spelling,
    Digits,
    Far,
    Word,
    Hidden,
    Equals,
    Letters,
    Merged,
    Titles,
    ShiftedRow,
    EmptiedRow,
    BlankRow,
    TotalRow,
    LooseRow,
}
/// The answers that a question can offer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Choice {
    /// The old text.
    Keep,
    /// The value of the workbook, plainly written.
    New,
    /// The same value in the form of its column.
    Form,
    Empty,
    /// This row or column does not go into the CSV.
    Out,
    In,
    /// The titles go back to the top.
    Top,
}

impl Kind {
    /// Its name in `texts.csv` (behind `q.`) and in `vectors/`.
    pub fn code(self) -> &'static str {
        match self {
            Kind::Head => "head",
            Kind::Alone => "alone",
            Kind::Column => "column",
            Kind::Error => "error",
            Kind::NoResult => "no-result",
            Kind::Stale => "stale",
            Kind::Long => "long",
            Kind::Twin => "twin",
            Kind::Zeros => "zeros",
            Kind::Plus => "plus",
            Kind::Apostrophe => "apostrophe",
            Kind::Date => "date",
            Kind::MaybeDate => "maybe-date",
            Kind::Percent => "percent",
            Kind::Truth => "truth",
            Kind::Form => "form",
            Kind::Decimals => "decimals",
            Kind::Comma => "comma",
            Kind::Spelling => "spelling",
            Kind::Digits => "digits",
            Kind::Far => "far",
            Kind::Word => "word",
            Kind::Hidden => "hidden",
            Kind::Equals => "equals",
            Kind::Letters => "letters",
            Kind::Merged => "merged",
            Kind::Titles => "titles",
            Kind::ShiftedRow => "shifted-row",
            Kind::EmptiedRow => "emptied-row",
            Kind::BlankRow => "blank-row",
            Kind::TotalRow => "total-row",
            Kind::LooseRow => "loose-row",
        }
    }
}

impl Choice {
    /// Its name in `texts.csv` (behind the kind of the question) and in `vectors/`.
    pub fn code(self) -> &'static str {
        match self {
            Choice::Keep => "keep",
            Choice::New => "new",
            Choice::Form => "form",
            Choice::Empty => "empty",
            Choice::Out => "out",
            Choice::In => "in",
            Choice::Top => "top",
        }
    }
}
/// What a changed cell becomes: written without a question, or asked.
#[derive(Clone, PartialEq, Debug)]
pub enum Decision {
    Write(String),
    Ask {
        kind: Kind,
        /// The value of the workbook, plainly written.
        new: Option<String>,
        /// The same in the form of its column, or what was probably meant.
        form: Option<String>,
        /// The answer that we suggest: `Keep`, `New` or `Form`.
        lead: Choice,
    },
}

fn ask(kind: Kind, new: String, form: Option<String>, lead: Choice) -> Decision {
    Decision::Ask {
        kind,
        new: Some(new),
        form,
        lead,
    }
}

/// Nobody wants what stands there now, or its digits are lost.
fn ask_only(kind: Kind) -> Decision {
    Decision::Ask {
        kind,
        new: None,
        form: None,
        lead: Choice::Keep,
    }
}

/// What a changed cell becomes. `old`: `None` in a new row. `shift`: the days between the two ways in which Excel counts them.
pub fn decide(cell: &Cell, facts: &Facts, old: Option<&str>, title: bool, shift: f64) -> Decision {
    let place = Place {
        facts,
        old,
        title,
        shift,
    };
    let look = match cell.look {
        Look::Mark => Look::Mark,
        _ => Look::Plain,
    };
    follow(place.decide_once(cell), old, |text| {
        place.decide_once(&Cell::typed(text, look))
    })
}

/// Where a cell stands: everything that its value is compared with.
struct Place<'a> {
    facts: &'a Facts,
    old: Option<&'a str>,
    title: bool,
    shift: f64,
}

/// A number, and how it can be written.
struct Amount<'a> {
    cell: &'a Cell,
    value: f64,
    digits: Fifteen,
    is_whole: bool,
    /// 13.5
    plain: String,
    /// In the form of its column: 13.50.
    padded: String,
}

impl Amount<'_> {
    /// All digits that a person typed. Of a formula, or of a number with a long tail, only as many as the column has.
    fn short(&self, places: usize) -> String {
        let is_long = self.cell.formula.is_some() || self.digits.is_full();
        if is_long && self.digits.places() > places {
            self.digits.rounded(places)
        } else {
            self.digits.text(places)
        }
    }
}

impl Place<'_> {
    fn decide_once(&self, cell: &Cell) -> Decision {
        match &cell.value {
            Value::Number(value) => self.number(cell, *value),
            Value::Text(text) => match as_number(text).filter(|_| self.facts.number && !self.title)
            {
                Some((value, _)) => self.number_as_text(cell, value),
                None => self.text(text, cell.look == Look::Mark),
            },
            Value::Bool(value) => match self.facts.true_words.filter(|_| !self.title) {
                Some([yes, no]) => Decision::Write(if *value { yes } else { no }.into()),
                None => ask(
                    Kind::Truth,
                    if *value { "TRUE" } else { "FALSE" }.into(),
                    None,
                    Choice::Keep,
                ),
            },
            Value::Error(Some(_)) => ask_only(Kind::Error),
            Value::Error(None) => ask_only(Kind::NoResult),
            Value::Date(text) => self.date(day_of(text), None),
        }
    }

    /// The first line that fits decides.
    fn number(&self, cell: &Cell, value: f64) -> Decision {
        // Excel keeps 15 digits, the others are lost already
        if value.abs() >= 1e15 || value != 0.0 && value.abs() < 1e-15 {
            return ask_only(Kind::Long);
        }
        if cell.look == Look::Date {
            return self.date(self.day_text(value), Some(value));
        }
        let digits = Fifteen::of(value);
        if cell.look == Look::Percent {
            return ask(
                Kind::Percent,
                digits.text(0),
                Some(percent_text(value)),
                Choice::Keep,
            );
        }
        let amount = self.amount(cell, value);
        if self.title {
            return self.number_as_title(&amount);
        }
        if let Some(decision) = self.was_this_number(&amount) {
            return decision;
        }
        self.in_the_column(&amount)
    }

    /// 13.5 as text, after the form Text or "Text to Columns", is the number 13.5.
    fn number_as_text(&self, cell: &Cell, value: f64) -> Decision {
        let cell = Cell {
            value: Value::Number(value),
            look: Look::Plain,
            places: None,
            formula: cell.formula.clone(),
        };
        let amount = self.amount(&cell, value);
        let old = self.old.and_then(as_number);
        if old.is_none_or(|(old, _)| old != value) {
            return self.in_the_column(&amount);
        }
        if self.old == Some(&amount.padded) {
            Decision::Write(amount.padded)
        } else {
            ask(Kind::Twin, amount.padded, None, Choice::Keep)
        }
    }

    fn amount<'a>(&self, cell: &'a Cell, value: f64) -> Amount<'a> {
        let digits = Fifteen::of(value);
        // a column of texts says nothing about decimals: then as the cell shows them
        let places = if self.has_own_places() {
            self.facts.decimals_of(value)
        } else {
            cell.places.map_or(0, usize::from)
        };
        Amount {
            cell,
            value,
            digits,
            is_whole: value.fract() == 0.0,
            plain: digits.text(0),
            padded: digits.text(places),
        }
    }

    fn has_own_places(&self) -> bool {
        self.facts.number || self.facts.is_new
    }

    /// Excel makes dates of `1-2`, `3/4` and `MARCH1`. `value`: the number of the day, when the cell has one.
    fn date(&self, day: Option<String>, value: Option<f64>) -> Decision {
        let facts = self.facts;
        if let Some(day) = &day
            && facts.date == Some(DayForm::Iso)
            && !self.title
            && is_iso_day(day)
            && !facts.is_far_year(day)
        {
            return Decision::Write(day.clone());
        }
        let in_numbers = facts.number && !self.title;
        // 5.25, typed into a cell that Excel still shows as a date
        let number = value.filter(|value| !self.is_likely_day(*value) && facts.date.is_none());
        let is_price = in_numbers && number.is_some_and(|value| value.abs() >= 1.0);
        Decision::Ask {
            kind: Kind::Date,
            new: number.map(|value| {
                number_text(
                    value,
                    if in_numbers {
                        facts.decimals_of(value)
                    } else {
                        0
                    },
                )
            }),
            form: day.map(|day| facts.day(&day)),
            lead: if is_price { Choice::New } else { Choice::Keep },
        }
    }

    fn is_likely_day(&self, value: f64) -> bool {
        LIKELY_DAYS.contains(&((value + self.shift) as i64))
    }

    /// A time alone has no day that could be counted from another year.
    fn day_text(&self, value: f64) -> Option<String> {
        day_text(if value >= 1.0 {
            value + self.shift
        } else {
            value
        })
    }

    /// 2027 is a good title, and it is never 2027.00.
    fn number_as_title(&self, amount: &Amount<'_>) -> Decision {
        let plain = amount.plain.clone();
        if amount.cell.look != Look::Plain {
            return ask(Kind::Form, plain, None, Choice::Keep);
        }
        if self.old != Some(&plain) && self.could_be_old(amount) {
            return ask(Kind::Twin, plain, None, Choice::Keep);
        }
        if amount.is_whole && self.is_likely_day(amount.value) {
            let day = day_text(amount.value + self.shift);
            return ask(Kind::MaybeDate, plain, day, Choice::Keep);
        }
        Decision::Write(plain)
    }

    /// 007 and 1E5 are 7 and 100000 after "Convert to number".
    fn could_be_old(&self, amount: &Amount<'_>) -> bool {
        self.old
            .is_some_and(|old| loose_numbers(old).contains(&amount.digits))
    }

    fn was_this_number(&self, amount: &Amount<'_>) -> Option<Decision> {
        if self.facts.number {
            None
        } else if self.old == Some(&amount.plain) {
            Some(Decision::Write(amount.plain.clone()))
        } else {
            self.could_be_old(amount)
                .then(|| ask(Kind::Twin, amount.plain.clone(), None, Choice::Keep))
        }
    }

    fn in_the_column(&self, amount: &Amount<'_>) -> Decision {
        self.shows_something_else(amount)
            .or_else(|| self.lost_its_signs(amount))
            .or_else(|| self.is_written_in_another_way(amount))
            .or_else(|| self.has_strange_digits(amount))
            .unwrap_or_else(|| Decision::Write(amount.padded.clone()))
    }

    /// The person sees `00042` or `1.00E+05` or a number that is a day, and we would write 42, 100000 or 46380.
    fn shows_something_else(&self, amount: &Amount<'_>) -> Option<Decision> {
        let (plain, padded) = (amount.plain.clone(), amount.padded.clone());
        if amount.cell.look == Look::Pad {
            let length = amount.cell.places.map_or(0, usize::from);
            let is_code = amount.is_whole && amount.value >= 0.0;
            let form = is_code.then(|| with_zeros(&plain, length));
            return Some(ask(Kind::Form, plain, form, Choice::Form));
        }
        if amount.cell.look == Look::Other {
            return Some(ask(Kind::Form, padded, None, Choice::Keep));
        }
        let could_be_day = amount.is_whole && self.is_likely_day(amount.value);
        if could_be_day && !self.facts.holds_days && !self.is_near(amount.value) {
            let day = day_text(amount.value + self.shift).map(|day| self.facts.day(&day));
            return Some(ask(Kind::MaybeDate, padded, day, Choice::Keep));
        }
        None
    }

    /// 18900 becomes 19900: the old number was of the same size, so the new one is no day by accident.
    fn is_near(&self, value: f64) -> bool {
        let old = self.old.and_then(as_number).map(|(old, _)| old.abs());
        old.is_some_and(|old| value.abs() <= 3.0 * old && old <= 3.0 * value.abs())
    }

    /// Excel drops an apostrophe, a plus sign and zeros in front.
    fn lost_its_signs(&self, amount: &Amount<'_>) -> Option<Decision> {
        let (facts, plain) = (self.facts, amount.plain.clone());
        if facts.mark == Share::All {
            return Some(ask(
                Kind::Apostrophe,
                amount.padded.clone(),
                Some(format!("'{plain}")),
                Choice::Form,
            ));
        }
        if facts.plus != Share::No && amount.is_whole && amount.value > 0.0 {
            let form = Some(format!("+{plain}"));
            let lead = if facts.plus == Share::All {
                Choice::Form
            } else {
                Choice::Keep
            };
            return Some(ask(Kind::Plus, plain, form, lead));
        }
        if amount.is_whole && amount.value >= 0.0 && plain.len() < facts.length {
            let form = Some(with_zeros(&plain, facts.length));
            let lead = if facts.zeros {
                Choice::Form
            } else {
                Choice::New
            };
            return Some(ask(Kind::Zeros, plain, form, lead));
        }
        None
    }

    /// 12,75 and (80.00) and 3,950.50, or a column in which nothing looks like this number.
    fn is_written_in_another_way(&self, amount: &Amount<'_>) -> Option<Decision> {
        let (facts, plain) = (self.facts, amount.plain.clone());
        if let Some(places) = facts.comma {
            let form = amount.short(places).replace('.', ",");
            return Some(ask(Kind::Comma, plain, Some(form), Choice::Form));
        }
        if facts.brackets && amount.value < 0.0 {
            let form = amount.short(amount.cell.places.map_or(0, usize::from));
            let form = format!("({})", form.trim_start_matches('-'));
            return Some(ask(Kind::Word, plain, Some(form), Choice::Form));
        }
        if let Some(places) = facts.grouped.filter(|_| amount.value.abs() >= 1000.0) {
            return Some(ask(
                Kind::Comma,
                plain,
                Some(in_groups(&amount.short(places))),
                Choice::Form,
            ));
        }
        if facts.spelling {
            let form = amount.digits.text(facts.most_places);
            return Some(ask(Kind::Spelling, plain, Some(form), Choice::Keep));
        }
        let nothing_like_it = !facts.plain
            || !facts.number
                && (!amount.is_whole && !facts.point || amount.value < 0.0 && !facts.minus);
        // the dash of a phone number is gone, and only Excel knows it
        (facts.is_no_day(&plain) || nothing_like_it)
            .then(|| ask(Kind::Word, amount.padded.clone(), None, Choice::Keep))
    }

    fn has_strange_digits(&self, amount: &Amount<'_>) -> Option<Decision> {
        let facts = self.facts;
        let own = self.has_own_places();
        let places = if own {
            Some(facts.most_places)
        } else {
            amount.cell.places.map(usize::from)
        };
        let is_tail = !amount.is_whole && amount.digits.is_full(); // 1/3
        if amount.digits.places() > places.unwrap_or(15) || is_tail {
            let rounded = places.map(|places| amount.digits.rounded(places));
            // 14.5 and not 14.50, where no number has a zero at its end
            let form = if own && facts.decimals == 0 {
                rounded.map(|text| without_zeros(&text))
            } else {
                rounded
            };
            let lead = match &amount.cell.formula {
                None => Choice::New,
                // rounding to whole numbers is offered, never suggested
                Some(_) if own && facts.most_places > 0 => Choice::Form,
                Some(_) => Choice::Keep,
            };
            return Some(ask(Kind::Decimals, amount.padded.clone(), form, lead));
        }
        // 1250 where the highest is 120.00: the point was forgotten
        let is_far = facts.number
            && facts.most_places > 0
            && amount.is_whole
            && facts.biggest > 0.0
            && amount.value.abs() > 10.0 * facts.biggest;
        is_far.then(|| ask(Kind::Far, amount.padded.clone(), None, Choice::Keep))
    }

    /// The first line that fits decides here too.
    fn text(&self, text: &str, mark: bool) -> Decision {
        if text.is_empty() {
            return Decision::Write(String::new());
        }
        self.has_strange_signs(text, mark)
            .or_else(|| self.is_no_word_of_the_column(text))
            .unwrap_or_else(|| Decision::Write(text.into()))
    }

    /// Signs that nobody sees, the digits of another keyboard, an apostrophe that Excel took for itself.
    fn has_strange_signs(&self, text: &str, mark: bool) -> Option<Decision> {
        let (facts, old) = (self.facts, self.old.unwrap_or_default());
        let clean = without_hidden(text);
        if clean != text && !facts.hidden && !has_hidden(old) {
            return Some(ask(
                Kind::Hidden,
                text.into(),
                Some(self.in_its_form(&clean)),
                Choice::Form,
            ));
        }
        if !self.title
            && facts.western
            && has_eastern_digits(text)
            && !text.contains(char::is_alphabetic)
        {
            let form = self.in_its_form(&with_western_digits(&clean));
            return Some(ask(Kind::Digits, text.into(), Some(form), Choice::Form));
        }
        let is_usual = facts.mark == Share::All || mark && facts.mark == Share::Some;
        if !text.starts_with('\'') && (old.starts_with('\'') || !self.title && is_usual) {
            return Some(ask(
                Kind::Apostrophe,
                text.into(),
                Some(format!("'{text}")),
                Choice::Form,
            ));
        }
        None
    }

    fn is_no_word_of_the_column(&self, text: &str) -> Option<Decision> {
        let facts = self.facts;
        if self.title {
            return None;
        }
        if facts.number {
            return (!facts.knows(text) && !is_minus_zero(text))
                .then(|| self.word_among_numbers(text));
        }
        if facts.comma.is_some() && halves(text, '.').is_some() && !facts.knows(text) {
            return Some(ask(
                Kind::Comma,
                text.into(),
                Some(text.replace('.', ",")),
                Choice::Form,
            ));
        }
        if facts.is_no_day(text) {
            let form = facts.date.and_then(|form| form.tidy(text));
            return Some(ask(Kind::Word, text.into(), form, Choice::Keep));
        }
        // other programs could calculate it
        let is_formula = text.len() > 1 && text.starts_with('=') && !facts.equals;
        is_formula.then(|| ask(Kind::Equals, text.into(), None, Choice::Keep))
    }

    /// 12,50 where the others are like 12.50. But 1,250 can be two things.
    fn word_among_numbers(&self, text: &str) -> Decision {
        let clean = without_hidden(text);
        let is_decimal = halves(&clean, ',').is_some_and(|(_, rest)| rest.len() != 3);
        let form = self.in_its_form(&if is_decimal {
            clean.replace(',', ".").into()
        } else {
            clean.clone()
        });
        ask(
            Kind::Word,
            text.into(),
            Some(form).filter(|form| *form != clean),
            Choice::Keep,
        )
    }

    /// The same text in the form of its column, when it is a number after all.
    fn in_its_form(&self, text: &str) -> String {
        let number = as_number(&without_spaces(text)).filter(|_| self.facts.number && !self.title);
        number.map_or_else(
            || text.to_owned(),
            |(value, places)| number_text(value, places.max(self.facts.decimals_of(value))),
        )
    }
}

fn with_zeros(digits: &str, length: usize) -> String {
    format!("{digits:0>length$}")
}

/// 14.50 becomes 14.5, and 14.00 becomes 14.
fn without_zeros(number: &str) -> String {
    match number.split_once('.') {
        Some((whole, rest)) => match rest.trim_end_matches('0') {
            "" => whole.to_owned(),
            rest => format!("{whole}.{rest}"),
        },
        None => number.to_owned(),
    }
}

/// `2026-12-24T10:30:00Z` becomes 2026-12-24 10:30, and midnight is the day alone. `None`: it is no day, or it has seconds.
fn day_of(text: &str) -> Option<String> {
    let (day, time) = text.split_once('T').unwrap_or((text, "00:00"));
    let (clock, rest) = time.strip_suffix('Z').unwrap_or(time).split_at_checked(5)?;
    let only_zeros = |digits: &str| !digits.is_empty() && digits.bytes().all(|sign| sign == b'0');
    let is_exact = match rest.strip_prefix(":00") {
        Some(rest) => rest.is_empty() || rest.strip_prefix('.').is_some_and(only_zeros),
        None => rest.is_empty(),
    };
    let is_day = is_exact && has_shape(day, "0000-00-00") && has_shape(clock, "00:00");
    is_day.then(|| match clock {
        "00:00" => day.to_owned(),
        _ => format!("{day} {clock}"),
    })
}

/// `shape`: 0 stands for any digit.
fn has_shape(text: &str, shape: &str) -> bool {
    text.len() == shape.len()
        && text.bytes().zip(shape.bytes()).all(|(sign, shape)| {
            if shape == b'0' {
                sign.is_ascii_digit()
            } else {
                sign == shape
            }
        })
}

pub(crate) fn percent_text(value: f64) -> String {
    Fifteen::of(value).times_100().text(0) + "%"
}

/// `SPEC.md` 4.1: an answer never jumps over a question. What we would suggest is given to the rules once more, as if it had
/// been typed. When they ask, we follow their suggestion, and when they have none, we have none either.
fn follow(first: Decision, old: Option<&str>, typed: impl Fn(&str) -> Decision) -> Decision {
    let Some(suggested) = lead_of(&first).map(str::to_owned) else {
        return first;
    };
    let Decision::Ask {
        kind,
        new,
        form,
        lead,
    } = first
    else {
        return first;
    };
    let ask = |form, lead| Decision::Ask {
        kind,
        new: new.clone(),
        form,
        lead,
    };
    let mut text = suggested.clone();
    for _ in 0..4 {
        let next = if old == Some(text.as_str()) {
            text.clone()
        } else {
            match typed(&text) {
                Decision::Write(next) => next,
                then => match (lead_of(&then), &then) {
                    (Some(next), _) => next.to_owned(),
                    // RTL mark + 46380: without the mark it could be a day. Offered, but not suggested
                    (
                        None,
                        Decision::Ask {
                            kind: Kind::Word,
                            form: Some(tidy),
                            ..
                        },
                    ) if lead == Choice::Form => {
                        return ask(Some(tidy.clone()), Choice::Keep);
                    }
                    _ if lead == Choice::Form => return ask(Some(text), Choice::Keep),
                    _ => return ask(form, Choice::Keep),
                },
            }
        };
        if next == text {
            return match lead {
                Choice::Form => ask(Some(text), lead),
                _ if text == suggested => ask(form, lead),
                _ => ask(form, Choice::Keep), // `new` is always the plain value of the workbook
            };
        }
        text = next;
    }
    ask(form, Choice::Keep)
}

/// The text behind the lead. `None`: written at once, or nothing but the old text is suggested.
fn lead_of(decision: &Decision) -> Option<&str> {
    match decision {
        Decision::Ask {
            new,
            lead: Choice::New,
            ..
        } => new.as_deref(),
        Decision::Ask {
            form,
            lead: Choice::Form,
            ..
        } => form.as_deref(),
        _ => None,
    }
}
/// The answers of a question with the text that each of them writes, and whether the first one is suggested. `sure`: this is
/// certainly the old row. A twin is sure by itself, because the old text is the same number.
pub fn options_of(
    decision: &Decision,
    old: Option<&str>,
    sure: bool,
) -> (Vec<(Choice, String)>, bool) {
    let Decision::Ask {
        kind,
        new,
        form,
        lead,
    } = decision
    else {
        return (vec![], false);
    };
    let keep = old.filter(|_| sure || *kind == Kind::Twin);
    let mut options: Vec<(Choice, String)> = vec![];
    for choice in [*lead, Choice::Keep, Choice::New, Choice::Form] {
        let text = match choice {
            Choice::Keep => keep,
            Choice::New => new.as_deref().filter(|new| Some(*new) != keep),
            _ => form.as_deref().filter(|form| Some(*form) != keep),
        };
        if let Some(text) = text
            && options.iter().all(|(_, other)| other != text)
        {
            options.push((choice, text.to_owned()));
        }
    }
    let mut is_suggested = options
        .first()
        .is_some_and(|(first, _)| *first == Choice::Keep || first == lead);
    if keep.is_none() && options.iter().all(|(_, text)| !text.is_empty()) {
        options.push((Choice::Empty, String::new()));
        // an error in a new row: there is nothing else to write
        is_suggested |= old.is_none() && options.len() == 1;
    }
    (options, is_suggested)
}

/// How many cells must be deleted or inserted to make the one list into the other? `None`: more than `most`.
pub fn steps<T: PartialEq>(old: &[T], now: &[T], most: usize) -> Option<usize> {
    // `reach[way]`: how far the old list is used up, when `way - middle` more cells were deleted than inserted
    let middle = most + 1;
    let mut reach = vec![0; 2 * middle + 1];
    for count in 0..=most {
        for way in (middle - count..=middle + count).step_by(2) {
            let (inserted, deleted) = (reach[way + 1], reach[way - 1] + 1);
            let is_first = way == middle - count;
            let is_last = way == middle + count;
            let mut at = if is_first || !is_last && deleted <= inserted {
                inserted
            } else {
                deleted
            };
            while let (Some(old), Some(now)) = (old.get(at), now.get(at + middle - way))
                && old == now
            {
                at += 1;
            }
            reach[way] = at;
            if at >= old.len() && at + middle - way >= now.len() {
                return Some(count);
            }
        }
    }
    None
}

/// How many columns to the left the cells of a row moved because one of them was deleted. Below 0: to the right, one was inserted.
/// 0: nothing moved.
pub fn moved_by(old: &[Key], now: &[Key]) -> i32 {
    let mut changed = (0..old.len()).filter(|at| old.get(*at) != now.get(*at));
    let (Some(first), Some(_), Some(_)) = (changed.next(), changed.next(), changed.next()) else {
        return 0;
    };
    let is_moved = |far: &i32| {
        let by = far.unsigned_abs() as usize;
        let (from, to) = if *far > 0 {
            (first + by, first)
        } else {
            (first, first + by)
        };
        let behind = old.iter().skip(from).zip(now.iter().enumerate().skip(to));
        let is_filled = |(at, key): (usize, &Key)| *key != Key::Empty && old.get(at) != Some(key);
        behind.clone().all(|(old, (_, now))| old == now)
            && behind.filter(|(_, now)| is_filled(*now)).count() >= 2
    };
    [1, 2, 3, -1, -2, -3]
        .into_iter()
        .find(is_moved)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(kind: Kind, new: &str, form: Option<&str>, lead: Choice) -> Decision {
        super::ask(kind, new.into(), form.map(Into::into), lead)
    }

    /// A column of prices, very small: what the real rules say about these texts.
    fn prices(text: &str) -> Decision {
        match text {
            "46380.00" => ask(Kind::MaybeDate, text, None, Choice::Keep),
            "12,75" => ask(Kind::Word, text, Some("12.75"), Choice::Keep),
            "\u{661}\u{662}.\u{665}" => ask(Kind::Digits, text, Some("12.50"), Choice::Form),
            "13.505" => ask(Kind::Decimals, text, Some("13.51"), Choice::New),
            _ => Decision::Write(text.into()),
        }
    }

    #[test]
    fn an_answer_never_jumps_over_a_question() {
        let hidden = |form| ask(Kind::Hidden, "raw", Some(form), Choice::Form);
        let kept = |form| ask(Kind::Hidden, "raw", Some(form), Choice::Keep);
        let old = Some("5.00");
        assert_eq!(follow(hidden("12.75"), old, prices), hidden("12.75"));
        assert_eq!(follow(hidden("46380.00"), old, prices), kept("46380.00"));
        assert_eq!(follow(hidden("12,75"), old, prices), kept("12.75"));
        // two steps in one: the sign goes, and then the digits become 0 to 9
        assert_eq!(
            follow(hidden("\u{661}\u{662}.\u{665}"), old, prices),
            hidden("12.50")
        );
        // asked again with the same suggestion: the person has seen it already
        assert_eq!(follow(hidden("13.505"), old, prices), hidden("13.505"));
        assert_eq!(
            follow(hidden("46380.00"), Some("46380.00"), prices),
            hidden("46380.00")
        );
        let date = |lead| ask(Kind::Date, "46380.00", Some("2026-12-24"), lead);
        assert_eq!(follow(date(Choice::New), old, prices), date(Choice::Keep));
        assert_eq!(follow(date(Choice::Keep), old, prices), date(Choice::Keep));
    }

    #[test]
    fn it_always_ends() {
        let longer = |text: &str| ask(Kind::Zeros, text, Some(&format!("0{text}")), Choice::Form);
        assert_eq!(
            follow(longer("7"), None, longer),
            ask(Kind::Zeros, "7", Some("07"), Choice::Keep)
        );
    }
}
