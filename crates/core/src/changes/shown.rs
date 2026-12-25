//! How a value stands in the list: what nobody would see is made visible, and what is too long is cut.

/// A sign that nobody sees: a control sign, a mark for the direction, a space without a width.
pub fn is_hidden(c: char) -> bool {
    matches!(c, '\0'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{7f}' | '\u{ad}' | '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
        | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// What nobody would see is made visible: `·` for a space at an end, `⏎` for a line break, `→` for a tab, `<U+200F>` for a
/// hidden sign.
pub fn visible(text: &str) -> String {
    const WIDE: [char; 3] = ['\u{a0}', '\u{2007}', '\u{202f}']; // they look like a space and are none
    const BREAKS: [char; 3] = ['\u{85}', '\u{2028}', '\u{2029}']; // other line breaks, and Excel shows nothing for them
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
            c if is_hidden(c) || BREAKS.contains(&c) || at < first || at >= last => {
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

/// The old and the new value as they stand beside each other. When both begin with the same 57 characters, they are cut in
/// front instead, 20 characters before the first difference: nobody may look at two equal texts and wonder what has changed.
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
    fn a_hidden_sign_is_one_that_nobody_sees() {
        let hidden = "\0\u{8}\u{b}\u{1f}\u{7f}\u{ad}\u{61c}\u{200b}\u{200e}\u{200f}\u{202a}\u{202e}\u{2060}\u{2069}\u{feff}";
        assert_eq!(hidden.chars().find(|c| !is_hidden(*c)), None);
        // the neighbours of these are seen, or change how the letters beside them look
        let seen = "\t\n ~\u{ac}\u{ae}\u{61b}\u{61d}\u{200a}\u{200c}\u{200d}\u{2010}\u{2027}\u{202f}\u{205f}\u{206a}\u{fefe}";
        assert_eq!(seen.chars().find(|c| is_hidden(*c)), None);
    }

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
            ("one\u{2028}two\u{85}", "one<U+2028>two<U+0085>"),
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
        assert_eq!(
            short_pair(old, old),
            [
                "Soft cotton towel, 500 g for each square metre, washable ...",
                "Soft cotton towel, 500 g for each square metre, washable ..."
            ]
        );
        assert_eq!(short(&"ق".repeat(60)), "ق".repeat(60));
        assert_eq!(short(&"ق".repeat(61)), "ق".repeat(57) + "...");
    }
}
