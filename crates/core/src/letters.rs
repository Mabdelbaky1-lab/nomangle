//! From bytes to letters, and back without the loss of one. Chapter 2 of `docs/core.md`.

use encoding_rs::{EncoderResult, Encoding};
use serde::{Deserialize, Serialize};

use crate::{OtherFile, Refused};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Alphabet {
    Utf8,
    Utf16Le,
    Utf16Be,
    /// One of `OLD_ALPHABETS`, by its number in Windows.
    Windows(u16),
}

/// How we know the alphabet of a file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Mark,
    Valid,
    /// The person is shown three lines and can choose another one.
    Guess,
    Chosen,
    Note,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Letters {
    pub alphabet: Alphabet,
    /// The first bytes of the file that say which alphabet it has, or nothing. They are written again.
    pub mark: &'static [u8],
    pub how: How,
}

pub const OLD_ALPHABETS: [u16; 10] = [1250, 1251, 1252, 1253, 1254, 1255, 1256, 1257, 1258, 874];
const UTF8_MARK: &[u8] = b"\xef\xbb\xbf";
const WITH_MARK: [Alphabet; 3] = [Alphabet::Utf8, Alphabet::Utf16Le, Alphabet::Utf16Be];

impl Alphabet {
    /// `utf-8`, `windows-1256`: in the note, in messages and in `vectors/`.
    pub fn name(self) -> String {
        match self {
            Alphabet::Utf8 => "utf-8".into(),
            Alphabet::Utf16Le => "utf-16le".into(),
            Alphabet::Utf16Be => "utf-16be".into(),
            Alphabet::Windows(number) => format!("windows-{number}"),
        }
    }

    /// The bytes with which a file can say that it has this alphabet.
    pub fn mark(self) -> &'static [u8] {
        match self {
            Alphabet::Utf8 => UTF8_MARK,
            Alphabet::Utf16Le => b"\xff\xfe",
            Alphabet::Utf16Be => b"\xfe\xff",
            Alphabet::Windows(_) => b"",
        }
    }
}

impl From<Alphabet> for String {
    fn from(alphabet: Alphabet) -> String {
        alphabet.name()
    }
}

impl TryFrom<String> for Alphabet {
    type Error = String;

    fn try_from(name: String) -> Result<Alphabet, String> {
        let old = OLD_ALPHABETS.map(Alphabet::Windows);
        WITH_MARK
            .into_iter()
            .chain(old)
            .find(|alphabet| alphabet.name() == name)
            .ok_or_else(|| format!("no alphabet that we know: {name}"))
    }
}

/// A workbook, a PDF or a web page with the name of a CSV is refused.
pub fn find_kind(data: &[u8]) -> Result<(), Refused> {
    if data.starts_with(b"PK\x03\x04") || data.starts_with(b"\xd0\xcf\x11\xe0") {
        return Err(Refused::NotCsv(OtherFile::Packed));
    }
    if data.starts_with(b"%PDF-") {
        return Err(Refused::NotCsv(OtherFile::Pdf));
    }
    let start = data.get(..200).unwrap_or(data);
    let start = start.strip_prefix(UTF8_MARK).unwrap_or(start);
    let blank = start.iter().take_while(|byte| b" \t\r\n".contains(byte));
    let first = &start[blank.count()..];
    let begins = |word: &str| {
        first
            .get(..word.len())
            .is_some_and(|begin| begin.eq_ignore_ascii_case(word.as_bytes()))
    };
    if ["<!doctype", "<html", "<?xml", "<table"]
        .into_iter()
        .any(begins)
    {
        return Err(Refused::NotCsv(OtherFile::Web));
    }
    Ok(())
}

