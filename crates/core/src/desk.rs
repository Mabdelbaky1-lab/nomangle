//! `CORE.md`, chapter 13. Backup, writing, undo

use crate::*;

pub trait Disk {
    fn read(&self, path: &std::path::Path) -> std::io::Result<Vec<u8>>;
    fn new_file(&self, path: &std::path::Path, data: &[u8]) -> std::io::Result<()>; // fails when it is there
    fn swap(
        &self,
        new: &std::path::Path,
        csv: &std::path::Path,
        old: &std::path::Path,
    ) -> std::io::Result<()>;
    fn place(&self, temp: &std::path::Path, path: &std::path::Path) -> std::io::Result<()>; // fails when path is there
    fn over(&self, temp: &std::path::Path, path: &std::path::Path) -> std::io::Result<()>; // only for state.json
    fn there(&self, path: &std::path::Path) -> bool;
    fn remove(&self, path: &std::path::Path) -> std::io::Result<()>;
}
#[derive(Clone, PartialEq, Debug)]
pub struct Backup {
    pub file: String,
    pub sha256: String,
    pub about: Option<String>,
} // about: time and number of changes, for the list
#[derive(Clone, PartialEq, Debug, Default)]
pub struct State {
    pub last: Option<String>,
    pub next: Option<String>,
    pub backups: Vec<Backup>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    CsvChanged,
    CsvGone,
    NoBackup,
    CannotWrite,
    CsvInUse,
    CsvLost,
    CheckAfter,
    NothingToUndo,
    BackupChanged,
}
pub struct Desk<D: Disk> {
    pub disk: D,
    pub folder: std::path::PathBuf,
    pub csv: std::path::PathBuf,
    pub state: State,
}

impl<D: Disk> Desk<D> {
    /// A person opens the CSV. NoBackup: the folder cannot be written
    pub fn open(
        disk: D,
        folder: &std::path::Path,
        csv: &std::path::Path,
        data: &[u8],
    ) -> Result<Desk<D>, Stop> {
        todo!()
    } // a person opens the CSV
    /// At every start. None: no state.json, or a damaged one
    pub fn load(
        disk: D,
        folder: &std::path::Path,
        csv: &std::path::Path,
    ) -> Result<Option<Desk<D>>, Stop> {
        todo!()
    } // at every start
    pub fn write(&mut self, new: &[u8], about: Option<String>) -> Result<bool, Stop> {
        todo!()
    } // false: nothing to do
    pub fn versions(&self) -> Vec<usize> {
        todo!()
    }
    pub fn undo(&mut self, which: Option<usize>, about: Option<String>) -> Result<bool, Stop> {
        todo!()
    }
    pub fn put_back(&mut self, about: Option<String>) -> Result<bool, Stop> {
        todo!()
    }
}
