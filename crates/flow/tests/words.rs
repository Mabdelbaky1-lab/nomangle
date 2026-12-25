//! The words: every key in the code stands in `texts.csv`, every text there is said by somebody, and both languages say the same.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use nomangle_core::{LookAt, Notice};

/// What the flow does not say itself, and who does. A text that the flow says must not stand here.
const SAID_ELSEWHERE: [(&str, &str); 11] = [
    ("app.short", "the .exe: its description in Windows"),
    ("shell.openwith", "the window: our name for Windows"),
    (
        "shell.command",
        "the window: the command in the right-click menu",
    ),
    ("shell.dialog", "the window: title of the file dialog"),
    ("shell.filter", "the window: the kinds of files in it"),
    ("a11y.list", "the window: read aloud"),
    ("a11y.unclear", "the window: read aloud"),
    (
        "no.unexpected",
        "the window: the last sentence before it ends with 3",
    ),
    ("app.promise", "the pages of the project"),
    ("conflict.merge", "not shown yet"),
    ("conflict.merge.note", "not shown yet"),
];
const FORMS: [&str; 5] = ["one", "two", "few", "many", "other"];

struct Both {
    english: String,
    arabic: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn texts() -> BTreeMap<String, Both> {
    let file = std::fs::read_to_string(root().join("texts.csv")).unwrap();
    let file = file.trim_start_matches('\u{feff}');
    let rows = nomangle_core::read_rows(file, ',', 1, None).unwrap();
    let texts: BTreeMap<String, Both> = rows[1..]
        .iter()
        .map(|row| {
            let field = |at: usize| nomangle_core::text_of(&file[row.fields[at].clone()]);
            let both = Both {
                english: field(1).into_owned(),
                arabic: field(2).into_owned(),
            };
            (field(0).into_owned(), both)
        })
        .collect();
    assert_eq!(texts.len(), rows.len() - 1, "a key stands there twice");
    texts
}

/// The texts between quotation marks in a program, without those in remarks and in tests.
fn quoted(program: &str) -> Vec<String> {
    let program = program.split("#[cfg(test)]").next().unwrap_or(program);
    let mut found = Vec::new();
    for line in program.lines() {
        let mut rest = line;
        while let Some(at) = rest.find(['"', '/']) {
            if rest[at..].starts_with("//") {
                break;
            }
            let begins = rest[at..].starts_with('"') && !rest[..at].ends_with('\'');
            rest = &rest[at + 1..];
            if !begins {
                continue;
            }
            let mut inside = String::new();
            let mut signs = rest.char_indices();
            while let Some((at, sign)) = signs.next() {
                match sign {
                    '\\' => inside.extend(signs.next().map(|(_, sign)| sign)),
                    '"' => {
                        rest = &rest[at + 1..];
                        break;
                    }
                    sign => inside.push(sign),
                }
            }
            found.push(inside);
        }
    }
    found
}

/// What every file of the flow has between quotation marks. The samples are no program: they are written by hand.
fn in_the_flow() -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![root().join("crates/flow/src")];
    while let Some(folder) = folders.pop() {
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else if path.file_name().is_some_and(|name| name != "samples.rs") {
                found.extend(quoted(&std::fs::read_to_string(path).unwrap()));
            }
        }
    }
    assert!(found.len() > 100, "the program was not found");
    found
}

/// `q.{}.note` in the program stands for one key for each name that the engine can put there.
fn fits(key: &str, pattern: &str, names: &BTreeSet<String>) -> bool {
    let Some((before, rest)) = pattern.split_once('{') else {
        return key == pattern;
    };
    let Some((_, behind)) = rest.split_once('}') else {
        return false;
    };
    key.strip_prefix(before).is_some_and(|rest| {
        let known = |name: &&String| rest.starts_with(name.as_str());
        names
            .iter()
            .filter(known)
            .any(|name| fits(&rest[name.len()..], behind, names))
    })
}

/// All names of the engine that are a part of a key, from the test files of the engine and from its types.
fn names() -> BTreeSet<String> {
    let file = std::fs::read(root().join("vectors/0-messages.json")).unwrap();
    let file: serde_json::Value = serde_json::from_slice(&file).unwrap();
    let kinds = file["kinds"].as_array().unwrap().iter();
    let refusals = file["cases"].as_array().unwrap().iter().map(|one| &one[0]);
    let mut names: BTreeSet<String> = kinds
        .chain(refusals)
        .map(|name| name.as_str().unwrap().to_owned())
        .collect();
    assert!(names.len() >= 58);
    let looks = [
        LookAt::Title,
        LookAt::Empty,
        LookAt::Twice,
        LookAt::Zero,
        LookAt::Sign,
        LookAt::High(10),
        LookAt::Low(10),
        LookAt::Length,
        LookAt::Year,
        LookAt::Space,
        LookAt::Edge,
        LookAt::Break,
        LookAt::Hidden,
    ];
    names.extend(looks.map(|look| look.code().to_owned()));
    let notices = [
        Notice::Formulas(1),
        Notice::HiddenRows(1),
        Notice::OtherSheets(1),
        Notice::FirstQuotes(1),
        Notice::FirstBreaks(1),
        Notice::FirstLetters(1),
        Notice::ManyRemoved(1, 2),
        Notice::MostChanged(1, 2),
        Notice::EqualRows(1),
        Notice::CopyDiffers(String::new()),
    ];
    names.extend(notices.map(|notice| notice.code().to_owned()));
    let choices = ["keep", "new", "form", "empty", "out", "in", "top", "again"];
    names.extend(choices.map(str::to_owned));
    names.extend((1..=12).map(|month| month.to_string()));
    names
}

