//! Reads the test files in `vectors/`. No crate of its own: base64 and the random numbers are a few lines here.
#![allow(dead_code)]

pub mod report;

use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use nomangle_core::{Value as CellValue, *};
use serde_json::{Value, json};

pub fn place(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../vectors")
        .join(name)
}

pub fn bytes(name: &str) -> Vec<u8> {
    let data = std::fs::read(place(name)).unwrap_or_else(|error| panic!("{name}: {error}"));
    if !name.ends_with(".gz") {
        return data;
    }
    let mut out = Vec::new();
    flate2::read::GzDecoder::new(&data[..])
        .read_to_end(&mut out)
        .unwrap();
    out
}

/// A `.json` file: the whole object.
pub fn json(name: &str) -> Value {
    serde_json::from_slice(&bytes(name)).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// A `.jsonl.gz` file: every line behind the first one, which only explains the file.
pub fn lines(name: &str) -> impl Iterator<Item = Value> {
    let data = bytes(name);
    BufReader::new(std::io::Cursor::new(data))
        .lines()
        .skip(1)
        .map(|line| serde_json::from_str(&line.unwrap()).unwrap())
}

pub fn base64(text: &str) -> Vec<u8> {
    let six = |letter: u8| match letter {
        b'A'..=b'Z' => letter - b'A',
        b'a'..=b'z' => letter - b'a' + 26,
        b'0'..=b'9' => letter - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => panic!("not base64: {letter}"),
    };
    let (mut out, mut have, mut bits) = (Vec::new(), 0u32, 0);
    for letter in text
        .bytes()
        .filter(|letter| *letter != b'=' && !letter.is_ascii_whitespace())
    {
        have = have << 6 | u32::from(six(letter));
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((have >> bits) as u8);
            have &= (1 << bits) - 1;
        }
    }
    out
}

/// `parts` of a case as a workbook. A name with `|64` holds base64, `null` means: this part is not in the zip.
pub fn workbook(parts: &Value) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let how = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (name, text) in parts.as_object().unwrap() {
        let Some(text) = text.as_str() else { continue };
        let (name, data) = name.strip_suffix("|64").map_or_else(
            || (name.as_str(), text.as_bytes().to_vec()),
            |name| (name, base64(text)),
        );
        zip.start_file(name, how).unwrap();
        zip.write_all(&data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The parts of a workbook as texts, in their order.
pub fn parts_of(book: &[u8]) -> Vec<(String, String)> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(book)).unwrap();
    let count = zip.len();
    let part = |number| {
        let mut part = zip.by_index(number).unwrap();
        let mut text = String::new();
        part.read_to_string(&mut text).unwrap();
        (part.name().unwrap().into_owned(), text)
    };
    (0..count).map(part).collect()
}

/// A CSV in a case: `csv` as text, or `csv64`.
pub fn bytes_of(case: &Value, name: &str) -> Vec<u8> {
    match case[name].as_str() {
        Some(text) => text.as_bytes().to_vec(),
        None => base64(case[format!("{name}64")].as_str().unwrap()),
    }
}

/// The same numbers on every system (SplitMix64). For the random trips.
pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A refusal in the form of the test files: its code, and what fills the names in its sentence.
pub fn refusal(refused: &Refused) -> Value {
    let facts = match refused {
        Refused::NotCsv(OtherFile::Packed) => {
            json!({"what": "an Excel workbook or another packed file"})
        }
        Refused::NotCsv(OtherFile::Pdf) => json!({"what": "a PDF"}),
        Refused::NotCsv(OtherFile::Web) => json!({"what": "a web page or an XML file"}),
        Refused::LettersBroken { letters, line } => json!({"letters": letters, "line": line}),
        Refused::LettersMixed { line } | Refused::OpenQuote { line } => json!({"line": line}),
        Refused::LettersNotExact(letters) => json!({"letters": letters}),
        Refused::TooManyRows(rows) => json!({"rows": rows}),
        Refused::TooManyColumns(columns) => json!({"columns": columns}),
        Refused::TooManyCells(cells) => json!({"cells": cells}),
        Refused::TextTooLong { row, column } => json!({"row": row, "column": column}),
        _ => json!({}),
    };
    json!({"refused": refused.code(), "facts": facts})
}

