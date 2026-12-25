//! Everything that only the PC can do. On Windows it is real; in the tests it is a small world in memory in which files are locked, vanish and change.

use std::io;
use std::path::{Path, PathBuf};

use nomangle_core::{Alphabet, Disk, Region};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ar,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Ar];
    /// Each language by the name that its readers know, never translated.
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ar => "العربية",
        }
    }
}

/// The clock of the PC, as the person sees it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Moment {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// Why a file could not be read or written, after all tries. Each one has its own sentence.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trouble {
    Gone,
    ReadOnly,
    NoRight,
    InUse,
    Full,
    Network,
    Protected, // Windows guards this folder against unknown programs
    Other(i32),
}

/// Does anybody still have the workbook?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held {
    Yes,
    No,
    Unknown,
}

pub trait World: Disk {
    /// `%USERPROFILE%\NoMangle`, or `NOMANGLE_HOME`.
    fn home(&self) -> PathBuf;
    fn now(&self) -> Moment;
    fn language(&self) -> Lang;
    fn region(&self) -> Region;
    fn system_alphabet(&self) -> Option<Alphabet>;
    fn trouble(&self, error: &io::Error, path: &Path) -> Trouble;
    /// Both paths name the same file, also with other letters, a short name or a drive letter for a network folder.
    fn same_file(&self, one: &Path, other: &Path) -> bool;
    /// Passes the mark "from the internet" on. Never takes it away.
    fn pass_mark(&self, from: &Path, to: &Path) -> bool;
    /// The program that Windows opens for .xlsx, by the name that a person knows. `None`: there is none.
    fn program(&self) -> Option<String>;
    fn held(&self, workbook: &Path) -> Held;
    /// Only one program of ours works on a CSV at a time. True: it is ours now, until `release` or the end of the program. False: another one has it.
    fn claim(&self, csv: &Path) -> bool;
    fn release(&self, csv: &Path);
    fn size_of(&self, folder: &Path) -> u64;
}
