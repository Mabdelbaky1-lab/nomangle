//! From the path of a CSV to its table, or to the reason why it cannot be opened. The window and `check` begin with this.

use std::path::Path;

use nomangle_core::{Alphabet, How, Letters, Limits, Open, Refused, Table};
use nomangle_core::{find_kind, find_letters, read_text};

use crate::excerpt;
use crate::page::Excerpt;
use crate::reasons;
use crate::texts::Words;
use crate::world::{Trouble, World};

/// A CSV that could be read.
pub enum Csv {
    Table(Box<Table>),
    /// The file does not say in which alphabet it was written, and only a person can see it. `guess`: the likely one.
    Letters {
        data: Vec<u8>,
        guess: Alphabet,
    },
}

#[derive(Clone, PartialEq, Debug)]
pub enum NotOpened {
    /// Its path holds signs that are no text. No file and no window of ours could name it.
    NoName,
    Windows {
        trouble: Trouble,
        /// The program that has the file open, when Windows tells its name.
        holder: Option<String>,
    },
    Refused {
        reason: Refused,
        /// The lines around the place that the reason names, or nothing.
        place: Vec<Excerpt>,
    },
}

impl From<Refused> for NotOpened {
    fn from(reason: Refused) -> NotOpened {
        NotOpened::Refused {
            reason,
            place: vec![],
        }
    }
}

impl NotOpened {
    /// A sentence for the reason, and one for what helps. `file`: the name of the file.
    pub fn said(&self, w: Words, file: &str) -> Vec<String> {
        match self {
            NotOpened::NoName => vec![w.t("no.name", &[])],
            NotOpened::Windows { trouble, holder } => {
                vec![reasons::not_read(w, *trouble, holder.as_deref())]
            }
            NotOpened::Refused { reason, .. } => reasons::not_opened(w, file, reason),
        }
    }

    /// The one line of the file to which the last sentence points, with its number.
    pub fn line(&self) -> Option<(usize, &str)> {
        let NotOpened::Refused {
            reason: Refused::OpenQuote { line },
            place,
        } = self
        else {
            return None;
        };
        let shown = place.iter().find(|shown| shown.line == *line)?;
        Some((shown.line, &shown.text))
    }
}

/// `chosen`: the alphabet that a person has chosen for this file. It counts only when the file does not say its own, and as long as it fits.
pub fn read<W: World>(world: &W, path: &Path, chosen: Option<Alphabet>) -> Result<Csv, NotOpened> {
    if path.to_str().is_none() {
        return Err(NotOpened::NoName);
    }
    let limits = Limits::default();
    let windows = |error| {
        let trouble = world.trouble(&error, path);
        let holder = (trouble == Trouble::InUse).then(|| world.holder(path));
        NotOpened::Windows {
            trouble,
            holder: holder.flatten(),
        }
    };
    // the size first: nobody wants to wait for gigabytes from a server to hear that they are too many
    if world.stamp(path).map_err(windows)?.size > limits.csv_bytes {
        return Err(Refused::TooBig.into());
    }
    let data = world.read(path).map_err(windows)?;

    // a PDF is called a PDF before anybody is asked for its alphabet
    find_kind(&data)?;
    let mut letters = find_letters(&data, world.system_alphabet())?;
    if letters.how == How::Guess {
        let Some(chosen) = chosen.filter(|chosen| excerpt::fits(&data, *chosen)) else {
            let guess = letters.alphabet;
            return Ok(Csv::Letters { data, guess });
        };
        letters = Letters {
            alphabet: chosen,
            how: How::Chosen,
            ..letters
        };
    }
    let how = Open::First {
        system: None,
        letters: (letters.how == How::Chosen).then_some(letters.alphabet),
        separator: None,
    };
    match Table::open(data, how, &limits) {
        Ok(table) => Ok(Csv::Table(Box::new(table))),
        Err(Refused::OpenQuote { line }) => Err(NotOpened::Refused {
            reason: Refused::OpenQuote { line },
            place: around(world, path, letters, line),
        }),
        Err(reason) => Err(reason.into()),
    }
}

/// The engine keeps nothing of a file that it refuses, so this reads it once more. When somebody has changed it since, no line is better than a wrong one.
fn around<W: World>(world: &W, path: &Path, letters: Letters, line: usize) -> Vec<Excerpt> {
    let data = world.read(path).ok();
    let text = data.and_then(|data| read_text(&data, letters).ok());
    let shown = text.map(|text| excerpt::open_quote(&text, line));
    let shown = shown.filter(|shown| shown.iter().any(|line| line.mark.is_some()));
    shown.unwrap_or_default()
}
