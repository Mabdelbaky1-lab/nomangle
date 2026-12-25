//! A few lines of the person's own file, for two questions: where is the mistake, and with which alphabet was it written?

use nomangle_core::{Alphabet, decode, encode, visible};

use crate::page::Excerpt;

/// So many characters fit into the window beside the number of a line.
const WIDTH: usize = 60;
/// So many of them stand before the place that matters, when a line is cut in front.
const BEFORE: usize = 20;

/// The line with the quotation mark that is never closed, between its neighbours. `line`: from `Refused::OpenQuote`.
pub fn open_quote(text: &str, line: usize) -> Vec<Excerpt> {
    let around = (1..).zip(lines(text));
    around
        .skip_while(|(number, _)| number + 1 < line)
        .take_while(|(number, _)| *number <= line + 1)
        .map(|(number, (shown, from_here))| {
            let mark = never_closed(shown, from_here).filter(|_| number == line);
            excerpt(number, &visible(shown), mark)
        })
        .collect()
}

/// `mark`: the number of a quotation mark in this line, from 0. What is made visible has the same ones.
fn excerpt(line: usize, shown: &str, mark: Option<usize>) -> Excerpt {
    let mark = mark.and_then(|number| {
        shown
            .char_indices()
            .enumerate()
            .filter(|(_, (_, sign))| *sign == '"')
            .nth(number)
    });
    let place = mark.map(|(place, _)| place);
    let (text, place) = cut(shown, place);
    let mark = place.and_then(|place| text.char_indices().nth(place));
    Excerpt {
        line,
        mark: mark.map(|(at, sign)| at..at + sign.len_utf8()),
        text,
    }
}

/// At most `WIDTH` characters, among them the one at `place`. And where that one stands now.
fn cut(line: &str, place: Option<usize>) -> (String, Option<usize>) {
    let far = place.filter(|place| *place + BEFORE >= WIDTH);
    match far {
        None => (nomangle_core::short(line), place),
        Some(place) => {
            let rest = line.chars().skip(place - BEFORE);
            let text: String = "...".chars().chain(rest).collect();
            (nomangle_core::short(&text), Some("...".len() + BEFORE))
        }
    }
}

/// Every line, and with it everything that stands from its start on. They end as the engine counts them: with CR LF, LF or CR.
fn lines(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut rest = Some(text);
    std::iter::from_fn(move || {
        let from_here = rest?;
        let Some((line, behind)) = from_here.split_once(['\r', '\n']) else {
            rest = None;
            return Some((from_here, from_here));
        };
        let is_cr = from_here.as_bytes().get(line.len()) == Some(&b'\r');
        rest = Some(
            behind
                .strip_prefix('\n')
                .filter(|_| is_cr)
                .unwrap_or(behind),
        );
        Some((line, from_here))
    })
}

/// The first quotation mark of the line that opens a value and is not closed in the rest of the file. For the four separators that we know it is always
/// the one that the engine means: a mark before it would be closed by it.
fn never_closed(line: &str, from_here: &str) -> Option<usize> {
    let marks = line.match_indices('"').enumerate();
    let mut open = marks.filter(|(_, (at, _))| {
        let before = from_here
            .get(..*at)
            .and_then(|text| text.chars().next_back());
        let inside = from_here.get(at + 1..).unwrap_or_default();
        before.is_none_or(|sign| "\t;,|".contains(sign)) && !is_closed(inside)
    });
    open.next().map(|(number, _)| number)
}

/// Two quotation marks are one inside of the value. So it ends with the first group of them that has an odd number.
fn is_closed(inside: &str) -> bool {
    inside
        .split(|sign| sign != '"')
        .any(|marks| marks.len() % 2 == 1)
}

/// One line of the file, read with one of the old alphabets.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Reading {
    pub line: String,
    pub letters: Alphabet,
}

/// Behind the likely ones, in this order: neighbours look different, so three lines say more than three alphabets of Western Europe would.
const OLD: [u16; 10] = [1252, 1256, 1253, 1251, 1250, 1255, 1254, 874, 1257, 1258];

