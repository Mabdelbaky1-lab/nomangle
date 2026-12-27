//! What Excel alone would do to a CSV, for the window `damage` and for `check`: the order and the words, and an example of what it does to the file as a
//! whole. What it does to values comes with examples from the engine.

use std::cmp::Reverse;

use nomangle_core::{
    Alphabet, Damage, FileHarm, Harm, HarmAt, LineEnd, Region, Table, decode, encode, text_of,
};

use crate::shape::{name_of, separator_name};
use crate::texts::{Words, counted, isolated};

/// `products.csv: Excel alone would change at least 1,579 cells`
pub fn headline(w: Words, file: &str, found: &Damage) -> String {
    let shown = isolated(file);
    if found.file.contains(&FileHarm::Separator) {
        return w.t("damage.head.sep", &[("file", &shown)]);
    }
    match found.cells.values().map(|(count, _)| count).sum() {
        0 => w.t("damage.none", &[("file", &shown)]),
        all => counted("damage.head", all, w.0, &[("file", &shown)]),
    }
}

/// What happens to values, the most frequent kind first: how many cells, and the first one of them. The engine gives an example for every kind.
pub fn most_first(found: &Damage) -> Vec<(Harm, usize, &HarmAt)> {
    let kinds = found.cells.iter();
    let kinds =
        kinds.filter_map(|(harm, (count, examples))| Some((*harm, *count, examples.first()?)));
    let mut kinds: Vec<_> = kinds.collect();
    kinds.sort_by_key(|(_, count, _)| Reverse(*count)); // stable: else in the order of the engine
    kinds
}

pub fn key(harm: Harm) -> &'static str {
    match harm {
        Harm::Zeros => "damage.zeros",
        Harm::Plus => "damage.plus",
        Harm::Long => "damage.long",
        Harm::Date => "damage.date",
        Harm::Power => "damage.power",
        Harm::Trail => "damage.trail",
        Harm::Formula => "damage.formula",
        Harm::Spaces => "damage.spaces",
    }
}

/// What a value becomes when that depends on the day or on other cells, so it can only be named.
pub fn key_afterwards(harm: Harm) -> &'static str {
    match harm {
        Harm::Date => "damage.date.after",
        _ => "damage.formula.after",
    }
}

pub fn key_for_the_file(harm: FileHarm) -> &'static str {
    match harm {
        FileHarm::Letters => "damage.letters",
        FileHarm::Separator => "damage.sep",
        FileHarm::Quotes => "damage.quotes",
        FileHarm::Lines => "damage.lines",
    }
}

/// `found`: from the engine. A kind without an example in this file is still told, with nothing beside it.
pub fn examples(
    w: Words,
    table: &Table,
    region: &Region,
    found: &[FileHarm],
) -> Vec<(FileHarm, [String; 2])> {
    // from what everybody sees at once to what only a program sees
    let order = [
        FileHarm::Quotes,
        FileHarm::Separator,
        FileHarm::Lines,
        FileHarm::Letters,
    ];
    let found = order.into_iter().filter(|harm| found.contains(harm));
    let example = |harm| match harm {
        FileHarm::Quotes => quoted(table, region),
        FileHarm::Separator => {
            let now = separator_name(w, table.separator);
            Some([now, w.t("damage.sep.after", &[])])
        }
        FileHarm::Lines => line_end(table),
        FileHarm::Letters => letters(table, region.letters),
    };
    found
        .map(|harm| (harm, example(harm).unwrap_or_default()))
        .collect()
}

/// The values first and then the titles: a person knows her own values best.
fn fields(table: &Table) -> impl Iterator<Item = &str> {
    let (titles, values) = table.rows.split_at(table.first().min(table.rows.len()));
    let fields = values.iter().chain(titles).flat_map(|row| &row.fields);
    fields.filter_map(|field| table.text.get(field.clone()))
}

