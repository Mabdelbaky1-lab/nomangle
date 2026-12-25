//! File 1: which letters a file has, and that they come back byte for byte.
mod common;

use nomangle_core::*;
use serde_json::{Value, json};

fn alphabet(name: &Value) -> Option<Alphabet> {
    serde_json::from_value(name.clone()).unwrap()
}

fn open(data: &[u8], system: Option<Alphabet>) -> Result<(Letters, String), Refused> {
    find_kind(data)?;
    let letters = find_letters(data, system)?;
    Ok((letters, read_text(data, letters)?))
}

#[test]
fn file_1_letters() {
    let file = common::json("1-letters.json");
    let cases = file["cases"].as_array().unwrap();
    for case in cases {
        let data = common::base64(case["bytes"].as_str().unwrap());
        let got = match open(&data, alphabet(&case["system"])) {
            Err(refused) => common::refusal(&refused),
            Ok((letters, text)) => {
                let again = [letters.mark, &encode(&text, letters.alphabet).unwrap()].concat();
                assert_eq!(again, data, "{}", case["name"]);
                json!({
                    "letters": letters.alphabet,
                    "mark": common::hex(letters.mark),
                    "how": format!("{:?}", letters.how).to_lowercase(),
                    "text": text,
                })
            }
        };
        common::same(case, &got, &["name", "bytes", "system"]);
    }
    println!("{} cases", cases.len());
    assert!(cases.len() >= 32);
}

#[test]
fn file_1_every_letter_of_the_old_alphabets() {
    let file = common::json("1-letters.json");
    let mut letters = 0;
    for (name, table) in file["tables"].as_object().unwrap() {
        let old = alphabet(&json!(name)).unwrap();
        for (byte, letter) in table.as_array().unwrap().iter().enumerate() {
            let byte = [u8::try_from(byte).unwrap()];
            match letter.as_str() {
                Some(letter) => {
                    assert_eq!(decode(&byte, old).as_deref(), Ok(letter), "{name} {byte:?}");
                    assert_eq!(
                        encode(letter, old).as_deref(),
                        Ok(&byte[..]),
                        "{name} {letter:?}"
                    );
                }
                None => assert_eq!(decode(&byte, old), Err(0), "{name} {byte:?}"),
            }
            letters += 1;
        }
    }
    assert_eq!(letters, 2_560);
    for case in file["missing"].as_array().unwrap() {
        let (old, letter) = (alphabet(&case[0]).unwrap(), case[1].as_str().unwrap());
        let text = format!("before {letter} behind");
        assert_eq!(encode(&text, old), Err(letter.chars().next().unwrap()));
    }
}

#[test]
fn the_line_of_a_bad_letter_is_the_line_that_a_person_counts() {
    let units: Vec<u16> = "a\r\nb\r\nc".encode_utf16().chain([0xd800]).collect();
    let bytes = units.into_iter().flat_map(u16::to_le_bytes);
    let data: Vec<u8> = [0xff, 0xfe].into_iter().chain(bytes).collect();
    let letters = Alphabet::Utf16Le;
    assert_eq!(
        open(&data, None),
        Err(Refused::LettersBroken { letters, line: 3 })
    );
}

#[test]
fn a_long_text_in_an_old_alphabet_comes_back() {
    let text = "\u{645}\u{62b}\u{627}\u{644} example \u{20ac}\r\n".repeat(50_000);
    let old = Alphabet::Windows(1256);
    let bytes = encode(&text, old).unwrap();
    assert_eq!(bytes.len(), text.chars().count());
    assert_eq!(decode(&bytes, old), Ok(text));
    assert_eq!(find_letters(&bytes, None).unwrap().alphabet, old);
}

#[test]
fn an_alphabet_that_we_do_not_know_is_an_error_and_no_letter() {
    let unknown = Alphabet::Windows(932);
    assert_eq!(decode(b"a", unknown), Err(0));
    assert_eq!(encode("a", unknown), Err('a'));
    assert!(serde_json::from_value::<Alphabet>(json!("windows-932")).is_err());
    let letters = find_letters(b"a\xfc", Some(unknown)).unwrap();
    assert_eq!(letters.alphabet, Alphabet::Windows(1252));
}