/// Everything in `case` but the names in `but` must be in `got`, and nothing else.
pub fn same(case: &Value, got: &Value, but: &[&str]) {
    let mut want = case.clone();
    for name in but {
        want.as_object_mut().unwrap().remove(*name);
    }
    assert_eq!(&want, got, "{}", case["name"]);
}

/// How the test files name what a cell shows.
pub fn look_name(look: Look) -> &'static str {
    match look {
        Look::Plain => "",
        Look::Date => "date",
        Look::Percent => "percent",
        Look::Pad => "pad",
        Look::Other => "other",
        Look::Mark => "mark",
    }
}

/// A CSV that is opened for the first time, on a Windows that says nothing.
pub fn table(data: &[u8]) -> Result<Table, Refused> {
    let how = Open::First {
        system: None,
        letters: None,
        separator: None,
    };
    Table::open(data.to_vec(), how, &Limits::default())
}

pub fn line_end(end: LineEnd) -> &'static str {
    match end {
        LineEnd::None => "",
        LineEnd::Lf => "\n",
        LineEnd::Cr => "\r",
        LineEnd::CrLf => "\r\n",
    }
}

/// Every field with the sign behind it: together they are the file again.
pub fn raw_rows(table: &Table) -> Vec<Vec<String>> {
    let separator = table.separator.to_string();
    let row = |(number, row): (usize, &RawRow)| {
        let last = row.fields.len() - 1;
        let behind = |column| {
            if column == last {
                line_end(row.end)
            } else {
                &separator
            }
        };
        (0..=last)
            .map(|column| table.raw(number, column).to_owned() + behind(column))
            .collect()
    };
    table.rows.iter().enumerate().map(row).collect()
}

/// What file 2 and the first lines of file 10 say about a CSV.
pub fn fields(table: &Table) -> Value {
    let rows = 0..table.rows.len();
    let raw: Vec<Vec<&str>> = rows
        .clone()
        .map(|row| {
            (0..table.rows[row].fields.len())
                .map(|column| table.raw(row, column))
                .collect()
        })
        .collect();
    let texts: Vec<Vec<_>> = rows.map(|row| table.texts(row).collect()).collect();
    let mut fields = json!({
        "separator": table.separator,
        "prefix": table.prefix,
        "head": table.head.map_or(-1, |head| head as i64),
        "raw": raw,
        "ends": table.rows.iter().map(|row| line_end(row.end)).collect::<Vec<_>>(),
    });
    if json!(texts) != json!(raw) {
        fields["texts"] = json!(texts);
    }
    fields
}

/// `[kind, value, look, places, formula]`, and what is empty at the end is left out.
pub fn cell(short: &Value) -> Cell {
    let text = |at: usize| short[at].as_str();
    Cell {
        value: match text(0).unwrap() {
            "n" => CellValue::Number(text(1).unwrap().parse().unwrap()),
            "s" => CellValue::Text(text(1).unwrap().into()),
            "b" => CellValue::Bool(short[1].as_bool().unwrap()),
            "e" => CellValue::Error(text(1).map(Into::into)),
            _ => CellValue::Date(text(1).unwrap().into()),
        },
        look: match text(2).unwrap_or_default() {
            "" => Look::Plain,
            "date" => Look::Date,
            "percent" => Look::Percent,
            "pad" => Look::Pad,
            "mark" => Look::Mark,
            _ => Look::Other,
        },
        places: short[3].as_u64().map(|places| places as u8),
        formula: text(4).map(|text| {
            Arc::new(Formula {
                text: text.into(),
                row: 0,
            })
        }),
    }
}
