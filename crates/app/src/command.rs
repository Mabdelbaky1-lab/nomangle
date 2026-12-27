//! What stands behind the name of the program: a file from the right-click menu, files dropped on it, or a command from a terminal.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

use lexopt::{Arg, Parser};
use nomangle_flow::terminal::Command;
use nomangle_flow::world::Lang;

/// Each file has a window of its own. Somebody who drops a whole folder by mistake does not want a hundred.
pub const MOST_WINDOWS: usize = 10;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Call {
    pub command: Command,
    /// Only for this one start.
    pub lang: Option<Lang>,
    /// Several files were dropped at once. The first one is in `command`, and the program starts itself again for each of these.
    pub others: Vec<PathBuf>,
    /// So many more were dropped, and get no window.
    pub left_out: usize,
}

pub fn read(words: impl IntoIterator<Item = OsString>) -> Call {
    let mut lang = None;
    let unknown = (Command::Unknown, Vec::new());
    let (command, mut others) = parts(Parser::from_args(words), &mut lang).unwrap_or(unknown);
    let left_out = others.len().saturating_sub(MOST_WINDOWS - 1);
    others.truncate(MOST_WINDOWS - 1);
    Call {
        command,
        lang,
        others,
        left_out,
    }
}

/// `lang` is for the caller also when something else is wrong: then the answer comes in this language.
fn parts(
    mut parser: Parser,
    lang: &mut Option<Lang>,
) -> Result<(Command, Vec<PathBuf>), lexopt::Error> {
    let mut words = Words::default();
    while let Some(word) = parser.next()? {
        match word {
            Arg::Long("lang") => *lang = Some(language(&parser.value()?)?),
            Arg::Long("list") => words.list = true,
            Arg::Long("help") => words.asked = Some(Command::Help),
            Arg::Long("version") => words.asked = Some(Command::Version),
            Arg::Value(first) if words.verb.is_none() && words.files.is_empty() => {
                match verb(&first) {
                    None => words.files.push(first.into()),
                    known => words.verb = known,
                }
            }
            Arg::Value(file) => words.files.push(file.into()),
            other => return Err(other.unexpected()),
        }
    }
    words.meaning().ok_or_else(|| "no command of ours".into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Verb {
    Check,
    Undo,
    Remove,
}

fn verb(word: &OsStr) -> Option<Verb> {
    match word.to_str()? {
        "check" => Some(Verb::Check),
        "undo" => Some(Verb::Undo),
        "remove" => Some(Verb::Remove),
        _ => None,
    }
}

fn language(word: &OsStr) -> Result<Lang, lexopt::Error> {
    match word.to_str() {
        Some("en") => Ok(Lang::En),
        Some("ar") => Ok(Lang::Ar),
        _ => Err("no language of ours".into()),
    }
}

#[derive(Default)]
struct Words {
    asked: Option<Command>,
    verb: Option<Verb>,
    list: bool,
    files: Vec<PathBuf>,
}

impl Words {
    fn meaning(self) -> Option<(Command, Vec<PathBuf>)> {
        if let Some(asked) = self.asked {
            return Some((asked, Vec::new()));
        }
        let mut files = self.files.into_iter();
        let command = match (self.verb, files.next(), self.list) {
            (None, first, false) => {
                return Some((Command::Window(first), files.collect()));
            }
            (Some(Verb::Check), Some(file), false) => Command::Check(file),
            (Some(Verb::Undo), Some(file), list) => Command::Undo { file, list },
            (Some(Verb::Remove), None, false) => Command::Remove,
            _ => return None,
        };
        files.next().is_none().then_some((command, Vec::new()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(line: &str) -> Call {
        read(line.split_whitespace().map(OsString::from))
    }

    #[test]
    fn every_line_of_the_help_is_understood() {
        let file = || PathBuf::from("list.csv");
        for (line, command) in [
            ("", Command::Window(None)),
            ("list.csv", Command::Window(Some(file()))),
            ("check list.csv", Command::Check(file())),
            (
                "undo list.csv",
                Command::Undo {
                    file: file(),
                    list: false,
                },
            ),
            (
                "undo list.csv --list",
                Command::Undo {
                    file: file(),
                    list: true,
                },
            ),
            (
                "undo --list list.csv",
                Command::Undo {
                    file: file(),
                    list: true,
                },
            ),
            ("remove", Command::Remove),
            ("--help", Command::Help),
            ("check --help", Command::Help),
            ("--version", Command::Version),
        ] {
            let plain = call(line);
            assert_eq!(plain.command, command, "{line}");
            assert_eq!((plain.lang, plain.others.len()), (None, 0), "{line}");
            for (words, lang) in [("--lang ar", Lang::Ar), ("--lang=en", Lang::En)] {
                for line in [format!("{words} {line}"), format!("{line} {words}")] {
                    let call = call(&line);
                    assert_eq!(
                        (call.command, call.lang),
                        (command.clone(), Some(lang)),
                        "{line}"
                    );
                }
            }
        }
    }

    #[test]
    fn anything_else_is_unknown() {
        for line in [
            "check",
            "undo",
            "undo --list",
            "check list.csv other.csv",
            "check list.csv --list",
            "undo list.csv other.csv",
            "remove list.csv",
            "remove --list",
            "list.csv --list",
            "--lang",
            "--lang fr",
            "--write list.csv",
            "-l",
        ] {
            let call = call(line);
            assert_eq!(call.command, Command::Unknown, "{line}");
            assert!(call.others.is_empty(), "{line}");
        }
        assert_eq!(
            call("--lang ar --write").lang,
            Some(Lang::Ar),
            "the answer comes in Arabic"
        );
    }

    #[test]
    fn files_dropped_together_get_a_window_each_but_no_more_than_ten() {
        let three = call("a.csv b.csv check");
        assert_eq!(three.command, Command::Window(Some("a.csv".into())));
        assert_eq!(three.others, [PathBuf::from("b.csv"), "check".into()]);
        let many = call(&"a.csv ".repeat(30));
        assert_eq!((many.others.len(), many.left_out), (9, 20));
        let ten = call(&"a.csv ".repeat(10));
        assert_eq!((ten.others.len(), ten.left_out), (9, 0));
    }

    #[test]
    fn a_name_with_spaces_or_a_dash_at_its_start_is_a_file() {
        let words = ["--", "-my list.csv"].map(OsString::from);
        let file = Some(PathBuf::from("-my list.csv"));
        assert_eq!(read(words).command, Command::Window(file));
    }
}
