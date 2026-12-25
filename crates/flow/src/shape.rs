//! How a CSV is written: everything about it that stays exactly as it is.

use nomangle_core::{Alphabet, LineEnd, Table};

use crate::texts::{Words, isolated};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quotes {
    None,
    Some,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shape {
    pub letters: Alphabet,
    /// The file says with its first bytes that it is UTF-8.
    pub mark: bool,
    /// `None`: a file with one column.
    pub separator: Option<char>,
    pub quotes: Quotes,
    pub ends: Ends,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ends {
    /// The whole file is one line without an end.
    None,
    All(LineEnd),
    Mixed,
}

impl Shape {
    pub fn of(table: &Table) -> Shape {
        Shape {
            letters: table.letters.alphabet,
            mark: !table.letters.mark.is_empty(),
            separator: (table.width > 1).then_some(table.separator),
            quotes: quotes_of(table),
            ends: ends_of(table),
        }
    }

    /// `UTF-8, comma, every value in quotation marks, line ends LF`
    pub fn said(self, w: Words) -> String {
        let separator = self.separator.map(|sign| separator_name(w, sign));
        let quotes = match self.quotes {
            Quotes::None => None,
            Quotes::Some => Some(w.t("form.quotes.some", &[])),
            Quotes::All => Some(w.t("form.quotes.all", &[])),
        };
        let ends = match self.ends {
            Ends::None => None,
            Ends::Mixed => Some(w.t("form.lines.mixed", &[])),
            Ends::All(end) => Some(w.t("form.lines", &[("kind", &isolated(name_of(end)))])),
        };
        let letters = match self.letters {
            Alphabet::Utf8 if self.mark => "UTF-8 BOM".to_owned(),
            letters => alphabet_name(letters),
        };
        let parts = [Some(isolated(&letters)), separator, quotes, ends];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        parts.join(&w.t("form.join", &[]))
    }
}

/// One of the four that the engine knows. Any other sign says its own name: the list separator of this PC can be one.
pub fn separator_name(w: Words, sign: char) -> String {
    match sign {
        ',' => w.t("form.sep.comma", &[]),
        ';' => w.t("form.sep.semicolon", &[]),
        '\t' => w.t("form.sep.tab", &[]),
        '|' => w.t("form.sep.bar", &[]),
        other => other.to_string(),
    }
}

/// As the editors on Windows write it.
pub fn name_of(end: LineEnd) -> &'static str {
    match end {
        LineEnd::None => "",
        LineEnd::Lf => "LF",
        LineEnd::Cr => "CR",
        LineEnd::CrLf => "CRLF",
    }
}

/// `UTF-8`, `Windows-1256`: for a person. The core has names for our own files.
pub fn alphabet_name(letters: Alphabet) -> String {
    match letters {
        Alphabet::Utf8 => "UTF-8".into(),
        Alphabet::Utf16Le => "UTF-16 LE".into(),
        Alphabet::Utf16Be => "UTF-16 BE".into(),
        Alphabet::Windows(number) => format!("Windows-{number}"),
    }
}

/// An empty field without quotes says nothing: many programs that quote everything leave it so.
fn quotes_of(table: &Table) -> Quotes {
    let fields = table.rows.iter().flat_map(|row| &row.fields);
    let raw = fields.map(|field| &table.text[field.clone()]);
    let (mut with, mut without) = (false, false);
    for field in raw.filter(|field| !field.is_empty()) {
        match field.starts_with('"') {
            true => with = true,
            false => without = true,
        }
        if with && without {
            return Quotes::Some;
        }
    }
    if with { Quotes::All } else { Quotes::None }
}

fn ends_of(table: &Table) -> Ends {
    let mut ends = table.rows.iter().map(|row| row.end);
    let mut ends = ends.by_ref().filter(|end| *end != LineEnd::None);
    match ends.next() {
        None => Ends::None,
        Some(first) if ends.all(|end| end == first) => Ends::All(first),
        Some(_) => Ends::Mixed,
    }
}

#[cfg(test)]
mod tests {
    use nomangle_core::{Limits, Open};

    use super::*;
    use crate::texts::unframed;
    use crate::world::Lang;

    fn said(data: &[u8]) -> String {
        let how = Open::First {
            system: None,
            letters: None,
            separator: None,
        };
        let table = Table::open(data.to_vec(), how, &Limits::default()).unwrap();
        let said = Shape::of(&table).said(Words(Lang::En));
        unframed(&said)
    }

    #[test]
    fn a_file_is_described_as_it_is() {
        for (data, words) in [
            (
                &b"\"no\",\"name\"\n\"1\",\"a\"\n"[..],
                "UTF-8, comma, every value in quotation marks, line ends LF",
            ),
            (
                b"no;name\r\n1;\"a;b\"\r\n",
                "UTF-8, semicolon, quotation marks where they are now, line ends CRLF",
            ),
            (
                b"\xef\xbb\xbfno\tname\r1\ta",
                "UTF-8 BOM, tab, line ends CR",
            ),
            (
                b"no|name\r\n1|a\n",
                "UTF-8, vertical bar, the end of every line as it is now",
            ),
            (b"name\nR\xe9mi\n", "Windows-1252, line ends LF"),
            (b"\xff\xfeA\0,\0B\0", "UTF-16 LE, comma"),
            (
                b"\"a\",,\"b\"\n",
                "UTF-8, comma, every value in quotation marks, line ends LF",
            ),
        ] {
            assert_eq!(said(data), words);
        }
    }
}