/// The same line in several alphabets, the likely one first: `guess`, then the one of this Windows. Three that look different, or with `all` every one of them.
/// An alphabet that would not give back the file exactly is left out.
pub fn readings(data: &[u8], guess: Alphabet, system: Option<Alphabet>, all: bool) -> Vec<Reading> {
    let line = telling_line(data);
    let first_letter = line.iter().position(|byte| !byte.is_ascii());
    let used = used_bytes(data);
    let old = OLD.map(Alphabet::Windows);
    let mut readings: Vec<Reading> = Vec::new();
    for letters in [guess].into_iter().chain(system).chain(old) {
        if !old.contains(&letters) || readings.iter().any(|shown| shown.letters == letters) {
            continue;
        }
        let Ok(text) = decode(line, letters) else {
            continue;
        };
        let (line, _) = cut(&text, first_letter);
        let is_new = readings.iter().all(|shown| shown.line != line);
        if gives_back(&used, letters) && (all || is_new && readings.len() < 3) {
            readings.push(Reading { line, letters });
        }
    }
    readings
}

/// The line in which the most letters depend on the alphabet, among the first 200 that have any.
fn telling_line(data: &[u8]) -> &[u8] {
    let count = |line: &[u8]| line.iter().filter(|byte| !byte.is_ascii()).count();
    data.split(|byte| matches!(byte, b'\r' | b'\n'))
        .map(|line| (count(line), line))
        .filter(|(count, _)| *count > 0)
        .take(200)
        .reduce(|best, next| if next.0 > best.0 { next } else { best })
        .map_or(&[], |(_, line)| line)
}

/// Every byte from 80 up that the file has, once. The ones below are the same letters in all old alphabets.
fn used_bytes(data: &[u8]) -> Vec<u8> {
    let mut seen = [false; 256];
    for byte in data {
        seen[usize::from(*byte)] = true;
    }
    (0x80..=0xff)
        .filter(|byte| seen[usize::from(*byte)])
        .collect()
}

/// This old alphabet would give back the file exactly.
pub(crate) fn fits(data: &[u8], letters: Alphabet) -> bool {
    OLD.map(Alphabet::Windows).contains(&letters) && gives_back(&used_bytes(data), letters)
}

fn gives_back(used: &[u8], letters: Alphabet) -> bool {
    decode(used, letters).is_ok_and(|text| encode(&text, letters).as_deref() == Ok(used))
}

#[cfg(test)]
mod tests {
    use nomangle_core::{Limits, Open, Refused, Table};

    use super::*;

    /// The line that the engine names. The separator is given: in the first 200 rows of a file an open mark hides it.
    fn refused_line(data: &str, separator: char) -> usize {
        let how = Open::First {
            system: None,
            letters: None,
            separator: Some(separator),
        };
        match Table::open(data.as_bytes().to_vec(), how, &Limits::default()) {
            Err(Refused::OpenQuote { line }) => line,
            Err(other) => panic!("refused, but {other:?}"),
            Ok(_) => panic!("this file is in order: {data:?}"),
        }
    }

    /// The line, and what stands in it before the red mark.
    fn marked(data: &str, separator: char) -> (usize, String) {
        let line = refused_line(data, separator);
        let shown = open_quote(data, line);
        let bad = shown.iter().find(|one| one.line == line).unwrap();
        let mark = bad.mark.clone().unwrap();
        assert_eq!(&bad.text[mark.clone()], "\"", "{data:?}");
        assert!(
            shown
                .iter()
                .all(|one| one.line == line || one.mark.is_none())
        );
        (line, bad.text[..mark.start].to_owned())
    }

    #[test]
    fn the_open_quotation_mark_is_shown_in_its_line() {
        for (data, separator, line, before) in [
            ("a,b\n1,\"cup, small\n2,x\n", ',', 2, "1,"),
            ("a,b\r\n\"1\",\"cup, small\r\n2,x\r\n", ',', 2, "\"1\","),
            ("a,b\r\"x\ry\",\"cup\r", ',', 3, "y\","),
            // two marks inside of a value are one, and a mark in the middle opens nothing
            ("a,b\n1,\"cup \"\"small\"\" cup\n", ',', 2, "1,"),
            ("a,b\n5\" pipe,\"cup\n", ',', 2, "5\" pipe,"),
            // behind another sign that could be a separator
            ("a,b\n1;\"x,\"y\n", ',', 2, "1;\"x,"),
            // what is made visible moves the mark
            ("a;b\n\u{200f}1;\"x;y\n", ';', 2, "<U+200F>1;"),
            ("a\tb\n1\t\"x\ty\n", '\t', 2, "1→"),
            ("\"a|b\n1|2\n", '|', 1, ""),
        ] {
            let found = marked(data, separator);
            assert_eq!(found, (line, before.to_owned()), "{data:?}");
        }
    }

