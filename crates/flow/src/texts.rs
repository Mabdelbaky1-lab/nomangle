//! Every sentence stands in `texts.csv`, in both languages. This file finds them, counts in Arabic, and keeps values from another direction in their place.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::page::Text;
use crate::world::{Lang, Moment};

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

/// How a value begins that runs from left to right, or from right to left. The first sign opens a frame around it: without that `14-5` reads 5-14 in an
/// Arabic line. The second sign holds what comes first in its place: without that Windows turns `-0.50` into 0.50- there.
const FROM_THE_LEFT: &str = "\u{202a}\u{200e}";
const FROM_THE_RIGHT: &str = "\u{202b}\u{200f}";
const END: &str = "\u{202c}";

/// A value inside a sentence, or alone in a window that runs from right to left.
///
/// What nobody would see is made visible first: so no value can close its frame, and no name of a file can turn itself around.
/// These are the old signs, because Windows draws the newer U+2068 and U+2069 as boxes. They are for the eye only: never in a CSV, a name or a copied list.
pub fn isolated(value: &str) -> String {
    let shown = nomangle_core::visible(value);
    let begin = match runs_from_the_right(&shown) {
        true => FROM_THE_RIGHT,
        false => FROM_THE_LEFT,
    };
    format!("{begin}{shown}{END}")
}

/// A value from the file inside a sentence: as in the list, a long one is cut after 60 characters.
pub fn shown(value: &str) -> String {
    isolated(&nomangle_core::short(&nomangle_core::visible(value)))
}

/// Behind every value of a sentence stands a sign that runs as the sentence does. Often there is only an arrow or a comma between two values: then Windows takes
/// both for one piece, and an Arabic `13.50 ← 14.00` says that 14.00 has become 13.50.
fn end_in(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "\u{202c}\u{200e}",
        Lang::Ar => "\u{202c}\u{200f}",
    }
}

/// A sentence can hold others that have the signs already. Behind each value stands one all the same.
fn in_order(sentence: String, lang: Lang) -> String {
    match sentence.contains(END) {
        true => {
            let end = end_in(lang);
            sentence.replace(end, END).replace(END, end)
        }
        false => sentence,
    }
}

/// A sentence without the signs around its values: for a cell of a list, for what is copied, and for an English line in a terminal. In a value nothing is lost,
/// because a sign that came with it was made visible.
pub fn unframed(sentence: &str) -> String {
    let ends = Lang::ALL.map(end_in);
    let signs = [FROM_THE_LEFT, FROM_THE_RIGHT].into_iter().chain(ends);
    signs
        .chain([END])
        .fold(sentence.to_owned(), |said, sign| said.replace(sign, ""))
}

/// The same for a cell in which words of ours and a value stand together. The window puts one frame around the whole cell, so the value keeps the sign that
/// holds its beginning: without that Windows turns `-0.50` into 0.50- in an Arabic cell.
pub fn in_a_cell(sentence: &str) -> String {
    let frames = ["\u{202a}", "\u{202b}", END];
    let ends = Lang::ALL.map(end_in);
    let said = ends
        .into_iter()
        .fold(sentence.to_owned(), |said, end| said.replace(end, ""));
    frames
        .into_iter()
        .fold(said, |said, frame| said.replace(frame, ""))
}

/// The first letter decides. A value without any runs like a number. The letters in `<U+200F>` are ours and say nothing about the value.
fn runs_from_the_right(shown: &str) -> bool {
    let without_ours = shown.split("<U+").enumerate().map(|(at, part)| {
        let behind = part.split_once('>').map(|(_, rest)| rest);
        behind.filter(|_| at > 0).unwrap_or(part)
    });
    let first = without_ours
        .flat_map(str::chars)
        .find(|c| c.is_alphabetic());
    first.is_some_and(|c| {
        matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefc}'
            | '\u{10800}'..='\u{10fff}' | '\u{1e800}'..='\u{1efff}')
    })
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

/// `412 KB`, `38 MB`, `1.2 GB`, as Explorer counts: 1 KB are 1,024 bytes, and one byte more is one KB more. No line ends between the number and its unit: the
/// space between them is U+00A0.
pub fn size(bytes: u64) -> String {
    const KB: u64 = 1 << 10;
    const MB: u64 = 1 << 20;
    const GB: u64 = 1 << 30;
    match bytes {
        0..MB => format!("{}\u{a0}KB", bytes.div_ceil(KB)),
        MB..GB => format!("{}\u{a0}MB", bytes / MB),
        _ => format!("{}.{}\u{a0}GB", bytes / GB, bytes % GB * 10 / GB),
    }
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
    in_order(out, lang)
}