/// `system`: the old alphabet of this Windows. It counts only when nothing better is known.
pub fn find_letters(data: &[u8], system: Option<Alphabet>) -> Result<Letters, Refused> {
    for alphabet in WITH_MARK {
        if data.starts_with(alphabet.mark()) {
            return Ok(Letters {
                alphabet,
                mark: alphabet.mark(),
                how: How::Mark,
            });
        }
    }
    if data.contains(&0) {
        return Err(Refused::ZeroBytes);
    }
    let without_mark = |alphabet, how| Letters {
        alphabet,
        mark: b"",
        how,
    };
    let Err(bad) = std::str::from_utf8(data) else {
        return Ok(without_mark(Alphabet::Utf8, How::Valid));
    };
    let high = |bytes: &[u8]| bytes.iter().filter(|byte| !byte.is_ascii()).count();
    let valid = data
        .utf8_chunks()
        .map(|chunk| high(chunk.valid().as_bytes()));
    if valid.sum::<usize>() * 2 > high(data) {
        let line = 1 + line_ends(&data[..bad.valid_up_to()]);
        return Err(Refused::LettersMixed { line });
    }
    Ok(without_mark(guess(data, system), How::Guess))
}

/// Arabic words stand between spaces and separators. In Western words the special letters stand among A to Z: Zürich.
fn guess(data: &[u8], system: Option<Alphabet>) -> Alphabet {
    let arabic_letters = encoding_rs::WINDOWS_1256;
    let is_arabic = |byte: &u8| {
        letter_of(arabic_letters, *byte)
            .is_some_and(|letter| ('\u{600}'..='\u{6ff}').contains(&letter))
    };
    let is_western = |byte: Option<&u8>| byte.is_some_and(u8::is_ascii_alphabetic);

    let (mut alone, mut beside, mut arabic) = (0, 0, 0);
    let mut runs = data
        .chunk_by(|one, next| one.is_ascii() == next.is_ascii())
        .peekable();
    let mut before = None;
    while let Some(run) = runs.next() {
        if !run.is_ascii() {
            let behind = runs.peek().and_then(|next| next.first());
            if is_western(before) || is_western(behind) {
                beside += run.len();
            } else if run.len() > 1 {
                alone += run.len();
                arabic += run.iter().filter(|byte| is_arabic(byte)).count();
            }
        }
        before = run.last();
    }
    if alone > beside && arabic * 10 >= alone * 9 {
        return Alphabet::Windows(1256);
    }
    match system {
        Some(Alphabet::Windows(1256)) if beside > 0 => Alphabet::Windows(1252),
        Some(Alphabet::Windows(number)) if old_alphabet(number).is_some() => {
            Alphabet::Windows(number)
        }
        _ => Alphabet::Windows(1252),
    }
}

/// The text behind the mark. What comes through here can always be written back exactly.
pub fn read_text(data: &[u8], letters: Letters) -> Result<String, Refused> {
    let body = data.strip_prefix(letters.mark).unwrap_or(data);
    if body.is_empty() {
        return Err(Refused::Empty);
    }
    let alphabet = letters.alphabet;
    let text = decode(body, alphabet).map_err(|place| Refused::LettersBroken {
        letters: alphabet,
        line: 1 + decode(&body[..place], alphabet).map_or(0, |text| line_ends(text.as_bytes())),
    })?;
    // the text of a UTF-8 file is these bytes, so nothing has to be compared
    if alphabet != Alphabet::Utf8 && encode(&text, alphabet).as_deref() != Ok(body) {
        return Err(Refused::LettersNotExact(alphabet));
    }
    if text.contains('\0') {
        return Err(Refused::ZeroBytes);
    }
    Ok(text)
}

/// How many lines end in `bytes`, with CR LF, LF or CR.
pub(crate) fn line_ends(bytes: &[u8]) -> usize {
    let behind = bytes.iter().skip(1).map(Some).chain([None]);
    bytes
        .iter()
        .zip(behind)
        .filter(|(byte, next)| **byte == b'\n' || **byte == b'\r' && *next != Some(&b'\n'))
        .count()
}

