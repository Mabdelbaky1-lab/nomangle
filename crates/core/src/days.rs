//! Days: how Excel counts them, and how people write them. Chapters 4 and 9 of `docs/core.md`.

use std::ops::RangeInclusive;

use crate::rounded;

/// 1950 to 2100, as Excel counts days. A whole number in here can be a day that somebody typed into a cell with a number form.
pub(crate) const LIKELY_DAYS: RangeInclusive<i64> = 18_264..=73_415;

const SECONDS: u64 = 86_400;

/// 46380.5 is `2026-12-24 12:00`, and 0.5 alone is `12:00`. `None` when no day has this number:
/// 60 is 29 February 1900 for Excel, a day that never was, so nothing before it is sure.
pub fn day_text(serial: f64) -> Option<String> {
    let seconds: u64 = rounded(serial * SECONDS as f64, 0).parse().ok()?;
    let (day, rest) = (seconds / SECONDS, seconds % SECONDS);
    match day {
        0 if rest > 0 => Some(clock_text(rest)),
        61..2_958_466 if rest == 0 => Some(date_text(day)),
        61..2_958_466 => Some(format!("{} {}", date_text(day), clock_text(rest))),
        _ => None,
    }
}

/// The same in a workbook that counts from another day. `shift`: the days between the two ways in which Excel counts.
/// A time alone has no day that could be counted from another year.
pub(crate) fn shifted_day_text(value: f64, shift: f64) -> Option<String> {
    day_text(if value >= 1.0 { value + shift } else { value })
}

fn clock_text(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match seconds {
        0 => format!("{hours:02}:{minutes:02}"),
        _ => format!("{hours:02}:{minutes:02}:{seconds:02}"),
    }
}

/// `day` counts from 30 December 1899.
fn date_text(day: u64) -> String {
    // counted from 1 March of the year 0, a leap day is the last day of its year, of its century and of its 400 years
    let day = day + 693_899;
    let (era, day) = (day / 146_097, day % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!("{:04}-{month:02}-{day:02}", era * 400 + year + next)
}

/// 2026-12-24: month 1 to 12, day 1 to 31.
pub(crate) fn is_iso_day(text: &str) -> bool {
    three_numbers(text).is_some_and(|(sign, parts)| {
        sign == '-' && parts.map(str::len) == [4, 2, 2] && is_month(parts[1]) && is_day(parts[2])
    })
}

/// 24.12.2026, 3/4/2026: two short numbers and a year, with the same sign between them.
pub(crate) fn is_written_day(text: &str) -> bool {
    written_day(text).is_some()
}

fn written_day(text: &str) -> Option<(char, [&str; 3])> {
    three_numbers(text).filter(|(_, parts)| matches!(parts.map(str::len), [1 | 2, 1 | 2, 4]))
}

/// 20261224, from 1900 to 2099.
fn is_compact_day(text: &str) -> bool {
    crate::forms::only_digits(text)
        && text.len() == 8
        && matches!(&text[..2], "19" | "20")
        && is_month(&text[4..6])
        && is_day(&text[6..])
}

/// How a column writes its days.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DayForm {
    /// 2026-12-24
    Iso,
    /// 20261224
    Compact,
    /// 24.12.2026, 12/24/2026 or 4-3-2026. `two`: always two digits for day and month.
    Written {
        day_first: bool,
        sign: char,
        two: bool,
    },
}

impl DayForm {
    /// The year of a day in this form.
    pub(crate) fn year(self, text: &str) -> Option<u16> {
        let digits = match self {
            DayForm::Iso => text.get(..4).filter(|_| is_iso_day(text)),
            DayForm::Compact => text.get(..4).filter(|_| is_compact_day(text)),
            DayForm::Written { .. } => written_day(text).map(|(_, [_, _, year])| year),
        };
        digits?.parse().ok()
    }

    /// Is the text a day in this form, and is there such a day? 2026-02-30 is a slip of the finger.
    pub(crate) fn has(self, text: &str) -> bool {
        match self {
            DayForm::Iso => {
                is_iso_day(text)
                    && three_numbers(text)
                        .is_some_and(|(_, [year, month, day])| is_real_day(year, month, day))
            }
            DayForm::Compact => is_compact_day(text),
            DayForm::Written {
                day_first,
                sign,
                two,
            } => written_day(text).is_some_and(|(other, [first, second, year])| {
                let (day, month) = in_order(first, second, day_first);
                let is_long = first.len() == 2 && second.len() == 2;
                other == sign && (is_long || !two) && is_real_day(year, month, day)
            }),
        }
    }

    /// 3.1.2027 or 2027-1-3, typed where the others are like 24.12.2026, becomes 03.01.2027. `None`: this is no day, or nobody
    /// can tell its day from its month.
    pub(crate) fn tidy(self, text: &str) -> Option<String> {
        let (sign, [first, second, third]) = three_numbers(text)?;
        let (year, month, day) = match ([first, second, third].map(str::len), self) {
            ([4, 1 | 2, 1 | 2], _) if sign == '-' => (first, second, third),
            ([1 | 2, 1 | 2, 4], DayForm::Written { day_first, .. }) => {
                let (day, month) = in_order(first, second, day_first);
                (third, month, day)
            }
            _ => return None,
        };
        is_real_day(year, month, day).then(|| self.write(&format!("{year}-{month:0>2}-{day:0>2}")))
    }

