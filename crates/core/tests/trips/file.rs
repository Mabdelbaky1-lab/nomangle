//! A random CSV, and what its maker knows about it.

use encoding_rs::{UTF_8, UTF_16LE, WINDOWS_1256};
use nomangle_core::Alphabet;

use crate::common::Dice;

pub fn one_of<T: Copy>(dice: &mut Dice, list: &[T]) -> T {
    list[dice.below(list.len())]
}

pub fn chance(dice: &mut Dice, percent: usize) -> bool {
    dice.below(100) < percent
}

/// What stands in a column.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Its own number for every row.
    Id,
    Price,
    Count,
    /// Numbers with up to four decimals.
    Rate,
    Weight,
    Name,
    Phone,
    Day,
    Code,
    /// 15 to 19 digits.
    Long,
    Comma,
    Plus,
    Grouped,
    Few,
    Empty,
    /// Prices, and sometimes a word in the place of one.
    Free,
    Odd,
}

const KINDS: [Kind; 17] = [
    Kind::Id,
    Kind::Price,
    Kind::Count,
    Kind::Rate,
    Kind::Weight,
    Kind::Name,
    Kind::Phone,
    Kind::Day,
    Kind::Code,
    Kind::Long,
    Kind::Comma,
    Kind::Plus,
    Kind::Grouped,
    Kind::Few,
    Kind::Empty,
    Kind::Free,
    Kind::Odd,
];
const NAMES: [&str; 6] = ["One", "Two", "North", "South", "المثال", "Ten"];
const CODES: [&str; 13] = [
    "007", "1-2", "1E5", "MARCH1", "1.10", "00123", "3/4", "A-17", "TRUE", "-5", "=1+1", "+3",
    "12:30",
];
const ODD: [&str; 11] = [
    "-0",
    "1e400",
    " 5",
    "5 ",
    "q",
    "#N/A",
    "\u{665}",
    "_x0041_",
    "0.30000000000000004",
    "12345678901234567890",
    "'7",
];

fn price(dice: &mut Dice) -> String {
    let most = one_of(dice, &[100, 1_000, 10_000, 100_000]);
    let cents = 1 + dice.below(most);
    format!("{}.{:02}", cents / 100, cents % 100)
}

fn name(dice: &mut Dice) -> String {
    let name = one_of(dice, &NAMES);
    match dice.below(8) {
        0 => format!("Example {name}"),
        1 => format!("Test {name}"),
        2 => format!("Sample, {name}"),
        3 => format!("{name} \"Demo\""),
        4 => format!("متجر {name}"),
        5 => format!("{name}' shop"),
        6 => format!(" {name}"),
        _ => format!("{name}\nstreet 5"),
    }
}

impl Kind {
    fn text(self, dice: &mut Dice, row: usize) -> String {
        match self {
            Kind::Id => (100_001 + row).to_string(),
            Kind::Price => price(dice),
            Kind::Count => dice.below(200).to_string(),
            Kind::Rate => {
                let rate = dice.below(30_000) as f64 / 10_000.0;
                format!("{rate:.*}", dice.below(5))
            }
            Kind::Weight => {
                let part = one_of(dice, &["", "", ".5", ".25", ".125"]);
                format!("{}{part}", dice.below(40))
            }
            Kind::Name => name(dice),
            Kind::Phone => {
                let begin = one_of(dice, &["07700900", "01632960"]);
                format!("{begin}{:03}", dice.below(1_000))
            }
            Kind::Day => format!("2026-{:02}-{:02}", 1 + dice.below(12), 1 + dice.below(28)),
            Kind::Code => one_of(dice, &CODES).into(),
            Kind::Long => {
                let least = 10_u64.pow(14 + dice.below(5) as u32);
                (least + dice.next() % (9 * least)).to_string()
            }
            Kind::Comma => price(dice).replace('.', ","),
            Kind::Plus if chance(dice, 3) => Kind::Phone.text(dice, row),
            Kind::Plus => format!("+4477009{:05}", dice.below(100_000)),
            Kind::Grouped => {
                let price = price(dice);
                match price.len().checked_sub("234.50".len()) {
                    None | Some(0) => price,
                    Some(place) => format!("{},{}", &price[..place], &price[place..]),
                }
            }
            Kind::Few => one_of(dice, &["", "", "x", "5"]).into(),
            Kind::Empty => String::new(),
            Kind::Free if chance(dice, 10) => "free".into(),
            Kind::Free => price(dice),
            Kind::Odd => one_of(dice, &ODD).into(),
        }
    }
}

pub struct File {
    /// What stands in each column.
    pub kinds: Vec<Kind>,
    pub separator: char,
    /// Every row as it stands in the file, with its line end.
    pub rows: Vec<String>,
    /// What the fields of every row say.
    pub texts: Vec<Vec<String>>,
    pub data: Vec<u8>,
    alphabet: Alphabet,
    mark: &'static [u8],
}

