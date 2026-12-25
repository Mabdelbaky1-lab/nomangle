//! Signs that nobody sees, and the digits of other scripts. Chapter 9 of `docs/core.md`.

use std::borrow::Cow;

use crate::is_hidden;

/// They look like a space and are none. Inside of a text they hold two words together, at its ends they are a mistake.
const WIDE: [char; 3] = ['\u{a0}', '\u{2007}', '\u{202f}'];

/// A mark for the direction that came along with a phone number, a space without a width, a control sign.
pub(crate) fn has_hidden(text: &str) -> bool {
    text.contains(is_hidden) || text.starts_with(WIDE) || text.ends_with(WIDE)
}

pub(crate) fn without_hidden(text: &str) -> Cow<'_, str> {
    if !has_hidden(text) {
        return text.into();
    }
    let inner = text.trim_start_matches(WIDE).trim_end_matches(WIDE);
    inner.replace(is_hidden, "").into()
}

/// The digit that an Arabic or Persian keyboard writes for 0 to 9.
fn western(sign: char) -> Option<char> {
    let digit = match sign {
        '\u{660}'..='\u{669}' => u32::from(sign) - 0x660,
        '\u{6f0}'..='\u{6f9}' => u32::from(sign) - 0x6f0,
        _ => return None,
    };
    char::from_digit(digit, 10)
}

pub(crate) fn has_eastern_digits(text: &str) -> bool {
    text.contains(|sign| western(sign).is_some())
}

/// ٫ is the decimal point of these digits, and ٬ stands between their thousands.
pub(crate) fn with_western_digits(text: &str) -> String {
    let sign = |sign| match sign {
        '\u{66b}' => '.',
        '\u{66c}' => ',',
        _ => western(sign).unwrap_or(sign),
    };
    text.chars().map(sign).collect()
}

pub(crate) fn without_spaces(text: &str) -> String {
    text.replace(char::is_whitespace, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_nobody_sees_goes() {
        for (text, clean) in [
            ("\u{200f}0501234567\u{202c}", "0501234567"),
            ("\u{a0}13.5\u{a0}\u{a0}", "13.5"),
            ("13\u{a0}500", "13\u{a0}500"),
            (" 13.5 ", " 13.5 "),
            ("\u{200f}\u{a0}x", "\u{a0}x"), // the rules look at every suggestion once more, so the second one goes too
            ("two\nlines\tand a tab", "two\nlines\tand a tab"),
            ("\u{feff}", ""),
        ] {
            assert_eq!(without_hidden(text), clean);
            assert_eq!(has_hidden(text), text != clean);
        }
    }

    #[test]
    fn eastern_digits_become_western_ones() {
        assert_eq!(
            with_western_digits("٠٥٠ ١٢٫٥ ۴۵۶ ١٬٢٥٠ x"),
            "050 12.5 456 1,250 x"
        );
        assert!(has_eastern_digits("x ۹") && !has_eastern_digits("x 9 ٫"));
    }
}