    /// 2026-12-24 as this column writes it. With a time it stays as it is.
    pub(crate) fn write(self, iso: &str) -> String {
        let day = three_numbers(iso).filter(|_| iso.len() == 10);
        match (self, day) {
            (DayForm::Compact, Some((_, day))) => day.concat(),
            (
                DayForm::Written {
                    day_first,
                    sign,
                    two,
                },
                Some((_, [year, month, day])),
            ) => {
                let tidy = |part| if two { part } else { without_zero(part) };
                let (first, second) = in_order(tidy(day), tidy(month), day_first);
                format!("{first}{sign}{second}{sign}{year}")
            }
            _ => iso.to_owned(),
        }
    }
}

/// Day and month of the first two numbers, and the other way round.
fn in_order<'a>(first: &'a str, second: &'a str, day_first: bool) -> (&'a str, &'a str) {
    if day_first {
        (first, second)
    } else {
        (second, first)
    }
}

fn without_zero(digits: &str) -> &str {
    digits.strip_prefix('0').unwrap_or(digits)
}

/// In the calendar. Before the year 1700 it is a day of the Hijri calendar, and there every month can have 30 days.
fn is_real_day(year: &str, month: &str, day: &str) -> bool {
    let (Ok(year), Ok(month), Ok(day)) = (year.parse::<u16>(), month.parse(), day.parse::<u8>())
    else {
        return false;
    };
    let is_leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1..=12 if year < 1700 => 30,
        2 => 28 + u8::from(is_leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return false,
    };
    (1..=days).contains(&day)
}

/// What the texts of a column say about its days.
#[derive(Default)]
pub(crate) struct Days {
    texts: usize,
    iso: Seen,
    compact: Seen,
    written: Seen,
    signs: Vec<char>,
    /// The highest first and second number. One above 12 is the day.
    highest: (u8, u8),
    short: bool,
}

/// How many days of one kind, their first and their last year.
#[derive(Default)]
struct Seen {
    count: usize,
    years: Option<(u16, u16)>,
}

impl Seen {
    fn take(&mut self, year: &str) {
        self.count += 1;
        if let Some(year) = year.parse().ok().filter(|year| *year > 0) {
            let (first, last) = self.years.unwrap_or((year, year));
            self.years = Some((first.min(year), last.max(year)));
        }
    }
}

impl Days {
    pub(crate) fn take(&mut self, text: &str) {
        self.texts += 1;
        if is_iso_day(text) {
            self.iso.take(&text[..4]);
        } else if is_compact_day(text) {
            self.compact.take(&text[..4]);
        } else if let Some((sign, [first, second, year])) = written_day(text) {
            self.written.take(year);
            if !self.signs.contains(&sign) {
                self.signs.push(sign);
            }
            let highest = |digits: &str, before: u8| digits.parse().unwrap_or(0).max(before);
            self.highest = (
                highest(first, self.highest.0),
                highest(second, self.highest.1),
            );
            self.short |= first.len() == 1 || second.len() == 1;
        }
    }

    /// The form of nine in ten texts ("unknown" may stand between them), with the first and the last year.
    pub(crate) fn form(&self) -> Option<(DayForm, Option<(u16, u16)>)> {
        let is_most = |seen: &Seen| self.texts > 0 && seen.count * 10 >= self.texts * 9;
        if is_most(&self.iso) {
            return Some((DayForm::Iso, self.iso.years));
        }
        if is_most(&self.compact) {
            return Some((DayForm::Compact, self.compact.years));
        }
        let (day_first, month_first) = (self.highest.0 > 12, self.highest.1 > 12);
        match self.signs[..] {
            // 03/04/2026 everywhere: nobody can tell day and month
            [sign] if is_most(&self.written) && day_first != month_first => {
                let two = !self.short;
                let form = DayForm::Written {
                    day_first,
                    sign,
                    two,
                };
                Some((form, self.written.years))
            }
            _ => None,
        }
    }
}

/// Three numbers with the same sign `-`, `.` or `/` between them.
fn three_numbers(text: &str) -> Option<(char, [&str; 3])> {
    let sign = text
        .chars()
        .find(|sign| !sign.is_ascii_digit())
        .filter(|sign| "/.-".contains(*sign))?;
    let mut parts = text.split(sign);
    let three = [parts.next()?, parts.next()?, parts.next()?];
    let are_numbers = three.iter().all(|part| crate::forms::only_digits(part));
    (are_numbers && parts.next().is_none()).then_some((sign, three))
}

fn is_month(digits: &str) -> bool {
    digits
        .parse()
        .is_ok_and(|month: u8| (1..=12).contains(&month))
}

fn is_day(digits: &str) -> bool {
    digits.parse().is_ok_and(|day: u8| (1..=31).contains(&day))
}
