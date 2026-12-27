//! The backup, the writing and the way back. Chapter 13 of `docs/core.md`.
//!
//! The order of the steps is the rule. Whatever breaks off, and wherever:
//! - the CSV is the complete old file or the complete new one, never half of one;
//! - a complete copy of the old file exists before the new one gets its name;
//! - what another program wrote into the CSV is never lost, also when it came in the last moment.
//!
//! Nothing is ever written into the CSV itself: always into a new file beside it, and then that
//! one gets the name.

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::table::fingerprint;

/// So many backups of one CSV stay, and always the very first one.
const KEEP: usize = 20;
/// Beside the CSV, and only while it is written. OneDrive leaves files with .tmp at the end alone.
const NEW: &str = ".nomangle.tmp";
const OLD: &str = ".nomangle-old.tmp";
const STATE: &str = "state.json";

/// The steps on the disk. A trait, so that a test can break off at every one of them.
pub trait Disk {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
    /// Writes a file down to the disk. An error when there is one with this name.
    fn new_file(&self, path: &Path, data: &[u8]) -> io::Result<()>;
    /// `new` gets the name `csv`, and the file that had it is called `old` from then on.
    fn swap(&self, new: &Path, csv: &Path, old: &Path) -> io::Result<()>;
    /// `temp` gets the name `path`. An error when there is a file with this name.
    fn place(&self, temp: &Path, path: &Path) -> io::Result<()>;
    /// `temp` gets the name `path`, whatever was there. Only for files of our own, like `state.json`.
    fn over(&self, temp: &Path, path: &Path) -> io::Result<()>;
    fn there(&self, path: &Path) -> bool;
    fn remove(&self, path: &Path) -> io::Result<()>;
}

/// So a desk can borrow the disk from somebody who needs it for more than this one CSV.
impl<D: Disk + ?Sized> Disk for &D {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        (**self).read(path)
    }
    fn new_file(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        (**self).new_file(path, data)
    }
    fn swap(&self, new: &Path, csv: &Path, old: &Path) -> io::Result<()> {
        (**self).swap(new, csv, old)
    }
    fn place(&self, temp: &Path, path: &Path) -> io::Result<()> {
        (**self).place(temp, path)
    }
    fn over(&self, temp: &Path, path: &Path) -> io::Result<()> {
        (**self).over(temp, path)
    }
    fn there(&self, path: &Path) -> bool {
        (**self).there(path)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        (**self).remove(path)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Backup {
    pub file: String,
    pub sha256: String,
    /// What the list of versions shows: the time and the number of changes. It is only kept here.
    pub about: Option<String>,
}

/// `state.json`. The three texts that name a CSV are its SHA-256.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct State {
    /// What the CSV holds, as far as we know.
    pub last: Option<String>,
    /// What we are writing now. After a break it says what to look for.
    pub next: Option<String>,
    /// The oldest first.
    pub backups: Vec<Backup>,
}

/// Why nothing was written, or nothing can be said about what was.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    CsvChanged,
    CsvGone,
    NoBackup,
    CannotWrite,
    CsvInUse,
    CsvLost,
    CheckAfter,
    /// The swap worked, and then the CSV could not be read. `write` with the same bytes looks once more.
    NotReadAgain,
    NothingToUndo,
    BackupChanged,
}

impl Stop {
    /// The name of its sentence in `texts.csv`, behind `no.`.
    pub fn code(self) -> &'static str {
        match self {
            Stop::CsvChanged => "csv-changed",
            Stop::CsvGone => "csv-gone",
            Stop::NoBackup => "no-backup",
            Stop::CannotWrite => "cannot-write",
            Stop::CsvInUse => "csv-in-use",
            Stop::CsvLost => "csv-lost",
            Stop::CheckAfter => "check-after",
            Stop::NotReadAgain => "not-read-again",
            Stop::NothingToUndo => "nothing-to-undo",
            Stop::BackupChanged => "backup-changed",
        }
    }
}

/// The folder that NoMangle has for one CSV: what the CSV must hold, and its backups.
pub struct Desk<D: Disk> {
    pub disk: D,
    pub folder: PathBuf,
    pub csv: PathBuf,
    pub state: State,
}

impl<D: Disk> Desk<D> {
    /// A person opens the CSV, and `data` is what stands there now. Backups from earlier days stay.
    /// `NoBackup`: the folder cannot be written, or its `state.json` cannot be read just now.
    pub fn open(disk: D, folder: &Path, csv: &Path, data: &[u8]) -> Result<Desk<D>, Stop> {
        let mut desk = Desk::empty(disk, folder, csv);
        desk.recover()?;
        desk.state.last = Some(fingerprint(data));
        desk.state.next = None;
        desk.save().map_err(|_| Stop::NoBackup)?;
        Ok(desk)
    }