/// The names between `{` and `}`.
fn holes(template: &str) -> impl Iterator<Item = &str> {
    let parts = template.split('{').skip(1);
    parts.filter_map(|part| Some(part.split_once('}')?.0))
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

/// The sentences of one language, by short names: every window needs many of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Words(pub Lang);

impl Words {
    pub fn t(self, key: &str, values: &[(&str, &str)]) -> String {
        text(key, self.0, values)
    }
    /// With a number, and nothing else in it.
    pub fn n(self, key: &str, n: usize) -> String {
        counted(key, n, self.0, &[])
    }
    /// A sentence without a link.
    pub fn s(self, key: &str, values: &[(&str, &str)]) -> Text {
        Text::plain(self.t(key, values))
    }
    /// A sentence with a link.
    pub fn link(self, key: &str, values: &[(&str, &str)], id: u16) -> Text {
        line(key, self.0, values, id)
    }
    /// The same sentence without its link: what the link would do cannot be done now.
    pub fn without_link(self, key: &str, values: &[(&str, &str)]) -> Text {
        let whole = template(key, self.0);
        let before = whole.split("<a>").next().unwrap_or(whole);
        Text::plain(filled(before.trim_end(), self.0, values))
    }
    /// `None`: one of its values is missing. For a sentence that a window can do without.
    pub fn maybe(self, key: &str, values: &[(&str, &str)]) -> Option<String> {
        let is_known = |name| name == "app" || values.iter().any(|(known, _)| *known == name);
        holes(template(key, self.0))
            .all(is_known)
            .then(|| self.t(key, values))
    }
    pub fn app(self) -> String {
        self.t("app.name", &[])
    }
    /// `products.csv - NoMangle`, for the title bar.
    pub fn titled(self, file: &str) -> String {
        in_order(format!("{} - {}", isolated(file), self.app()), self.0)
    }
    /// `products.csv: 3 cells changed, 1 row added`
    pub fn head(self, file: &str, parts: &[String]) -> String {
        let parts = self.joined(parts);
        self.t("part.head", &[("file", &isolated(file)), ("parts", &parts)])
    }
    /// `Your changes are here: 3 cells changed`. Who sees the window reads the name of the file in its place.
    pub fn head_aloud(self, parts: &[String]) -> String {
        self.t("a11y.ready", &[("parts", &self.joined(parts))])
    }
    /// The parts of a headline in one line.
    pub fn joined(self, parts: &[String]) -> String {
        self.joined_by("part.join", parts)
    }
    /// With the sign that this key has between two parts.
    pub fn joined_by(self, key: &str, parts: &[String]) -> String {
        in_order(parts.join(&self.t(key, &[])), self.0)
    }
    /// The time of a writing at the start of a line, or alone: `Yesterday at 16:48`, `21 Dec 2026, 09:10`.
    pub fn time(self, at: Moment, now: Moment) -> String {
        self.time_as(
            at,
            now,
            [
                "time.today.start",
                "time.yesterday.start",
                "time.date.start",
            ],
        )
    }
    /// The same inside a sentence: `yesterday at 16:48`, `on 21 Dec 2026 at 09:10`.
    pub fn time_inside(self, at: Moment, now: Moment) -> String {
        self.time_as(at, now, ["time.today", "time.yesterday", "time.date"])
    }
    fn time_as(self, at: Moment, now: Moment, [today, yesterday, date]: [&str; 3]) -> String {
        let clock = isolated(&at.clock());
        match now.day_number() - at.day_number() {
            0 => self.t(today, &[("clock", &clock)]),
            1 => self.t(yesterday, &[("clock", &clock)]),
            _ => {
                let month = self.t(&format!("month.{}", at.month), &[]);
                let (day, year) = (at.day.to_string(), at.year.to_string());
                let values = [
                    ("day", &*day),
                    ("month", &month),
                    ("year", &year),
                    ("clock", &clock),
                ];
                self.t(date, &values)
            }
        }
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
    fn a_value_keeps_its_direction_in_every_line() {
        let from_the_left = |value: &str| format!("\u{202a}\u{200e}{value}\u{202c}");
        let from_the_right = |value: &str| format!("\u{202b}\u{200f}{value}\u{202c}");
        for value in [
            "14-5", // no letter: from left to right, or an Arabic line shows 5-14
            // inside of an Arabic line Windows shows 0.50- for the first of these, and does the same to all of them
            "-0.50",
            "+5%",
            "$5.00",
            "(12)",
            "+966 50 000 0100",
            "Clay cup (small)",
            "Arabica قهوة 250",
            "٧٥٠٠", // digits are no letters
            "",
        ] {
            assert_eq!(isolated(value), from_the_left(value));
        }
        for value in [
            "قهوة عربية",
            "(قهوة)",
            "קפה 250",
            "250 جم Arabica", // mixed: the first letter decides, not the first sign
        ] {
            assert_eq!(isolated(value), from_the_right(value));
        }
    }

    /// The rules for text in two directions: these signs open or close a frame, and the end of a paragraph closes every frame.
    fn breaks_the_frame(c: char) -> bool {
        matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
            || matches!(c, '\n' | '\r' | '\u{1c}'..='\u{1e}' | '\u{85}' | '\u{2029}')
    }

    #[test]
    fn a_value_cannot_leave_its_frame() {
        // The first would end the frame in the middle, the second shows the name of a program as that of a table.
        assert_eq!(
            isolated("14\u{202c}-5"),
            "\u{202a}\u{200e}14<U+202C>-5\u{202c}"
        );
        assert_eq!(
            isolated("prices\u{202e}vsc.exe"),
            "\u{202a}\u{200e}prices<U+202E>vsc.exe\u{202c}"
        );
        assert_eq!(
            isolated("two\r\nlines"),
            "\u{202a}\u{200e}two⏎lines\u{202c}"
        );
        assert_eq!(
            isolated("\u{200f}قهوة"),
            "\u{202b}\u{200f}<U+200F>قهوة\u{202c}",
            "the U of <U+200F> is not a letter of the value"
        );
        let signs = ('\0'..='\u{ffff}').filter(|sign| {
            sign.is_control()
                || nomangle_core::is_hidden(*sign)
                || "\u{2028}\u{2029}".contains(*sign)
        });
        for sign in signs {
            let framed = isolated(&format!("a{sign}b"));
            let inside = framed
                .strip_prefix("\u{202a}\u{200e}")
                .and_then(|rest| rest.strip_suffix('\u{202c}'))
                .unwrap_or_else(|| panic!("U+{:04X}: no frame", u32::from(sign)));
            assert!(
                inside.chars().all(|c| !breaks_the_frame(c)),
                "U+{:04X} still stands in {inside:?}",
                u32::from(sign)
            );
            assert_ne!(inside, "ab", "U+{:04X} has vanished", u32::from(sign));
        }
    }

    #[test]
    fn a_sentence_without_frames_still_says_every_sign_of_the_value() {
        let sentence = text("ask.old", Lang::En, &[("old", &isolated("a\u{202c}b"))]);
        assert_eq!(unframed(&sentence), "In the file: a<U+202C>b");
        for value in ["-0.50", "(قهوة)", "\u{200e}14-5", "\u{200f}قهوة"] {
            assert_eq!(unframed(&isolated(value)), nomangle_core::visible(value));
        }
        // the Arabic words hold such signs of their own, and these are not ours to take away
        assert_eq!(unframed("\u{200e}14-5\u{200e}"), "\u{200e}14-5\u{200e}");
    }

    /// Between them stand only signs without a direction. Without a sign that has one, Windows takes both values for one piece that runs from left to right, and the
    /// Arabic line says that 14.00 has become 13.50.
    #[test]
    fn two_values_side_by_side_stay_in_the_order_of_the_sentence() {
        let values = [
            ("old", &*isolated("13.50")),
            ("new", &isolated("14.00")),
            ("n", "298"),
        ];
        let [old, new] = ["13.50", "14.00"].map(|value| format!("\u{202a}\u{200e}{value}\u{202c}"));
        assert_eq!(
            Words(Lang::Ar).t("changed.sum.same", &values),
            format!("{old}\u{200f} ← {new}\u{200f}: 298")
        );
        assert_eq!(
            Words(Lang::En).t("changed.sum.same", &values),
            format!("{old}\u{200e} → {new}\u{200e}: 298")
        );
        let title = Words(Lang::Ar).titled("products.csv");
        assert_eq!(
            title,
            "\u{202a}\u{200e}products.csv\u{202c}\u{200f} - NoMangle"
        );
    }

    /// A sentence goes into another one, and a list of names into a sentence. Everywhere it is one sign, and it is that of the language.
    #[test]
    fn behind_a_value_stands_one_sign_however_often_it_is_filled_in() {
        for (lang, sign, other) in [
            (Lang::En, '\u{200e}', '\u{200f}'),
            (Lang::Ar, '\u{200f}', '\u{200e}'),
        ] {
            let w = Words(lang);
            let names = w.joined(&["A", "B"].map(isolated));
            let part = w.t("undo.where", &[("path", &names)]);
            let whole = w.t("part.head", &[("file", &isolated("C")), ("parts", &part)]);
            assert_eq!(whole.matches(END).count(), 3);
            assert_eq!(
                whole.matches(&format!("{END}{sign}")).count(),
                3,
                "{whole:?}"
            );
            assert_eq!(whole.matches(&format!("{END}{sign}{sign}")).count(), 0);
            assert_eq!(whole.matches(&format!("{END}{other}")).count(), 0);
            assert!(!unframed(&whole).contains([sign, other]), "{whole:?}");
        }
    }

    #[test]
    fn a_long_value_is_cut_inside_of_its_frame() {
        let long = format!("{}\u{202c}", "ق".repeat(80));
        let framed = shown(&long);
        assert!(framed.starts_with('\u{202b}') && framed.ends_with("...\u{202c}"));
        assert_eq!(framed.chars().count(), 63);
        assert_eq!(shown(" 14-5"), isolated(" 14-5"));
    }

    #[test]
    fn a_sentence_that_misses_a_value_is_not_said() {
        let w = Words(Lang::En);
        let why = |values| w.maybe("q.maybe-date.why", values);
        assert_eq!(why(&[("new", "46380")]), None);
        let both = [("new", "46380"), ("date", "2026-12-24")];
        assert!(why(&both).is_some_and(|why| why.contains("46380 stands for 2026-12-24")));
        assert!(
            w.maybe("remove.head", &[]).is_some(),
            "the name of the program is always known"
        );
    }

    #[test]
    fn a_sentence_can_stand_without_its_link() {
        for (lang, sentence) in [
            (Lang::En, "The rows are written in the new order."),
            (Lang::Ar, "سيُحفظ الترتيب الجديد أيضًا."),
        ] {
            let text = Words(lang).without_link("changed.sorted.new", &[]);
            assert_eq!((text.text.as_str(), text.link), (sentence, None));
        }
    }

    #[test]
    fn a_value_that_was_made_visible_before_stays_the_same() {
        for value in [" 13.50 ", "\u{200f}قهوة", "a\u{202e}b", "\u{a0}12"] {
            let once = isolated(value);
            assert_eq!(isolated(&nomangle_core::visible(value)), once);
        }
    }

    #[test]
    fn big_numbers_can_be_read() {
        assert_eq!(
            [0, 12, 999, 1579, 1_048_576].map(number),
            ["0", "12", "999", "1,579", "1,048,576"]
        );
    }

    #[test]
    fn a_size_is_said_as_explorer_says_it() {
        let sizes = [
            0,
            1,
            1024,
            1025,
            1_048_575,
            1_048_576,
            40_000_000,
            1_300_000_000,
        ];
        let said = [
            "0 KB", "1 KB", "1 KB", "2 KB", "1024 KB", "1 MB", "38 MB", "1.2 GB",
        ];
        assert_eq!(
            sizes.map(size),
            said.map(|size| size.replace(' ', "\u{a0}")),
            "at the end of a line the number and its unit stay together"
        );
    }

    #[test]
    fn a_time_is_said_as_a_person_says_it() {
        let at = |year, month, day, hour, minute| Moment {
            year,
            month,
            day,
            hour,
            minute,
            second: 59,
        };
        let now = at(2027, 1, 1, 0, 5);
        let plain = |text: String| unframed(&text);
        for (then, alone, inside) in [
            (at(2027, 1, 1, 0, 1), "Today at 00:01", "today at 00:01"),
            // the calendar decides, not 24 hours: it was yesterday, ten minutes ago
            (
                at(2026, 12, 31, 23, 55),
                "Yesterday at 23:55",
                "yesterday at 23:55",
            ),
            (
                at(2026, 12, 30, 9, 10),
                "30 Dec 2026, 09:10",
                "on 30 Dec 2026 at 09:10",
            ),
            // somebody has set the clock back since
            (
                at(2027, 1, 2, 9, 10),
                "2 Jan 2027, 09:10",
                "on 2 Jan 2027 at 09:10",
            ),
        ] {
            assert_eq!(plain(Words(Lang::En).time(then, now)), alone);
            assert_eq!(plain(Words(Lang::En).time_inside(then, now)), inside);
        }
        let then = at(2026, 12, 21, 9, 10);
        assert_eq!(
            plain(Words(Lang::Ar).time(then, now)),
            "21 ديسمبر 2026، 09:10"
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
