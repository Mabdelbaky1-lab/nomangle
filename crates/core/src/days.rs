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
    three_numbers(text).is_some_and(|(_, parts)| matches!(parts.map(str::len), [1 | 2, 1 | 2, 4]))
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
