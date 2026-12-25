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
    Network,    // the drive or the network with this file is gone
    Cloud,      // only in the cloud, and it could not be fetched
    Protected,  // Windows guards this folder against unknown programs
    OwnRights, // only from `swap`: the CSV has rights of its own, and the new file would not get them
    SecondName, // only from `swap`: the file has a second name (hard link), and that one would keep the old content
    Other(i32), // the number that Windows gave
}

/// Does anybody still have the workbook?
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Held {
    Yes,
    No,
    Unknown,
}

/// What Windows says about a file without opening it. Two different ones mean: look into the file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stamp {
    pub size: u64,
    pub changed: Moment, // for the person
    pub exact: u64,      // the same time as Windows keeps it
    pub read_only: bool,
}

/// Where the .exe stands. An entry in "Open with" needs a place that stays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stands {
    Firm,
    Downloads,
    Temporary, // started inside a .zip, for example: never an entry from here
}

/// The seven steps of [`Disk`] are for the CSV and everything that must never be half written. The rest is here.
pub trait World: Disk {
    /// `%USERPROFILE%\NoMangle`, or `NOMANGLE_HOME`. It may not be there yet.
    fn home(&self) -> PathBuf;
    fn now(&self) -> Moment;
    /// The one of Windows: Arabic for every Arabic, else English. What the person has chosen stands in `settings.json`.
    fn language(&self) -> Lang;
    fn region(&self) -> Region;
    fn system_alphabet(&self) -> Option<Alphabet>;
    /// `error` came from one of these functions or from [`Disk`], for this path.
    fn trouble(&self, error: &io::Error, path: &Path) -> Trouble;
    /// Both paths name the same file, also with other letters, a short name or a drive letter for a network folder.
    /// When one of them is not there: the same letters, large or small.
    fn same_file(&self, one: &Path, other: &Path) -> bool;
    fn stamp(&self, file: &Path) -> io::Result<Stamp>;
    /// The program that has this file open, by the name that a person knows. `None`: nobody, or Windows does not tell.
    fn holder(&self, file: &Path) -> Option<String>;
    /// Passes the mark "from the internet" on. Never takes it away. True: there was one.
    fn pass_mark(&self, from: &Path, to: &Path) -> bool;
    /// The program that Windows opens for .xlsx, by the name that a person knows. `None`: there is none.
    fn program(&self) -> Option<String>;
    fn held(&self, workbook: &Path) -> Held;
    /// Only one program of ours works on a CSV at a time. True: it is ours now, until `release` or the end of the program. False: another one has it.
    fn claim(&self, csv: &Path) -> bool;
    fn release(&self, csv: &Path);

    /// With all folders above it. Nothing happens when it is there.
    fn make_folder(&self, folder: &Path) -> io::Result<()>;
    /// Files and folders in this folder, in any order. No folder: an error.
    fn names(&self, folder: &Path) -> io::Result<Vec<String>>;
    /// With everything in it. Only ever called for a folder below `home`.
    fn remove_folder(&self, folder: &Path) -> io::Result<()>;
    /// All bytes below it. 0 when it is not there.
    fn size_of(&self, folder: &Path) -> u64;
    /// Puts `text` at the end of a file and makes the file when it is not there. Two windows may do it at the same time. Only for `log.txt`.
    fn append(&self, file: &Path, text: &str) -> io::Result<()>;

    /// The path with which the program was started.
    fn exe(&self) -> PathBuf;
    fn stands(&self) -> Stands;
    /// Is our entry in "Open with" there, and does it start this .exe?
    fn open_with(&self) -> bool;
    /// Makes the five entries for this person, or takes exactly these five away. Nothing happens when it is so already.
    fn set_open_with(&self, on: bool) -> io::Result<()>;
}
