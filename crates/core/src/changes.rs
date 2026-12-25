//! The list of changes. Chapter 11 of `docs/core.md`.

use crate::*;

pub struct Named {
    pub name: Option<String>,
    pub called: Option<String>,
} // 100002, Example Two
pub enum Step {
    Percent(String, usize),
    Amount(String, usize),
} // "10", 4998 cells
pub struct ColumnSummary {
    pub column: usize,
    pub count: usize,
    pub look: Vec<(LookAt, usize)>,
    pub filled: usize,
    pub emptied: usize,
    pub up: usize,
    pub down: usize,
    pub step: Option<Step>,
    pub same: Vec<(String, String, usize)>,
    pub part: Option<(String, String, usize)>,
    pub examples: Vec<(Named, Change)>,
}
pub enum Listed {
    Each(Vec<(Named, Change)>),
    Columns(Vec<ColumnSummary>),
} // up to 30 cells, or more
pub struct Counts {
    pub cells: usize,
    pub added: usize,
    pub removed: usize,
    pub moved: usize,
    pub columns: usize,
    pub unclear: usize,
    pub waiting: usize,
}
pub struct Groups {
    pub counts: Counts,
    pub key: Option<usize>,
    pub called: Option<usize>,
    pub first: Listed,
    pub rest: Listed,
}

pub fn name_column(rows: &[Vec<String>]) -> Option<usize> {
    todo!()
}
pub fn groups(review: &Review, outcome: &Outcome, disk: &[Standing]) -> Groups {
    todo!()
} // questions and waiting: from the Outcome

/// A sign that nobody sees: a control sign, a mark for the direction, a space without a width.
pub fn is_hidden(c: char) -> bool {
    matches!(c, '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}' | '\u{ad}' | '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// What nobody would see is made visible: `·` for a space at an end, `⏎` for a line break, `→` for a tab, `<U+200F>` for a hidden sign.
pub fn visible(text: &str) -> String {
    const WIDE: [char; 3] = ['\u{a0}', '\u{2007}', '\u{202f}']; // they look like a space and are none
    let text = text.replace("\r\n", "\n");
    let behind = text.trim_start_matches(' ');
    let inner = behind.trim_end_matches(' ');
    let (before, after) = (text.len() - behind.len(), behind.len() - inner.len());
    let first = match before {
        0 => inner.len() - inner.trim_start_matches(WIDE).len(),
        _ => 0,
    };
    let last = match after {
        0 => inner.trim_end_matches(WIDE).len(),
        _ => inner.len(),
    };
    let mut out = "·".repeat(before);
    for (at, c) in inner.char_indices() {
        match c {
            '\n' => out.push('⏎'),
            '\t' => out.push('→'),
            c if is_hidden(c) || at < first || at >= last => {
                out.push_str(&format!("<U+{:04X}>", u32::from(c)));
            }
            c => out.push(c),
        }
    }
    out + &"·".repeat(after)
}

/// At most 60 characters. The window keeps the whole text for the one who rests the mouse on it.
pub fn short(text: &str) -> String {
    match text.chars().nth(60) {
        None => text.to_owned(),
        Some(_) => text.chars().take(57).chain("...".chars()).collect(),
    }
}

/// The old and the new value as they stand beside each other. When both begin with the same 57 characters, they are cut in front instead, 20 characters
/// before the first difference: nobody may look at two equal texts and wonder what has changed.
pub fn short_pair(old: &str, new: &str) -> [String; 2] {
    let both = [visible(old), visible(new)];
    let shown = [short(&both[0]), short(&both[1])];
    if shown[0] != shown[1] || both[0] == both[1] {
        return shown;
    }
    let pairs = both[0].chars().zip(both[1].chars());
    let same = pairs.take_while(|(one, other)| one == other).count();
    both.map(|text| {
        let rest: String = text.chars().skip(same.saturating_sub(20)).collect();
        short(&format!("...{rest}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_nobody_sees_is_visible() {
        for (text, shown) in [
            ("13.50", "13.50"),
            (" 13.50  ", "·13.50··"),
            ("   ", "···"),
            ("two\r\nlines\nand a\ttab", "two⏎lines⏎and a→tab"),
            ("\u{200f}قهوة", "<U+200F>قهوة"),
            ("12\u{a0}", "12<U+00A0>"),
            ("1\u{a0}250", "1\u{a0}250"),
            ("\u{a0}\u{a0}x \u{a0}y", "<U+00A0><U+00A0>x \u{a0}y"),
            ("", ""),
        ] {
            assert_eq!(visible(text), shown);
        }
    }

    #[test]
    fn a_long_text_shows_what_has_changed() {
        let old = "Soft cotton towel, 500 g for each square metre, washable at 60 degrees, white with blue stripes";
        let new = old.replace("blue", "green");
        assert_eq!(
            short_pair(old, &new),
            [
                "...degrees, white with blue stripes",
                "...degrees, white with green stripes"
            ]
        );
        assert_eq!(
            short_pair(old, "a towel"),
            [
                "Soft cotton towel, 500 g for each square metre, washable ...",
                "a towel"
            ]
        );
        let longer = format!("{old} "); // only a space at the end
        assert_eq!(
            short_pair(old, &longer),
            ["...te with blue stripes", "...te with blue stripes·"]
        );
        assert_eq!(short(&"x".repeat(60)).len(), 60);
        assert_eq!(short(&"ق".repeat(61)).chars().count(), 60);
    }
}