fn is_a_file(text: &str) -> bool {
    let ending = text.rsplit('.').next().unwrap_or("");
    ["json", "csv", "xlsx", "txt", "tmp", "exe"].contains(&ending)
}

/// `part.cells` for `part.cells.one` and its brothers.
fn base(key: &str) -> &str {
    match key.rsplit_once('.') {
        Some((base, form)) if FORMS.contains(&form) => base,
        _ => key,
    }
}

#[test]
fn every_key_in_the_program_has_its_text() {
    let texts = texts();
    let bases: BTreeSet<&str> = texts.keys().map(|key| base(key)).collect();
    let families: BTreeSet<&str> = texts
        .keys()
        .filter_map(|key| key.split('.').next())
        .collect();
    let looks_like_a_key = |text: &&String| {
        let mut parts = text.split('.');
        let family = parts.next().is_some_and(|first| families.contains(first));
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "-.{}".contains(c);
        family && parts.next().is_some() && text.chars().all(plain) && !is_a_file(text)
    };
    let (found, names) = (in_the_flow(), names());
    let keys: Vec<&String> = found.iter().filter(looks_like_a_key).collect();
    for key in &keys {
        let there = match key.contains('{') {
            true => bases.iter().any(|known| fits(known, key, &names)),
            false => bases.contains(key.as_str()),
        };
        assert!(there, "no text for {key}");
    }
    assert!(keys.len() > 200, "only {} keys", keys.len());
}

#[test]
fn every_text_is_said_by_somebody() {
    let (texts, found, names) = (texts(), in_the_flow(), names());
    let bases: BTreeSet<&str> = texts.keys().map(|key| base(key)).collect();
    let said = |key: &&str| found.iter().any(|pattern| fits(key, pattern, &names));
    let silent: Vec<&str> = bases.iter().copied().filter(|key| !said(key)).collect();
    let elsewhere: Vec<&str> = SAID_ELSEWHERE.iter().map(|(key, _)| *key).collect();
    let forgotten: Vec<&&str> = silent
        .iter()
        .filter(|key| !elsewhere.contains(key))
        .collect();
    assert!(forgotten.is_empty(), "nobody says {forgotten:#?}");
    let wrong: Vec<&&str> = elsewhere
        .iter()
        .filter(|key| !silent.contains(key))
        .collect();
    assert!(wrong.is_empty(), "not in the list any more: {wrong:?}");
}

/// The names between `{` and `}` in their order of the alphabet.
fn holes(text: &str) -> BTreeSet<&str> {
    let parts = text.split('{').skip(1);
    parts.filter_map(|part| part.split('}').next()).collect()
}

#[test]
fn both_languages_say_the_same_with_the_same_values() {
    for (key, both) in &texts() {
        let forms = FORMS.iter().any(|form| key.ends_with(&format!(".{form}")));
        // English has two forms for a number, Arabic five; "one row" and «صفان» need no digit
        if !(forms && both.english.is_empty()) {
            let (mut english, mut arabic) = (holes(&both.english), holes(&both.arabic));
            if forms {
                english.remove("n");
                arabic.remove("n");
            }
            assert_eq!(english, arabic, "{key}");
        }
        let link = |text: &str| (text.matches("<a>").count(), text.matches("</a>").count());
        assert!(matches!(link(&both.arabic), (0, 0) | (1, 1)), "{key}");
        assert!(
            forms || link(&both.english) == link(&both.arabic),
            "{key}: a link in one language only"
        );
        let letter = |text: &str| text.contains('&');
        assert!(
            both.english.is_empty() || letter(&both.english) == letter(&both.arabic),
            "{key}: Alt works in one language only"
        );
    }
}

#[test]
fn a_program_is_read_as_it_is_written() {
    let program = r#"
        let a = text("one.key", lang); // "a.remark" is none
        let b = ['"', '/']; let c = ("a \" b", "q.{}.note", "http://x");
        #[cfg(test)] mod tests { "not.this" }
    "#;
    assert_eq!(
        quoted(program),
        ["one.key", "a \" b", "q.{}.note", "http://x"]
    );
    let names = names();
    assert!(fits("q.date.note", "q.{}.note", &names));
    assert!(fits("q.maybe-date.note", "q.{}.note", &names));
    assert!(!fits("q.date.note.left", "q.{}.note", &names));
    assert!(!fits("q.dates.note", "q.{}.note", &names));
}
