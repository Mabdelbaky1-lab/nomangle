//! The few files that belong to no CSV: settings, widths of columns, the log, the sample, the licences.
//!
//! One that cannot be read counts as empty. Nobody loses anything with it.

use std::fmt;
use std::path::{Path, PathBuf};

use nomangle_core::Layout;
use serde::{Deserialize, Serialize};

use crate::folder::Place;
use crate::home::Home;
use crate::names::numbered;
use crate::own::{NotKept, Own, with_end};
use crate::texts::Words;
use crate::world::{Lang, World};

const SETTINGS: &str = "settings.json";
const LAYOUTS: &str = "layouts.json";
const LICENCES: &str = "licences.txt";
const LOG: &str = "log.txt";
/// "Remove" deletes these.
pub(crate) const OURS: [&str; 4] = [SETTINGS, LAYOUTS, LICENCES, LOG];

const MOST_LAYOUTS: usize = 200;
const LONGEST_LOG: u64 = 1_000_000;

const ALL_LICENCES: &str = include_str!("../../../THIRD-PARTY.txt");

/// The price list of an invented shop.
fn sample(lang: Lang) -> &'static [u8] {
    match lang {
        Lang::En => include_bytes!("../../../sample/sample-products.csv"),
        Lang::Ar => include_bytes!("../../../sample/sample-products-ar.csv"),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None`: nobody has chosen one, so it is the one of Windows.
    pub language: Option<Lang>,
    /// Where our window stood last time.
    pub place: Option<Place>,
    /// This person has seen a list of changes before, so it needs no explanation any more.
    pub knows_the_list: bool,
}

/// One line of the log: the state, and then only `word=number` or `word=code`. There is no room in it for a name or a value, so a person can send the log
/// with a question.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Logged {
    /// A CSV was opened.
    Opened {
        rows: usize,
        columns: usize,
    },
    /// The workbook was saved, and the CSV holds everything already.
    Nothing,
    /// The workbook was saved, and this is new against the CSV on the disk.
    Changes {
        changed: usize,
        added: usize,
        removed: usize,
        unclear: usize,
    },
    Written,
    Undone,
    /// `Refused::code` or `Stop::code`
    Stopped(&'static str),
}

impl fmt::Display for Logged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Logged::Opened { rows, columns } => write!(f, "opened rows={rows} columns={columns}"),
            Logged::Nothing => write!(f, "nothing"),
            Logged::Changes {
                changed,
                added,
                removed,
                unclear,
            } => write!(
                f,
                "changes changed={changed} added={added} removed={removed} unclear={unclear}"
            ),
            Logged::Written => write!(f, "written"),
            Logged::Undone => write!(f, "undone"),
            Logged::Stopped(code) => write!(f, "stopped why={code}"),
        }
    }
}

fn layout_in(layouts: &[(String, Layout)], key: &str) -> Layout {
    let layout = layouts.iter().find(|(titles, _)| titles == key);
    layout.map(|(_, layout)| layout.clone()).unwrap_or_default()
}

impl<W: World> Home<'_, W> {
    pub fn settings(&self) -> Settings {
        Own(self.0).json_or_nothing(&self.path(SETTINGS))
    }

    /// Another window of ours can have changed the other one of the two, so they are read again. When that is not possible at the moment, nothing is
    /// written, or it would be forgotten.
    pub fn change_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<(), NotKept> {
        let (own, path) = (Own(self.0), self.path(SETTINGS));
        let before: Settings = own.read_json(&path)?.unwrap_or_default();
        let mut settings = before;
        change(&mut settings);
        if settings == before {
            return Ok(());
        }
        own.make_folder(&self.0.home())?;
        own.keep_json(&path, &settings)
    }

    /// Widths, hidden columns and fixed rows of the last workbook with these titles. `key`: `nomangle_core::layout_key`.
    pub fn layout(&self, key: &str) -> Layout {
        let layouts: Vec<(String, Layout)> = Own(self.0).json_or_nothing(&self.path(LAYOUTS));
        layout_in(&layouts, key)
    }

    /// An empty layout: "Forget this". The one that was not used for the longest time goes when there are too many.
    pub fn keep_layout(&self, key: &str, layout: &Layout) -> Result<(), NotKept> {
        let (own, path) = (Own(self.0), self.path(LAYOUTS));
        // the titles as a fingerprint, and the layout. The newest is the last one
        let layouts: Option<Vec<(String, Layout)>> = own.read_json(&path)?;
        let mut layouts = layouts.unwrap_or_default();
        if layout_in(&layouts, key) == *layout {
            return Ok(());
        }
        layouts.retain(|(titles, _)| titles != key);
        if *layout != Layout::default() {
            layouts.push((key.into(), layout.clone()));
        }
        layouts.drain(..layouts.len().saturating_sub(MOST_LAYOUTS));
        own.keep_json(&path, &layouts)
    }

    /// Nobody waits for this line, so an error is no reason to stop anything.
    pub fn log(&self, event: Logged) {
        let path = self.path(LOG);
        let _ = self
            .0
            .append(&path, &format!("{} {event}\r\n", self.0.now()));
        if self
            .0
            .stamp(&path)
            .is_ok_and(|stamp| stamp.size > LONGEST_LOG)
        {
            let _ = self.halve_the_log();
        }
    }

    fn halve_the_log(&self) -> Result<(), NotKept> {
        let (own, path) = (Own(self.0), self.path(LOG));
        let log = own.or_why(self.0.read(&path), &path)?;
        let newer = &log[log.len() / 2..];
        // the first line of it is cut in the middle
        let lines = newer
            .iter()
            .position(|byte| *byte == b'\n')
            .map(|end| &newer[end + 1..]);
        own.keep(&path, lines.unwrap_or_default())
    }

    /// The sample for a first try, in the language of the window. While nobody has changed the last one it is opened again.
    pub fn sample(&self, w: Words) -> Result<PathBuf, NotKept> {
        let (own, home) = (Own(self.0), self.0.home());
        let (name, data) = (w.t("sample.file", &[]), sample(w.0));
        let path = |number| home.join(numbered(&name, number));
        let mut there = (1..).map(path).take_while(|path| self.0.there(path));
        if let Some(untouched) = there.find(|path| self.holds(path, data)) {
            return Ok(untouched);
        }
        own.make_folder(&home)?;
        let temp = with_end(&path(1), ".tmp");
        own.fresh(&temp, data)?;
        own.move_to_free(&temp, |number| Some(path(number)))
    }

    fn holds(&self, path: &Path, data: &[u8]) -> bool {
        self.0.read(path).is_ok_and(|there| there == data)
    }

    /// A sample that somebody has changed is a CSV like every other, so it stays.
    pub(crate) fn remove_untouched_samples(&self) -> Result<(), NotKept> {
        for path in Own(self.0)
            .names(&self.0.home())?
            .iter()
            .map(|name| self.path(name))
        {
            let is_csv = path.extension().is_some_and(|end| end == "csv");
            if is_csv
                && Lang::ALL
                    .iter()
                    .any(|lang| self.holds(&path, sample(*lang)))
            {
                Own(self.0).remove(&path)?;
            }
        }
        Ok(())
    }

    /// Writes the licences of all parts down, so that a person can read them. -> where they are
    pub fn licences(&self) -> Result<PathBuf, NotKept> {
        let path = self.path(LICENCES);
        Own(self.0).make_folder(&self.0.home())?;
        Own(self.0).keep(&path, ALL_LICENCES.as_bytes())?;
        Ok(path)
    }
}
