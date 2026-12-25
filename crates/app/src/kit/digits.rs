//! Some PCs draw 123 with other digits, always or behind an Arabic word. In a window that promises "this stands in your file" that is a wrong picture.

/// Nobody sees this sign, and it lets the digits behind it stay what they are until the end of the line.
const KEEP: char = '\u{206f}';

/// So many digits fit into every line. Windows may break a longer number over two lines, and it begins anew in each.
const FIT_INTO_A_LINE: usize = 40;

/// The sign in front of every number, because nobody knows where Windows will break a text. It never stands inside of `14-5` or `1,312`: a screen reader has to
/// find whole numbers there, and so do the rules for texts that run from the right.
pub fn kept(text: &str) -> String {
    let mut kept = String::with_capacity(text.len() + 2 * KEEP.len_utf8());
    let mut before = 0; // how long the number is that began in front of this letter
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let is_digit = letter.is_ascii_digit();
        if is_digit && (before == 0 || before >= FIT_INTO_A_LINE) {
            kept.push(KEEP);
        }
        let joins = before > 0
            && matches!(letter, ',' | '.' | '-' | ':' | '/')
            && letters.peek().is_some_and(char::is_ascii_digit);
        before = if is_digit || joins { before + 1 } else { 0 };
        kept.push(letter);
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a letter that can be seen.
    fn seen(text: &str) -> String {
        kept(text).replace(KEEP, "^")
    }

    #[test]
    fn every_number_has_its_sign_and_no_number_is_cut_in_two() {
        for (text, must) in [
            ("", ""),
            ("Write", "Write"),
            ("3 cells in 1,312,540 rows", "^3 cells in ^1,312,540 rows"),
            ("14-5, 14:05. 2026-12-25", "^14-5, ^14:05. ^2026-12-25"),
            ("-0.50 .5 5- 1..2", "-^0.50 .^5 ^5- ^1..^2"),
            ("list (2).csv", "list (^2).csv"),
            ("الصف 12، 7.5%", "الصف ^12، ^7.5%"),
            ("٣ أسطر", "٣ أسطر"),
        ] {
            assert_eq!(seen(text), must);
        }
    }

    #[test]
    fn a_number_that_is_longer_than_a_line_is_kept_in_the_second_one_too() {
        let digits = "7".repeat(FIT_INTO_A_LINE + 20);
        let line = seen(&digits);
        assert_eq!(line.matches('^').count(), 1 + 20);
        assert!(line.ends_with("^7^7^7"));
    }

    #[test]
    fn nothing_but_the_sign_is_new() {
        let text = "1,2.3-4:5/6 R&D <a>x</a> {7}\n8";
        assert_eq!(kept(text).replace(KEEP, ""), text);
    }
}
