//! The colours of the windows: once for light, once for dark. A person who has chosen high contrast in Windows gets the colours of that choice and none of these.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Light,
    Dark,
    Contrast,
}

/// 0xRRGGBB
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Colours {
    pub pane: u32,
    pub text: u32,
    pub head: u32,
    pub dim: u32,
    pub link: u32,
    pub accent: u32,
    pub foot: u32,
    pub foot_line: u32,
    pub list_line: u32,
    pub group: u32,
    pub group_line: u32,
    pub row: u32, // the selected one
    pub row_text: u32,
    pub answer_frame: u32, // of the answer that Enter takes
    pub answer_hot: u32,   // below the mouse
    pub answer_hot_text: u32,
    pub field: u32,
    pub code: u32,
    pub code_mark: u32,
    pub code_mark_text: u32,
}

pub const LIGHT: Colours = Colours {
    pane: 0xffffff,
    text: 0x000000,
    head: 0x003399,
    dim: 0x5c5c5c,
    link: 0x0066cc,
    accent: 0x0067c0,
    foot: 0xf0f0f0,
    foot_line: 0xdfdfdf,
    list_line: 0xe5e5e5,
    group: 0x003399,
    group_line: 0xc3cee3,
    row: 0xcce8ff,
    row_text: 0x000000,
    answer_frame: 0xb9b9b9,
    answer_hot: 0xe5f3ff,
    answer_hot_text: 0x000000,
    field: 0xffffff,
    code: 0xf5f5f5,
    code_mark: 0xffe3a3,
    code_mark_text: 0x000000,
};

pub const DARK: Colours = Colours {
    pane: 0x202020,
    text: 0xffffff,
    head: 0xffffff,
    dim: 0xb4b4b4,
    link: 0x7cc4ff,
    accent: 0x4cc2ff,
    foot: 0x2b2b2b,
    foot_line: 0x3a3a3a,
    list_line: 0x3c3c3c,
    group: 0xa9d3ff,
    group_line: 0x4a5663,
    row: 0x0d4a73,
    row_text: 0xffffff,
    answer_frame: 0x5a5a5a,
    answer_hot: 0x2d3a45,
    answer_hot_text: 0xffffff,
    field: 0x2b2b2b,
    code: 0x2b2b2b,
    code_mark: 0x6b5314,
    code_mark_text: 0xffffff,
};

impl Colours {
    /// The colour of a text in the list. With high contrast the selected row has one colour for all of them.
    pub fn in_a_row(&self, usual: u32, selected: bool) -> u32 {
        self.on(usual, selected.then_some(self.row_text))
    }

    /// The colour of a text in an answer.
    pub fn in_an_answer(&self, usual: u32, hot: bool) -> u32 {
        self.on(usual, hot.then_some(self.answer_hot_text))
    }

    /// `other`: the colour that belongs to another ground. It counts only when it is different from that of a usual text.
    fn on(&self, usual: u32, other: Option<u32>) -> u32 {
        other.filter(|other| *other != self.text).unwrap_or(usual)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How strong a text stands out: 1 is not at all, 21 is black on white. (WCAG 2, the usual measure for this.)
    fn contrast(one: u32, other: u32) -> f64 {
        let part = |colour: u32, shift: u32| {
            let value = f64::from(colour >> shift & 0xff) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        let light = |colour| {
            0.2126 * part(colour, 16) + 0.7152 * part(colour, 8) + 0.0722 * part(colour, 0)
        };
        let (one, other) = (light(one), light(other));
        (one.max(other) + 0.05) / (one.min(other) + 0.05)
    }

    #[test]
    fn every_text_can_be_read_on_its_ground() {
        assert!(contrast(0x000000, 0xffffff) > 20.9 && contrast(0x777777, 0xffffff) < 4.5);
        for all in [LIGHT, DARK] {
            for (what, text, ground) in [
                ("text", all.text, all.pane),
                ("headline", all.head, all.pane),
                ("quiet text", all.dim, all.pane),
                ("link", all.link, all.pane),
                ("text of the strip", all.text, all.foot),
                ("link of the strip", all.link, all.foot),
                ("group", all.group, all.pane),
                ("selected row", all.row_text, all.row),
                ("our word in a selected row", all.dim, all.row),
                ("group in a selected row", all.group, all.row),
                (
                    "answer below the mouse",
                    all.answer_hot_text,
                    all.answer_hot,
                ),
                ("first line of it", all.head, all.answer_hot),
                ("field", all.text, all.field),
                ("line of the file", all.text, all.code),
                ("number of a line", all.dim, all.code),
                ("mistake in the file", all.code_mark_text, all.code_mark),
            ] {
                let strong = contrast(text, ground);
                assert!(strong >= 4.5, "{what}: {strong:.2}");
            }
        }
    }

    #[test]
    fn a_selected_row_changes_its_letters_only_with_high_contrast() {
        assert_eq!(LIGHT.in_a_row(LIGHT.dim, true), LIGHT.dim);
        let strong = Colours {
            row_text: 0xffff00,
            ..LIGHT
        };
        assert_eq!(strong.in_a_row(strong.dim, true), 0xffff00);
        assert_eq!(strong.in_a_row(strong.dim, false), strong.dim);
    }
}