    /// At every start, for every CSV that has a folder. After a break it finds out how far we came.
    /// `None`: there is no `state.json`, or a damaged one. `NoBackup`: it cannot be read just now.
    pub fn load(disk: D, folder: &Path, csv: &Path) -> Result<Option<Desk<D>>, Stop> {
        let mut desk = Desk::empty(disk, folder, csv);
        let is_known = desk.recover()?;
        Ok(is_known.then_some(desk))
    }

    /// The nine steps of 13.1. False: the CSV holds this already, so there was nothing to do.
    pub fn write(&mut self, new: &[u8], about: Option<String>) -> Result<bool, Stop> {
        let old = self.disk.read(&self.csv).map_err(|_| {
            // the last try has written it, and it is still held
            let is_there = self.state.next == Some(fingerprint(new));
            match is_there && self.disk.there(&self.csv) {
                true => Stop::NotReadAgain,
                false => self.in_use_or(Stop::CsvGone),
            }
        })?;
        let sha256 = fingerprint(&old);
        if self.state.next.as_ref() == Some(&sha256) {
            // it could not be read again the last time, or somebody else's file stood there for a moment: the CSV is right
            self.finish();
        }
        if self.state.last.as_ref() != Some(&sha256) {
            return Err(Stop::CsvChanged);
        }
        if new == old {
            return Ok(false);
        }
        self.tidy();
        if self.disk.there(&self.beside(OLD)) {
            // it must be gone, or nobody knows later which of the two files it is
            return Err(Stop::CannotWrite);
        }
        let backed_up = self.back_up(&old, sha256, about);
        if backed_up.and_then(|()| self.announce(new)).is_err() {
            self.state.next = None;
            return Err(Stop::NoBackup);
        }
        if self.write_fresh(&self.beside(NEW), new).is_err() {
            return Err(self.nothing_written(Stop::CannotWrite));
        }
        self.swap(&old, new)?;
        self.check(&old, new)?;
        let _ = self.disk.remove(&self.beside(OLD)); // the next start does it again
        self.finish();
        Ok(true)
    }

    /// The numbers of the backups that `undo` can bring back, the newest first. Those that are the
    /// same as the CSV are left out.
    pub fn versions(&self) -> Vec<usize> {
        let backups = self.state.backups.iter().enumerate().rev();
        backups
            .filter(|(_, backup)| Some(&backup.sha256) != self.state.last.as_ref())
            .map(|(number, _)| number)
            .collect()
    }

    /// Brings back one of the versions, or the newest one. The file that goes becomes a backup too,
    /// so a second `undo` brings it back.
    pub fn undo(&mut self, which: Option<usize>, about: Option<String>) -> Result<bool, Stop> {
        let mut versions = self.versions().into_iter();
        let version = versions.find(|version| which.is_none_or(|which| which == *version));
        let backup = version.and_then(|version| self.state.backups.get(version));
        let backup = backup.ok_or(Stop::NothingToUndo)?;
        let old = self.read_backup(backup);
        self.write(&old.map_err(|_| Stop::BackupChanged)?, about)
    }

    /// Only when the person asks for it, after `CheckAfter` or `CsvLost`: the file from before gets
    /// back into its place, the one that is `last`. What stands there now is kept as one more backup.
    pub fn put_back(&mut self, about: Option<String>) -> Result<bool, Stop> {
        let last = self.state.last.clone();
        let copies = self.state.backups.iter().rev();
        let mut copies = copies.filter(|backup| Some(&backup.sha256) == last.as_ref());
        let old = copies.find_map(|backup| self.read_backup(backup).ok());
        let old = old.ok_or(Stop::BackupChanged)?;
        let now = self.bring_home().and_then(|()| self.disk.read(&self.csv));
        let now = now.map_err(|_| self.in_use_or(Stop::CsvLost))?;
        self.state.last = Some(fingerprint(&now));
        self.state.next = None;
        self.tidy();
        let result = self.write(&old, about);
        if result.is_err() {
            self.state.last = last; // who asks again means the same file
        }
        result
    }

    fn empty(disk: D, folder: &Path, csv: &Path) -> Desk<D> {
        Desk {
            disk,
            folder: folder.into(),
            csv: csv.into(),
            state: State::default(),
        }
    }

    /// False: there is no `state.json`, or a damaged one.
    fn recover(&mut self) -> Result<bool, Stop> {
        let Some(state) = self.read_state()? else {
            return Ok(false);
        };
        self.state = state;
        if self.state.next.is_some() {
            let now = self.bring_home().and_then(|()| self.disk.read(&self.csv));
            let now = now.map_err(|_| self.in_use_or(Stop::CsvLost))?;
            let now = Some(fingerprint(&now));
            if now == self.state.next {
                self.finish();
            } else if now == self.state.last {
                self.state.next = None;
                let _ = self.save(); // the next start does it again
            }
            // else another program wrote it: `write` says so, and `put_back` can help
        }
        self.tidy();
        Ok(true)
    }

