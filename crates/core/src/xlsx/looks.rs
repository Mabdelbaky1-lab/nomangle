//! What the number form of a cell shows. Chapter 6 of `docs/core.md`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// The number itself, or a text.
    Plain,
    Date,
    Percent,
    /// Zeros in front: `00000`.
    Pad,
    /// Something else than the number: `1.00E+05`, `5 kg`, nothing at all.
    Other,
    /// A text that was typed with an apostrophe in front. Excel took this sign away.
    Mark,
}

/// Signs that change nothing about the number: plus, minus, brackets, spaces and currencies.
const BESIDE: &str = "-+() $£¥€\u{20c0}\u{20c1}\u{fdfc}";

/// `#,##0.00` is plain with 2 places, `00000` a pad with 5. Only the part for positive numbers counts.
pub fn look_of(form: &str) -> (Look, Option<usize>) {
    let form = without_fillers(form.split(';').next().unwrap_or_default());
    let (form, literal) = without_literals(&form);
    let lower = form.to_ascii_lowercase();
    let general = lower.contains("general");
    if lower.trim() == "general" && literal.is_empty() {
        return (Look::Plain, None);
    }
    if general || lower.contains(['d', 'm', 'y', 'h', 's', 'b', '[']) {
        let other = general || lower.contains(['<', '>', '=']);
        return (if other { Look::Other } else { Look::Date }, None);
    }
    if form.contains('%') {
        return (Look::Percent, None);
    }
    if form.trim() == "@" && literal.is_empty() {
        return (Look::Plain, None);
    }
    if literal.contains(|sign| !BESIDE.contains(sign)) {
        return (Look::Other, None);
    }
    let digits = form.replace(|sign| BESIDE.contains(sign), "");
    if digits.len() > 1 && digits.bytes().all(|sign| sign == b'0') {
        return (Look::Pad, Some(digits.len()));
    }
    match plain_places(&digits) {
        Some(places) => (Look::Plain, Some(places)),
        None => (Look::Other, None),
    }
}

/// The forms that stand in a file only as a number. The dates from 27 on belong to East Asian and Thai versions of Excel.
pub fn built_in(form: usize) -> (Look, Option<usize>) {
    match form {
        0 | 49 => (Look::Plain, None),
        1 | 3 | 5 | 6 | 37 | 38 | 41 | 42 => (Look::Plain, Some(0)),
        2 | 4 | 7 | 8 | 39 | 40 | 43 | 44 => (Look::Plain, Some(2)),
        9 | 10 => (Look::Percent, None),
        14..=22 | 27..=36 | 45..=47 | 50..=58 | 71..=81 => (Look::Date, None),
        _ => (Look::Other, None),
    }
}

/// Without colours, `[$...]`, `_x` (a space as wide as x) and `*x` (as many x as there is room).
fn without_fillers(form: &str) -> String {
    let mut out = String::with_capacity(form.len());
    let mut rest = form;
    while let Some(first) = rest.chars().next() {
        let filler = match first {
            '[' => rest
                .find(']')
                .map(|end| &rest[..=end])
                .filter(|part| is_colour_or_currency(part)),
            '_' | '*' => rest
                .chars()
                .nth(1)
                .filter(|sign| *sign != '\n')
                .map(|sign| &rest[..1 + sign.len_utf8()]),
            _ => None,
        };
        match filler {
            Some(part) => rest = &rest[part.len()..],
            None => {
                out.push(first);
                rest = &rest[first.len_utf8()..];
            }
        }
    }
    out
}

fn is_colour_or_currency(part: &str) -> bool {
    let inside = part[1..part.len() - 1].to_ascii_lowercase();
    let numbered = inside
        .strip_prefix("color")
        .map(|rest| rest.strip_prefix(' ').unwrap_or(rest));
    inside.starts_with('$')
        || matches!(
            inside.as_str(),
            "black" | "blue" | "cyan" | "green" | "magenta" | "red" | "white" | "yellow"
        )
        || numbered.is_some_and(|digits| {
            !digits.is_empty() && digits.bytes().all(|sign| sign.is_ascii_digit())
        })
}

/// The form without the texts in it, and these texts: `0 "days"` and `0\ \d`.
fn without_literals(form: &str) -> (String, String) {
    let (mut out, mut literal) = (String::new(), String::new());
    let mut rest = form;
    while let Some(first) = rest.chars().next() {
        let behind = &rest[first.len_utf8()..];
        rest = match (first, behind.find('"'), behind.chars().next()) {
            ('"', Some(end), _) => {
                literal.push_str(&behind[..end]);
                &behind[end + 1..]
            }
            ('\\', _, Some(sign)) => {
                literal.push(sign);
                &behind[sign.len_utf8()..]
            }
            _ => {
                out.push(first);
                behind
            }
        };
    }
    (out, literal)
}

/// `0`, `#`, `##0`, `#,##0`, `#,###` and `#,#`, each also with a point and digits behind it: their count.
fn plain_places(form: &str) -> Option<usize> {
    let (whole, rest) = match form.split_once('.') {
        Some((_, "")) => return None,
        Some((whole, rest)) => (whole, rest),
        None => (form, ""),
    };
    let signs = whole.trim_start_matches('#');
    let is_whole = matches!(whole, "#,##0" | "#,###" | "#,#")
        || signs == "0"
        || signs.is_empty() && !whole.is_empty();
    (is_whole && rest.bytes().all(|sign| matches!(sign, b'0' | b'#'))).then_some(rest.len())
}
