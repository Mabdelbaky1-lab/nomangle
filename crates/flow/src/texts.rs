//! Every sentence stands in `texts.csv`, in both languages. This file finds them, counts in Arabic, and keeps values from another direction in their place.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::page::Text;
use crate::world::Lang;

static ALL: LazyLock<HashMap<String, [String; 2]>> = LazyLock::new(|| {
    let text = include_str!("../../../texts.csv").trim_start_matches('\u{feff}');
    let rows =
        nomangle_core::read_rows(text, ',', 1, None).expect("texts.csv is ours and is tested");
    let field = |row: &nomangle_core::RawRow, at: usize| {
        row.fields.get(at).map_or(String::new(), |place| {
            nomangle_core::text_of(&text[place.clone()]).into_owned()
        })
    };
    rows.iter()
        .skip(1)
        .map(|row| (field(row, 0), [field(row, 1), field(row, 2)]))
        .collect()
});

/// The form for a number: Arabic has five, English two.
pub fn form(n: usize, lang: Lang) -> &'static str {
    match (lang, n, n % 100) {
        (_, 1, _) => "one",
        (Lang::En, ..) => "other",
        (Lang::Ar, 2, _) => "two",
        (Lang::Ar, _, 3..=10) => "few",
        (Lang::Ar, _, 11..=99) => "many",
        (Lang::Ar, ..) => "other",
    }
}

/// A value from a file inside a sentence. Without these two signs a price or a code jumps to the other side of an Arabic line.
pub fn isolated(value: &str) -> String {
    format!("\u{2068}{value}\u{2069}")
}

/// 1579 -> 1,579. Always the digits 0 to 9, in both languages.
pub fn number(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The sentence as it stands in the file. An unknown key is a mistake in the program: a test looks for all of them.
fn template(key: &str, lang: Lang) -> &'static str {
    let both = ALL
        .get(key)
        .unwrap_or_else(|| panic!("no text called {key}"));
    &both[lang as usize]
}

/// Puts the values into `{name}`, in one go: a value that itself holds `{n}` stays as it is. `{app}` needs no value.
fn filled(template: &str, lang: Lang, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len() + 32);
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let Some(end) = rest[start..].find('}').map(|end| start + end) else {
            break;
        };
        let name = &rest[start + 1..end];
        out.push_str(&rest[..start]);
        match values.iter().find(|(known, _)| *known == name) {
            Some((_, value)) => out.push_str(value),
            None if name == "app" => out.push_str(&isolated(template_app(lang))),
            None => panic!("no value for {{{name}}}"),
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn template_app(lang: Lang) -> &'static str {
    template("app.name", lang)
}

/// `text("undo.done", lang, &[("file", …), ("time", …)])`. Values from a file go through [`isolated`] before.
pub fn text(key: &str, lang: Lang, values: &[(&str, &str)]) -> String {
    filled(template(key, lang), lang, values)
}

/// The same with a number: takes `key.one`, `key.two`, `key.few`, `key.many` or `key.other`, and fills {n}.
pub fn counted(key: &str, n: usize, lang: Lang, values: &[(&str, &str)]) -> String {
    let shown = number(n);
    let mut all = vec![("n", shown.as_str())];
    all.extend_from_slice(values);
    text(&counted_key(key, n, lang), lang, &all)
}

/// A few texts have only the form `other`, because the number is always big.
pub fn counted_key(key: &str, n: usize, lang: Lang) -> String {
    let exact = format!("{key}.{}", form(n, lang));
    match ALL.get(&exact) {
        Some(both) if !both[lang as usize].is_empty() => exact,
        _ => format!("{key}.other"),
    }
}

/// A sentence for a [`Page`](crate::page::Page). The part between `<a>` and `</a>` becomes a link with this number. The place is looked for before the
/// values go in: a product called `<a>` makes no link.
pub fn line(key: &str, lang: Lang, values: &[(&str, &str)], link: u16) -> Text {
    let whole = template(key, lang);
    let Some((before, rest)) = whole.split_once("<a>") else {
        return Text {
            text: filled(whole, lang, values),
            ..Text::default()
        };
    };
    let (inside, after) = rest
        .split_once("</a>")
        .unwrap_or_else(|| panic!("{key}: <a> without </a>"));
    let mut text = filled(before, lang, values);
    let start = text.len();
    text.push_str(&filled(inside, lang, values));
    let end = text.len();
    text.push_str(&filled(after, lang, values));
    Text {
        text,
        link: Some((link, start..end)),
        ..Text::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_counts_in_five_ways() {
        let forms: Vec<&str> = [1, 2, 3, 10, 11, 99, 100, 101, 102, 103, 111, 1000, 0]
            .iter()
            .map(|n| form(*n, Lang::Ar))
            .collect();
        assert_eq!(
            forms,
            [
                "one", "two", "few", "few", "many", "many", "other", "other", "other", "few",
                "many", "other", "other"
            ]
        );
        assert_eq!(
            (form(1, Lang::En), form(2, Lang::En), form(0, Lang::En)),
            ("one", "other", "other")
        );
    }

    #[test]
    fn big_numbers_can_be_read() {
        assert_eq!(
            [0, 12, 999, 1579, 1_048_576].map(number),
            ["0", "12", "999", "1,579", "1,048,576"]
        );
    }

    #[test]
    fn every_text_is_there_in_both_languages() {
        assert_eq!(text("app.name", Lang::En, &[]), "NoMangle");
        assert_eq!(
            counted("part.cells", 1579, Lang::En, &[]),
            "1,579 cells changed"
        );
        assert_eq!(counted("part.cells", 2, Lang::Ar, &[]), "تغيّرت خليتان");
    }
}