    /// `None`: there is none, or a damaged one.
    fn read_state(&self) -> Result<Option<State>, Stop> {
        let path = self.folder.join(STATE);
        let data = match self.disk.read(&path) {
            Ok(data) => data,
            // another program holds it: who goes on with an empty list forgets all backups
            Err(_) if self.disk.there(&path) => return Err(Stop::NoBackup),
            Err(_) => return Ok(None),
        };
        // a name that is not ours counts as damage: what is called a backup is removed one day
        let is_ours = |backup: &Backup| number_of(&backup.file).is_some();
        let state: Option<State> = serde_json::from_slice(&data).ok();
        Ok(state.filter(|state| state.backups.iter().all(is_ours)))
    }

    /// The state gets its name when it is complete, so it is never half.
    fn save(&self) -> io::Result<()> {
        let temp = self.folder.join(format!("{STATE}.tmp"));
        self.write_fresh(&temp, &serde_json::to_vec(&self.state)?)?;
        self.disk.over(&temp, &self.folder.join(STATE))
    }

    /// A new file, read again and compared. What a break left under this name goes first.
    fn write_fresh(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        if self.disk.there(path) {
            self.disk.remove(path)?;
        }
        self.disk.new_file(path, data)?;
        if self.disk.read(path)? != data {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(())
    }

    /// Step 2: what stands there now becomes a backup.
    fn back_up(&mut self, old: &[u8], sha256: String, about: Option<String>) -> io::Result<()> {
        let newest = self.state.backups.last();
        if !newest.is_some_and(|newest| self.holds(newest, &sha256)) {
            return self.keep(old, sha256, about);
        }
        // from the last try, which was stopped. One copy is enough
        if let Some(newest) = self.state.backups.last_mut() {
            newest.about = about;
        }
        Ok(())
    }

    /// Step 3: "I am writing this now".
    fn announce(&mut self, new: &[u8]) -> io::Result<()> {
        self.state.next = Some(fingerprint(new));
        self.save()
    }

    /// One more backup. It gets its name when it is complete, so a file called backup-... is never
    /// half, and none is ever written over.
    fn keep(&mut self, data: &[u8], sha256: String, about: Option<String>) -> io::Result<()> {
        let names = self.state.backups.iter().map(|backup| &backup.file);
        let highest = names.filter_map(|name| number_of(name)).max();
        let mut number = highest.map_or(1, |highest| u64::from(highest) + 1);
        while self.disk.there(&self.folder.join(name_of(number))) {
            // from a break, or the state was lost: it stays, although nobody knows it
            number += 1;
        }
        let file = name_of(number);
        let temp = self.folder.join(format!("{file}.tmp"));
        self.write_fresh(&temp, data)?;
        self.disk.place(&temp, &self.folder.join(&file))?;
        self.state.backups.push(Backup {
            file,
            sha256,
            about,
        });
        Ok(())
    }

    /// Does this backup hold the file with this fingerprint, and is it still in order?
    fn holds(&self, backup: &Backup, sha256: &str) -> bool {
        backup.sha256 == sha256 && self.read_backup(backup).is_ok()
    }

    /// Only while it holds what was kept: somebody may have opened it in Excel and saved it.
    fn read_backup(&self, backup: &Backup) -> io::Result<Vec<u8>> {
        let data = self.disk.read(&self.folder.join(&backup.file))?;
        if fingerprint(&data) != backup.sha256 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(data)
    }

    /// Steps 5 and 6: still nobody else? Then the new file gets the name, in one step.
    fn swap(&mut self, old: &[u8], new: &[u8]) -> Result<(), Stop> {
        let (temp, aside) = (self.beside(NEW), self.beside(OLD));
        let swapped = match self.disk.read(&self.csv) {
            Ok(now) if now != old => return Err(self.nothing_written(Stop::CsvChanged)),
            Ok(_) => Some(self.disk.swap(&temp, &self.csv, &aside)),
            Err(_) => None,
        };
        if let Some(Ok(())) = swapped {
            return Ok(());
        }
        // it can fail half way, and then no file has the name of the CSV
        match self.bring_home().and_then(|()| self.disk.read(&self.csv)) {
            Ok(now) if now == new => Ok(()), // an error, and the new one is there all the same
            Err(_) if !self.disk.there(&self.csv) => Err(Stop::CsvLost),
            // it is there, and nobody knows which one of the two it is: the next start looks
            Err(_) if swapped.is_some() => {
                self.tidy();
                Err(Stop::CsvInUse)
            }
            _ => Err(self.nothing_written(Stop::CsvInUse)),
        }
    }

    /// This writing is over, and the CSV is what it was. Without the note the next start would take it for one that broke off, and bring a CSV back that somebody has
    /// moved or deleted in the meantime.
    fn nothing_written(&mut self, stop: Stop) -> Stop {
        self.tidy();
        self.state.next = None;
        let _ = self.save();
        stop
    }

    /// Steps 7 and 8: does the CSV hold the new file, and is the file that went the one that we saw?
    fn check(&mut self, old: &[u8], new: &[u8]) -> Result<(), Stop> {
        let read = |path: &Path| self.disk.read(path).map_err(|_| Stop::NotReadAgain);
        if read(&self.csv)? != new {
            return Err(Stop::CheckAfter);
        }
        let aside = self.beside(OLD);
        if self.disk.there(&aside) && read(&aside)? != old {
            // another program wrote between step 5 and the swap
            self.give_back().map_err(|_| Stop::CheckAfter)?;
            return Err(self.nothing_written(Stop::CsvChanged));
        }
        Ok(())
    }

    /// The file of the other program gets its name back, and ours goes.
    fn give_back(&mut self) -> io::Result<()> {
        let swapped = (self.disk).swap(&self.beside(OLD), &self.csv, &self.beside(NEW));
        if swapped.is_err() && self.disk.there(&self.csv) {
            // ours is still there, and `tidy` makes a backup of the other one
            return swapped;
        }
        self.bring_home()?;
        self.tidy();
        Ok(())
    }

    /// When no file has the name of the CSV, because a swap broke off in the middle, the file that
    /// had it gets it back: whatever it holds, with its rights and its date of birth. Only when that
    /// one is gone too our copy is written, and it gets the name when it is complete.
    fn bring_home(&self) -> io::Result<()> {
        let aside = self.beside(OLD);
        if self.disk.there(&self.csv) {
            return Ok(());
        }
        if self.disk.there(&aside) {
            return self.disk.place(&aside, &self.csv);
        }
        let newest = self.state.backups.last().ok_or(io::ErrorKind::NotFound)?;
        let temp = self.beside(NEW);
        self.write_fresh(&temp, &self.read_backup(newest)?)?;
        self.disk.place(&temp, &self.csv)
    }

    /// Step 9: the CSV is right. The state gets to know it, and backups that are too many go.
    fn finish(&mut self) {
        self.tidy();
        self.state.last = self.state.next.take();
        let backups = &mut self.state.backups;
        let mut newest = backups.split_off(backups.len().min(1));
        let away: Vec<Backup> = newest.drain(..newest.len().saturating_sub(KEEP)).collect();
        backups.append(&mut newest);
        // An error changes nothing: the CSV is right, and the next start sees it by its fingerprint
        if self.save().is_ok() {
            for backup in away {
                let _ = self.disk.remove(&self.folder.join(backup.file));
            }
        }
    }

    /// The two files beside the CSV go. What cannot be removed now goes at the next start.
    fn tidy(&mut self) {
        let _ = self.remove_both();
    }

    /// The old one holds what stood in the CSV in the last moment before the swap. When that is in
    /// none of our backups, another program wrote it, and it becomes one.
    fn remove_both(&mut self) -> io::Result<()> {
        let (temp, aside) = (self.beside(NEW), self.beside(OLD));
        if self.disk.there(&temp) {
            self.disk.remove(&temp)?;
        }
        if self.disk.there(&aside) {
            let data = self.disk.read(&aside)?;
            let sha256 = fingerprint(&data);
            let mut backups = self.state.backups.iter();
            if !backups.any(|backup| self.holds(backup, &sha256)) {
                self.keep(&data, sha256, None)?;
                self.save()?;
            }
            self.disk.remove(&aside)?;
        }
        Ok(())
    }

    fn beside(&self, end: &str) -> PathBuf {
        let mut name = self.csv.clone().into_os_string();
        name.push(end);
        name.into()
    }

    /// The CSV could not be read. When it is there, another program holds it.
    fn in_use_or(&self, gone: Stop) -> Stop {
        if self.disk.there(&self.csv) {
            Stop::CsvInUse
        } else {
            gone
        }
    }
}

fn name_of(number: u64) -> String {
    format!("backup-{number:04}.csv")
}

/// `backup-0007.csv` is number 7. `None`: we never gave this name.
fn number_of(file: &str) -> Option<u32> {
    let number = file.strip_prefix("backup-")?.strip_suffix(".csv")?;
    number.parse().ok()
}