    #[test]
    fn it_is_always_the_mark_that_the_engine_means() {
        const SIGNS: [char; 5] = ['a', '"', ',', ';', '\n'];
        let mut refused = 0;
        for number in 0..5_usize.pow(7) {
            let sign = |place| SIGNS[number / 5_usize.pow(place) % 5];
            let text: String = (0..7).map(sign).collect();
            for separator in [',', ';'] {
                let read = |text| nomangle_core::read_rows(text, separator, 1, None);
                let Err(Refused::OpenQuote { line }) = read(&text) else {
                    continue;
                };
                // the last mark at the start of a value, with nothing open before it
                let marks = text.match_indices('"').map(|(at, _)| at);
                let starts = |at: &usize| *at == 0 || text[..*at].ends_with([separator, '\n']);
                let mut open = marks.filter(|at| starts(at) && read(&text[..*at]).is_ok());
                let open = open.next_back();
                let (shown, from_here) = lines(&text).nth(line - 1).unwrap();
                let line = &text[text.len() - from_here.len()..open.unwrap()];
                let number = line.matches('"').count();
                assert_eq!(never_closed(shown, from_here), Some(number), "{text:?}");
                refused += 1;
            }
        }
        assert!(refused > 10_000, "{refused}");
    }

    #[test]
    fn the_neighbours_are_shown_too_when_there_are_any() {
        let numbers = |data: &str| {
            let shown = open_quote(data, refused_line(data, ','));
            shown.iter().map(|one| one.line).collect::<Vec<_>>()
        };
        assert_eq!(numbers("a,b\n1,2\n3,\"4\n5,6\n7,8\n"), [2, 3, 4]);
        assert_eq!(numbers("\"a,b"), [1]);
        assert_eq!(numbers("a,b\n1,\"2"), [1, 2]);
    }

    #[test]
    fn a_long_line_is_cut_around_the_mark() {
        let data = format!(
            "a,b\n{},\"cup, small,{}\n",
            "x".repeat(300),
            "y".repeat(300)
        );
        let (_, before) = marked(&data, ',');
        assert_eq!(before, format!("...{},", "x".repeat(19)));
        let bad = &open_quote(&data, 2)[1];
        assert_eq!(bad.text.chars().count(), 60);
        assert!(bad.text.ends_with("..."));
    }

    fn arabic(text: &str) -> Vec<u8> {
        encode(text, Alphabet::Windows(1256)).unwrap()
    }

    #[test]
    fn the_likely_alphabet_stands_first_and_three_lines_look_different() {
        let data = arabic("no;name;department\r\n007;سمير النموذجي;المحاسبة\r\n");
        let system = Some(Alphabet::Windows(1252));
        let shown = readings(&data, Alphabet::Windows(1256), system, false);
        assert_eq!(shown[0].line, "007;سمير النموذجي;المحاسبة");
        let letters: Vec<Alphabet> = shown.iter().map(|one| one.letters).collect();
        assert_eq!(letters, [1256, 1252, 1253].map(Alphabet::Windows));

        let all = readings(&data, Alphabet::Windows(1256), system, true);
        assert_eq!(all.len(), 10, "each of them once");
        assert_eq!(all[..2], shown[..2]);
    }

    #[test]
    fn a_line_that_looks_the_same_is_not_shown_twice() {
        let data = b"name\nR\xe9mi\n"; // the same letter in most alphabets of Europe
        let shown = readings(data, Alphabet::Windows(1252), None, false);
        assert_eq!(shown[0].line, "Rémi");
        assert_eq!(shown.len(), 3);
        assert_ne!(shown[1].line, "Rémi");
        assert_ne!(shown[2].line, shown[1].line);
    }

    #[test]
    fn an_alphabet_that_cannot_read_the_file_is_no_answer() {
        let data = b"name\nR\xe9mi\n\xd2x\n"; // D2 is no letter in windows-1253, and that line is not the one that is shown
        let all = readings(data, Alphabet::Windows(1252), Some(Alphabet::Utf8), true);
        let has = |number| {
            all.iter()
                .any(|one| one.letters == Alphabet::Windows(number))
        };
        assert!(has(1251) && !has(1253));
        assert!(
            all.iter().all(|one| one.letters != Alphabet::Utf8),
            "it would be valid UTF-8 then"
        );
    }

    #[test]
    fn the_line_with_the_most_letters_is_cut_where_they_begin() {
        let mut data = b"temp \xb0C\n".to_vec();
        data.extend(arabic(&format!("{};قهوة عربية\n", "x".repeat(200))));
        let shown = readings(&data, Alphabet::Windows(1256), None, false);
        assert_eq!(shown[0].line, format!("...{};قهوة عربية", "x".repeat(19)));
    }
}