impl File {
    pub fn random(dice: &mut Dice) -> File {
        let mut kinds: Vec<Kind> = (0..=dice.below(6)).map(|_| one_of(dice, &KINDS)).collect();
        if chance(dice, 60) {
            kinds[0] = Kind::Id;
        }
        let separator = one_of(dice, &[',', ',', ';', '\t', '|']);
        let texts = random_texts(dice, &kinds);
        let text = written(dice, &texts, separator);
        let is_old = !text.is_ascii() && !WINDOWS_1256.encode(&text).2 && chance(dice, 40);
        let (alphabet, mark): (_, &[u8]) = match dice.below(4) {
            _ if is_old => (Alphabet::Windows(1256), b""),
            0 => (Alphabet::Utf16Le, b"\xff\xfe"),
            1 => (Alphabet::Utf8, b"\xef\xbb\xbf"),
            _ => (Alphabet::Utf8, b""),
        };
        let bytes = match alphabet {
            Alphabet::Windows(_) => WINDOWS_1256.encode(&text).0.into_owned(),
            Alphabet::Utf16Le => text.encode_utf16().flat_map(u16::to_le_bytes).collect(),
            _ => text.clone().into_bytes(),
        };
        let rows: Vec<String> = rows_of(&text).into_iter().map(String::from).collect();
        File {
            kinds,
            separator,
            texts: rows.iter().map(|row| fields(row, separator)).collect(),
            rows,
            data: [mark, &bytes].concat(),
            alphabet,
            mark,
        }
    }

    /// The rows of the new CSV, or what is wrong with its letters.
    pub fn rows_of(&self, csv: &[u8]) -> Result<Vec<String>, String> {
        let bytes = csv.strip_prefix(self.mark);
        let bytes = bytes.ok_or("the first bytes are not the old ones")?;
        let letters = match self.alphabet {
            Alphabet::Windows(_) => WINDOWS_1256,
            Alphabet::Utf16Le => UTF_16LE,
            _ => UTF_8,
        };
        let (text, is_wrong) = letters.decode_without_bom_handling(bytes);
        if is_wrong {
            return Err("the letters are not the old ones".into());
        }
        Ok(rows_of(&text).into_iter().map(String::from).collect())
    }
}

/// A line end between two quotes belongs to a field.
fn rows_of(text: &str) -> Vec<&str> {
    let (mut rows, mut begin, mut in_quotes) = (Vec::new(), 0, false);
    let mut letters = text.char_indices().peekable();
    while let Some((place, letter)) = letters.next() {
        in_quotes ^= letter == '"';
        let is_half = letter == '\r' && letters.peek().is_some_and(|(_, next)| *next == '\n');
        if matches!(letter, '\r' | '\n') && !is_half && !in_quotes {
            rows.push(&text[begin..=place]);
            begin = place + 1;
        }
    }
    if begin < text.len() {
        rows.push(&text[begin..]);
    }
    rows
}

/// A row and its line end.
pub fn parts(row: &str) -> (&str, &str) {
    row.split_at(row.trim_end_matches(['\r', '\n']).len())
}

/// What a row says to another program. An empty line has one empty field.
pub fn fields(row: &str, separator: char) -> Vec<String> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(separator as u8)
        .from_reader(row.as_bytes());
    let Some(record) = reader.records().next() else {
        return vec![String::new()];
    };
    let record = record.unwrap();
    record
        .iter()
        .map(|text| text.replace("\r\n", "\n"))
        .collect()
}

fn random_texts(dice: &mut Dice, kinds: &[Kind]) -> Vec<Vec<String>> {
    let mut title = |(number, kind): (usize, &Kind)| {
        let number = if chance(dice, 70) {
            number.to_string()
        } else {
            String::new()
        };
        format!("{kind:?}{number}").to_lowercase()
    };
    let mut rows = vec![kinds.iter().enumerate().map(&mut title).collect::<Vec<_>>()];
    let count = one_of(dice, &[1, 2, 3, 5, 8, 12, 20]);
    for row in 0..count {
        rows.push(kinds.iter().map(|kind| kind.text(dice, row)).collect());
    }
    if chance(dice, 15) {
        for _ in 0..2 {
            rows.push(rows[1 + dice.below(count)].clone());
        }
    }
    if chance(dice, 15) {
        for row in &mut rows[1..] {
            if chance(dice, 30) {
                row.truncate(1 + dice.below(row.len()));
            } else if chance(dice, 10) {
                row.push("more".into());
            }
        }
    }
    if rows.len() > 3 && chance(dice, 15) {
        rows.remove(0);
    }
    rows
}

/// The programs that write CSV files do not agree about quotes and line ends.
fn written(dice: &mut Dice, texts: &[Vec<String>], separator: char) -> String {
    let line_end = one_of(dice, &["\r\n", "\r\n", "\n", "\n", "\r"]);
    let style = dice.below(5);
    let mut out = String::new();
    for row in texts {
        let field = |text: &String| {
            let must =
                text.contains([separator, '"', '\r', '\n']) || text.is_empty() && row.len() == 1;
            let has_quotes = match style {
                0 => true,
                1 => text.parse::<f64>().is_err(),
                2 => chance(dice, 30),
                _ => false,
            };
            if must || has_quotes {
                format!("\"{}\"", text.replace('"', "\"\""))
            } else {
                text.clone()
            }
        };
        let fields: Vec<String> = row.iter().map(field).collect();
        out += &fields.join(&separator.to_string());
        out += if chance(dice, 97) { line_end } else { "\n" };
        if chance(dice, 2) {
            out += line_end;
        }
    }
    if chance(dice, 20) {
        out.truncate(out.trim_end_matches(['\r', '\n']).len());
    }
    out
}
