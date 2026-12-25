//! Numbers as people write them: 12,50 and 1.120,00, 1,234.50, (13.00), 5 %. Chapter 9 of `docs/core.md`.

use crate::forms::only_digits;
use crate::number::Fifteen;
use crate::signs::{with_western_digits, without_hidden, without_spaces};

/// 1,234,567 without its minus and its decimals.
fn is_grouped(text: &str, sign: char) -> bool {
    let mut groups = text.split(sign);
    let first = groups.next().unwrap_or_default();
    only_digits(first) && first.len() <= 3 && {
        let mut groups = groups.peekable();
        groups.peek().is_some() && groups.all(|group| only_digits(group) && group.len() == 3)
    }
}

/// The count of decimals in 12,50 or 1.120,00.
pub(crate) fn comma_places(text: &str) -> Option<usize> {
    let (whole, rest) = text.strip_prefix('-').unwrap_or(text).split_once(',')?;
    ((only_digits(whole) || is_grouped(whole, '.')) && only_digits(rest)).then_some(rest.len())
}

/// The count of decimals in 1,234 or 1,234.50.
pub(crate) fn grouped_places(text: &str) -> Option<usize> {
    let text = text.strip_prefix('-').unwrap_or(text);
    let (whole, rest) = match text.split_once('.') {
        Some((whole, rest)) if only_digits(rest) => (whole, rest),
        Some(_) => return None,
        None => (text, ""),
    };
    is_grouped(whole, ',').then_some(rest.len())
}

/// 3950.50 becomes 3,950.50.
pub(crate) fn in_groups(number: &str) -> String {
    let (sign, number) = match number.strip_prefix('-') {
        Some(number) => ("-", number),
        None => ("", number),
    };
    let (whole, rest) = number.split_at(number.find('.').unwrap_or(number.len()));
    let mut out = String::from(sign);
    for (place, digit) in whole.char_indices() {
        if place > 0 && (whole.len() - place).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out + rest
}

/// (13.00): below zero, as accountants write it.
pub(crate) fn is_in_brackets(text: &str) -> bool {
    let inside = text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'));
    inside.is_some_and(|inside| {
        inside.starts_with(|sign: char| sign.is_ascii_digit())
            && inside
                .bytes()
                .all(|sign| sign.is_ascii_digit() || sign == b'.' || sign == b',')
    })
}

/// -13,5: digits with one sign between them.
pub(crate) fn halves(text: &str, sign: char) -> Option<(&str, &str)> {
    let halves = text.strip_prefix('-').unwrap_or(text).split_once(sign)?;
    (only_digits(halves.0) && only_digits(halves.1)).then_some(halves)
}

/// The value of 13.5, +5, .5, 1E5.
pub(crate) fn float(text: &str) -> Option<f64> {
    let plain = text.strip_prefix(['+', '-']).unwrap_or(text);
    let (digits, power) = plain.split_once(['e', 'E']).unwrap_or((plain, "0"));
    let (whole, rest) = digits.split_once('.').unwrap_or((digits, "0"));
    let is_digits = |part: &str| part.bytes().all(|sign| sign.is_ascii_digit());
    let is_number = only_digits(whole) && is_digits(rest) || whole.is_empty() && only_digits(rest);
    let is_power = only_digits(power.strip_prefix(['+', '-']).unwrap_or(power));
    text.parse()
        .ok()
        .filter(|value: &f64| is_number && is_power && value.is_finite())
}

/// Every number that a spreadsheet could make of this text, generously: 007, 1E5, +5, (5), $5, 5 %, Arabic digits, and 1,250 is
/// 1250 or 1.25. Only good to find a number that lost its form, never to write one.
pub(crate) fn loose_numbers(text: &str) -> Vec<Fifteen> {
    const CURRENCIES: [char; 7] = ['$', '£', '¥', '€', '\u{20c0}', '\u{20c1}', '\u{fdfc}'];
    let text = without_spaces(&without_hidden(text)).replace(CURRENCIES, "");
    let text = with_western_digits(&text);
    let text = text.strip_prefix('\'').unwrap_or(&text);
    let text = match text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
    {
        Some(inside) => format!("-{inside}"),
        None => text.to_owned(),
    };
    let mut found = Vec::with_capacity(2);
    for (thousands, point) in [(',', '.'), ('.', ',')] {
        let number = text.replace(thousands, "").replace(point, ".");
        let value = match number.strip_suffix('%') {
            Some(percent) => float(percent).map(|value| value / 100.0),
            None => float(&number),
        };
        if let Some(value) = value
            .map(Fifteen::of)
            .filter(|value| !found.contains(value))
        {
            found.push(value);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_with_a_comma_or_with_groups() {
        let places = |text| (comma_places(text), grouped_places(text));
        assert_eq!(places("12,50"), (Some(2), None));
        assert_eq!(places("-1.120,00"), (Some(2), None));
        assert_eq!(places("1.12,00"), (None, None));
        assert_eq!(places("1,234"), (Some(3), Some(0)));
        assert_eq!(places("1,234,567.5"), (None, Some(1)));
        assert_eq!(places("1234,567.5"), (None, None));
        assert_eq!(places("12,"), (None, None));
        assert_eq!(places(",5"), (None, None));
    }

    #[test]
    fn groups_of_three() {
        for (number, groups) in [
            ("950", "950"),
            ("3950.50", "3,950.50"),
            ("-1234567", "-1,234,567"),
            ("-100", "-100"),
        ] {
            assert_eq!(in_groups(number), groups);
        }
    }

    #[test]
    fn what_a_text_could_be() {
        let numbers = |text| -> Vec<String> {
            loose_numbers(text)
                .iter()
                .map(|number| number.text(0))
                .collect()
        };
        assert_eq!(numbers("007"), ["7"]);
        assert_eq!(numbers("1,250"), ["1250", "1.25"]);
        assert_eq!(numbers("$ (5.50)"), ["-5.5", "-550"]);
        assert_eq!(numbers("5 %"), ["0.05"]);
        assert_eq!(numbers("'٠٥٠"), ["50"]);
        assert_eq!(numbers("1E5"), ["100000"]);
        for text in ["", "-", "x", "1E999", "inf", "nan", "1_000", "5e", "%"] {
            assert_eq!(loose_numbers(text), [], "{text}");
        }
    }
}