/// Excel writes quotation marks only around a value that needs them.
fn quoted(table: &Table, region: &Region) -> Option<[String; 2]> {
    let needs_them = |text: &str| {
        text.contains([region.list, '"', '\r', '\n'])
            || text.starts_with(' ')
            || text.ends_with(' ')
    };
    fields(table)
        .filter(|raw| raw.starts_with('"'))
        .map(|raw| [raw.to_owned(), text_of(raw).into_owned()])
        .find(|[_, text]| !text.is_empty() && !needs_them(text))
}

fn line_end(table: &Table) -> Option<[String; 2]> {
    let ends = table.rows.iter().map(|row| row.end);
    let mut other = ends.filter(|end| !matches!(end, LineEnd::None | LineEnd::CrLf));
    let other = other.next()?;
    Some([other, LineEnd::CrLf].map(|end| name_of(end).to_owned()))
}

/// The bytes of the file, taken for letters of the old alphabet of this PC.
fn letters(table: &Table, system: Alphabet) -> Option<[String; 2]> {
    let text = fields(table).map(text_of).find(|text| !text.is_ascii())?;
    let bytes = encode(&text, table.letters.alphabet).ok()?;
    let read = |byte: u8| decode(&[byte], system).unwrap_or_else(|_| '\u{fffd}'.to_string());
    let wrong = bytes.into_iter().map(read).collect();
    Some([text.into_owned(), wrong])
}

#[cfg(test)]
mod tests {
    use nomangle_core::{DayOrder, Limits, Open};

    use super::*;
    use crate::world::Lang;

    fn region(list: char, letters: u16) -> Region {
        Region {
            decimal: '.',
            list,
            order: DayOrder::MonthDay,
            sign: '/',
            letters: Alphabet::Windows(letters),
        }
    }

    fn found(data: &[u8], region: &Region) -> Vec<(FileHarm, [String; 2])> {
        use FileHarm::{Letters, Lines, Quotes, Separator};
        let how = Open::First {
            system: None,
            letters: None,
            separator: None,
        };
        let table = Table::open(data.to_vec(), how, &Limits::default()).unwrap();
        examples(
            Words(Lang::En),
            &table,
            region,
            &[Letters, Separator, Quotes, Lines],
        )
    }

    #[test]
    fn every_harm_to_the_file_has_an_example_from_the_file() {
        let data = "\"no\";\"name; long\";\"\"\n\"1\";\"Café\";\"x\"\n";
        let pair = |now: &str, then: &str| [now.to_owned(), then.to_owned()];
        assert_eq!(
            found(data.as_bytes(), &region(',', 1252)),
            [
                (FileHarm::Quotes, pair("\"1\"", "1")),
                (
                    FileHarm::Separator,
                    pair("semicolon", "each line in one cell")
                ),
                (FileHarm::Lines, pair("LF", "CRLF")),
                (FileHarm::Letters, pair("Café", "CafÃ©")),
            ]
        );
    }

    #[test]
    fn a_quoted_value_that_excel_would_quote_too_is_no_example() {
        let data = b"\"a,b\",\" x\",\"y\",\"z\"\"\",\"\",\"plain\"\r\n";
        let shown = found(data, &region(',', 1252));
        assert_eq!(shown[0].1, ["\"y\"", "y"]);
        // with a semicolon on this PC, "a,b" would lose its marks
        let shown = found(data, &region(';', 1252));
        assert_eq!(shown[0].1, ["\"a,b\"", "a,b"]);
    }

    #[test]
    fn a_byte_that_is_no_letter_on_this_pc_is_shown_as_such() {
        let data = "سعر\r\n".as_bytes(); // D8 B3 D8 B9 D8 B1
        assert_eq!(found(data, &region(',', 1252))[3].1, ["سعر", "Ø³Ø¹Ø±"]);
        let greek = "ت\r\n".as_bytes(); // D8 AA, and AA is no letter in windows-1253
        assert_eq!(found(greek, &region(',', 1253))[3].1, ["ت", "Ψ\u{fffd}"]);
    }

    #[test]
    fn a_file_without_an_example_has_nothing_beside_the_words() {
        let shown = found(b"a,b\r\n", &region(';', 1252));
        assert_eq!(shown[0], (FileHarm::Quotes, <[String; 2]>::default()));
        assert_eq!(shown.len(), 4);
    }
}
