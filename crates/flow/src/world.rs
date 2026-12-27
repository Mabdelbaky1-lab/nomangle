//! Everything that only the PC can do. On Windows it is real; in the tests it is a small world in memory in which files are locked, vanish and change.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use nomangle_core::{Alphabet, Disk, Region};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Moment {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Moment {
    /// `14:32`
    pub fn clock(self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
    /// The number of its day: one more for each day of the calendar.
    pub fn day_number(self) -> i64 {
        // Count from March, so the day that is not always there is the last one of its year.
        let (month, year) = match self.month {
            1 | 2 => (i64::from(self.month) + 9, i64::from(self.year) - 1),
            _ => (i64::from(self.month) - 3, i64::from(self.year)),
        };
        let leap_days = year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
        year * 365 + leap_days + (month * 153 + 2).div_euclid(5) + i64::from(self.day)
    }
}

/// `2026-12-25T07:14:05`: in our files and in the log.
impl fmt::Display for Moment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Moment {
            year,
            month,
            day,
            hour,
            minute,
            second,
        } = self;
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}"
        )
    }
}

impl FromStr for Moment {
    type Err = NoMoment;

    fn from_str(text: &str) -> Result<Moment, NoMoment> {
        let (date, time) = text.split_once('T').ok_or(NoMoment)?;
        let [year, month, day] = numbers(date, '-').ok_or(NoMoment)?;
        let [hour, minute, second] = numbers(time, ':').ok_or(NoMoment)?;
        let small = |number: u16, from, to| {
            let number = u8::try_from(number).map_err(|_| NoMoment)?;
            (from..=to)
                .contains(&number)
                .then_some(number)
                .ok_or(NoMoment)
        };
        Ok(Moment {
            year,
            month: small(month, 1, 12)?,
            day: small(day, 1, 31)?,
            hour: small(hour, 0, 23)?,
            minute: small(minute, 0, 59)?,
            second: small(second, 0, 59)?,
        })
    }
}

fn numbers(text: &str, sign: char) -> Option<[u16; 3]> {
    let parts: Vec<u16> = text
        .split(sign)
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    parts.try_into().ok()
}

/// This text is no time that we wrote.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NoMoment;

impl fmt::Display for NoMoment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("no time like 2026-12-25T07:14:05")
    }
}

impl std::error::Error for NoMoment {}

impl From<Moment> for String {
    fn from(moment: Moment) -> String {
        moment.to_string()
    }
}

impl TryFrom<String> for Moment {
    type Error = NoMoment;

    fn try_from(text: String) -> Result<Moment, NoMoment> {
        text.parse()
    }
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
    Private, // only before `swap`: Windows shows new files in this folder to our package alone, and everybody else would still see the old CSV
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

/// Where the .exe stands. An entry in the right-click menu needs a place that stays.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stands {
    Firm,
    Downloads,
    Temporary, // started inside a .zip, for example: never an entry from here
    Store, // from the Microsoft Store: Windows has installed it, shows the entry itself, and takes the program away again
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
    /// When one of them is not there: the same letters, large or small. In some folders `List.csv` and `list.csv` are two files.
    fn same_file(&self, one: &Path, other: &Path) -> bool;
    fn stamp(&self, file: &Path) -> io::Result<Stamp>;
    /// The program that has this file open, by the name that a person knows. `None`: nobody, or Windows does not tell.
    fn holder(&self, file: &Path) -> Option<String>;
    /// Passes the mark "from the internet" on. Never takes it away. True: there was one.
    fn pass_mark(&self, from: &Path, to: &Path) -> bool;
    /// The program that Windows opens for .xlsx, by the name that a person knows. `None`: there is none.
    fn program(&self) -> Option<String>;
    fn held(&self, workbook: &Path) -> Held;
    /// Only one program of ours works on a CSV at a time. True: it is ours now, until `release` or the end of the program, also when it was ours already.
    /// False: another one has it. By the letters of the path, so also for a file that is not there yet; large or small ones, except in a folder where that makes two files.
    fn claim(&self, csv: &Path) -> bool;
    /// Nothing happens when it is not ours.
    fn release(&self, csv: &Path);

    /// Does Windows show a new file in this folder to our program alone? That is so below `AppData` for a program from the Store. Nothing is made here.
    fn is_private(&self, folder: &Path) -> bool;

    /// With all folders above it. Nothing happens when it is there.
    fn make_folder(&self, folder: &Path) -> io::Result<()>;
    /// Files and folders in this folder, in any order. No folder: an error.
    fn names(&self, folder: &Path) -> io::Result<Vec<String>>;
    /// With everything in it. Only ever called for a folder below `home`, or for `home` itself when it is empty.
    fn remove_folder(&self, folder: &Path) -> io::Result<()>;
    /// All bytes below it. 0 when it is not there.
    fn size_of(&self, folder: &Path) -> u64;
    /// Puts `text` at the end of a file and makes the file when it is not there. Two windows may do it at the same time. Only for `log.txt`.
    fn append(&self, file: &Path, text: &str) -> io::Result<()>;

    /// The path with which the program was started.
    fn exe(&self) -> PathBuf;
    fn stands(&self) -> Stands;
    /// Is our entry in the right-click menu there, and does it start this .exe?
    fn has_menu_entry(&self) -> bool;
    /// Is there one more entry that is not ours to change? The .exe from GitHub makes one, and the program from the Store can only see it.
    fn has_another_entry(&self) -> bool;
    /// Makes the entry for this person, or takes it away again. Nothing happens when it is so already.
    fn set_menu_entry(&self, on: bool) -> io::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> i64 {
        let moment: Moment = format!("{text}T12:00:00").parse().unwrap();
        moment.day_number()
    }

    #[test]
    fn days_are_counted_by_the_calendar() {
        for (one, next) in [
            ("2026-12-31", "2027-01-01"),
            ("2026-02-28", "2026-03-01"),
            ("2028-02-28", "2028-02-29"),
            ("2028-02-29", "2028-03-01"),
            ("2100-02-28", "2100-03-01"),
            ("2000-02-29", "2000-03-01"),
        ] {
            assert_eq!(day(next) - day(one), 1, "{one}");
        }
        assert_eq!(day("2027-12-25") - day("2026-12-25"), 365);
        assert_eq!(day("2400-01-01") - day("2000-01-01"), 146_097);
    }

    #[test]
    fn a_time_is_written_and_read_again() {
        let text = "2026-12-05T07:04:09";
        let moment: Moment = text.parse().unwrap();
        assert_eq!(moment.to_string(), text);
        assert_eq!(serde_json::to_string(&moment).unwrap(), format!("{text:?}"));
        for bad in [
            "",
            "2026-12-05",
            "2026-12-05 07:04:09",
            "2026-13-05T07:04:09",
            "2026-12-05T24:04:09",
            "2026-12-05T07:04",
            "2026-12-05T07:04:09:10",
            "2026-12-00T07:04:09",
            "2026-12-05T07:-4:09",
        ] {
            assert_eq!(bad.parse::<Moment>(), Err(NoMoment), "{bad}");
        }
    }
}