/// Browsers use the same ten alphabets: an unused byte from 80 to 9F is the control character with its number,
/// any other unused byte is an error.
fn old_alphabet(number: u16) -> Option<&'static Encoding> {
    match number {
        874 => Some(encoding_rs::WINDOWS_874),
        1250 => Some(encoding_rs::WINDOWS_1250),
        1251 => Some(encoding_rs::WINDOWS_1251),
        1252 => Some(encoding_rs::WINDOWS_1252),
        1253 => Some(encoding_rs::WINDOWS_1253),
        1254 => Some(encoding_rs::WINDOWS_1254),
        1255 => Some(encoding_rs::WINDOWS_1255),
        1256 => Some(encoding_rs::WINDOWS_1256),
        1257 => Some(encoding_rs::WINDOWS_1257),
        1258 => Some(encoding_rs::WINDOWS_1258),
        _ => None,
    }
}

fn letter_of(table: &'static Encoding, byte: u8) -> Option<char> {
    let text =
        table.decode_without_bom_handling_and_without_replacement(std::slice::from_ref(&byte))?;
    text.chars().next()
}

/// The error is the place of the first bad byte.
pub fn decode(data: &[u8], alphabet: Alphabet) -> Result<String, usize> {
    match alphabet {
        Alphabet::Utf8 => std::str::from_utf8(data)
            .map(str::to_owned)
            .map_err(|bad| bad.valid_up_to()),
        Alphabet::Utf16Le => decode_utf16(data, u16::from_le_bytes),
        Alphabet::Utf16Be => decode_utf16(data, u16::from_be_bytes),
        Alphabet::Windows(number) => {
            let table = old_alphabet(number).ok_or(0_usize)?;
            let letters: [_; 256] = std::array::from_fn(|byte| letter_of(table, byte as u8));
            let mut text = String::with_capacity(data.len());
            for (place, byte) in data.iter().enumerate() {
                text.push(letters[usize::from(*byte)].ok_or(place)?);
            }
            Ok(text)
        }
    }
}

fn decode_utf16(data: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, usize> {
    let (units, half) = data.as_chunks::<2>();
    let mut text = String::with_capacity(units.len());
    let mut place = 0;
    for letter in char::decode_utf16(units.iter().map(|bytes| unit(*bytes))) {
        let letter = letter.map_err(|_| place)?;
        place += letter.len_utf16() * 2;
        text.push(letter);
    }
    if half.is_empty() {
        Ok(text)
    } else {
        Err(place)
    }
}

/// The error is the letter that this alphabet does not have. Never `?`, and never a similar one.
pub fn encode(text: &str, alphabet: Alphabet) -> Result<Vec<u8>, char> {
    match alphabet {
        Alphabet::Utf8 => Ok(text.as_bytes().to_vec()),
        Alphabet::Utf16Le => Ok(text.encode_utf16().flat_map(u16::to_le_bytes).collect()),
        Alphabet::Utf16Be => Ok(text.encode_utf16().flat_map(u16::to_be_bytes).collect()),
        Alphabet::Windows(number) => encode_old(text, number),
    }
}

fn encode_old(text: &str, number: u16) -> Result<Vec<u8>, char> {
    let Some(table) = old_alphabet(number) else {
        return text.chars().next().map_or(Ok(vec![]), Err);
    };
    let mut encoder = table.new_encoder();
    let (mut out, mut rest) = (Vec::with_capacity(text.len()), text);
    loop {
        // `encode_from_utf8` without this ending writes `&#1605;` for a letter that is missing
        match encoder.encode_from_utf8_to_vec_without_replacement(rest, &mut out, true) {
            (EncoderResult::InputEmpty, _) => return Ok(out),
            (EncoderResult::Unmappable(letter), _) => return Err(letter),
            (EncoderResult::OutputFull, read) => {
                rest = &rest[read..];
                out.reserve(rest.len() + 1);
            }
        }
    }
}
