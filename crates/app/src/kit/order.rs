//! Two values side by side. The flow puts a frame around every value (`nomangle_flow::texts::isolated`), and one value is safe in it. But when nothing except
//! signs without a direction stands between two frames, Windows takes both for one piece that runs in the direction of the values. Then an Arabic
//! `13.50 ← 14.00` says that 14.00 has become 13.50, and a list of old and new values has them below the wrong titles.

use std::borrow::Cow;

use nomangle_flow::world::Lang;

/// The end of a frame.
const END: &str = "\u{202c}";

/// The same sentence with a sign behind every value that runs as the sentence does. Nobody sees it, and it keeps what stands behind the value there.
pub fn in_order(text: &str, lang: Lang) -> Cow<'_, str> {
    let mark = match lang {
        Lang::En => "\u{200e}",
        Lang::Ar => "\u{200f}",
    };
    match text.contains(END) {
        true => text.replace(END, &[END, mark].concat()).into(),
        false => text.into(),
    }
}

#[cfg(test)]
mod tests {
    use nomangle_flow::texts::{Words, isolated};

    use super::*;

    /// Is there a value that has only signs without a direction between itself and the next one?
    fn two_melt_into_one(text: &str) -> bool {
        let behind_a_value = text.split(END).skip(1);
        let mut between =
            behind_a_value.filter_map(|rest| rest.split_once(['\u{202a}', '\u{202b}']));
        let has_a_direction =
            |sign: char| sign.is_alphabetic() || matches!(sign, '\u{200e}' | '\u{200f}');
        between.any(|(between, _)| !between.contains(has_a_direction))
    }

    #[test]
    fn an_old_and_a_new_value_stay_two_values() {
        for lang in Lang::ALL {
            for (old, new) in [("13.50", "14.00"), ("قهوة", "شاي")] {
                let values = [
                    ("old", &*isolated(old)),
                    ("new", &isolated(new)),
                    ("n", "298"),
                ];
                let line = Words(lang).t("changed.sum.same", &values);
                assert!(two_melt_into_one(&line), "this test cannot fail");
                assert!(!two_melt_into_one(&in_order(&line, lang)), "{line}");
            }
        }
    }

    #[test]
    fn the_sign_behind_a_value_runs_as_the_sentence_does() {
        let line = format!("{}: {}", isolated("14-5"), isolated("قهوة"));
        let (left, right) = (
            "\u{202a}\u{200e}14-5\u{202c}",
            "\u{202b}\u{200f}قهوة\u{202c}",
        );
        assert_eq!(
            in_order(&line, Lang::En),
            format!("{left}\u{200e}: {right}\u{200e}")
        );
        assert_eq!(
            in_order(&line, Lang::Ar),
            format!("{left}\u{200f}: {right}\u{200f}")
        );
    }

    #[test]
    fn a_text_without_a_value_stays_as_it_is() {
        for text in ["", "Write", "الصف 12"] {
            assert_eq!(in_order(text, Lang::Ar), text);
        }
    }
}
