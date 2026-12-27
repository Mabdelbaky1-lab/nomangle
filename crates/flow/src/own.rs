//! Our own files, below `World::home`. Each one is complete under another name first and then takes its place, so there is never half of one.
//!
//! The CSV of a person is never written like this. For that there is [`nomangle_core::Desk`], with a copy and nine steps.

use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::world::{Trouble, World};

/// A file of ours could not be read, made, moved or removed, and what Windows says about it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct NotKept {
    pub trouble: Trouble,
    pub path: PathBuf,
}

pub(crate) struct Own<'w, W>(pub &'w W);

impl<W: World> Own<'_, W> {
    pub fn keep(&self, path: &Path, data: &[u8]) -> Result<(), NotKept> {
        let temp = with_end(path, ".tmp");
        self.fresh(&temp, data)?;
        self.or_why(self.0.over(&temp, path), path)
    }

    /// A new file. What a break has left under this name goes first.
    pub fn fresh(&self, path: &Path, data: &[u8]) -> Result<(), NotKept> {
        self.remove(path)?;
        self.or_why(self.0.new_file(path, data), path)
    }

    /// For a CSV that the person will use: nobody would notice other bytes than these in it.
    pub fn read_again(&self, path: &Path, data: &[u8]) -> Result<(), NotKept> {
        /// The number of Windows for a disk that does not give back what it was given.
        const DATA_ERROR: i32 = 23;
        match self.or_why(self.0.read(path), path)? == data {
            true => Ok(()),
            false => Err(NotKept {
                trouble: Trouble::Other(DATA_ERROR),
                path: path.into(),
            }),
        }
    }

    pub fn keep_json<T: Serialize>(&self, path: &Path, value: &T) -> Result<(), NotKept> {
        let data = serde_json::to_vec_pretty(value).map_err(io::Error::from);
        self.keep(path, &self.or_why(data, path)?)
    }

    /// `None`: it is not there, or it is damaged. An error is something else: a virus scanner can have the file for a moment, and then the next try reads
    /// it. Whoever takes that for "not there" begins anew and forgets what was.
    pub fn read_json<T: DeserializeOwned>(&self, path: &Path) -> Result<Option<T>, NotKept> {
        if !self.0.there(path) {
            return Ok(None);
        }
        let data = self.or_why(self.0.read(path), path)?;
        Ok(serde_json::from_slice(&data).ok())
    }

    /// For what nobody would miss.
    pub fn json_or_nothing<T: DeserializeOwned + Default>(&self, path: &Path) -> T {
        self.read_json(path).ok().flatten().unwrap_or_default()
    }

    /// Everything in this folder. Nothing when there is no such folder.
    pub fn names(&self, folder: &Path) -> Result<Vec<String>, NotKept> {
        match self.or_why(self.0.names(folder), folder) {
            Err(why) if why.trouble == Trouble::Gone => Ok(vec![]),
            names => names,
        }
    }

    /// Nothing happens when it is not there.
    pub fn remove(&self, path: &Path) -> Result<(), NotKept> {
        match self.0.there(path) {
            true => self.or_why(self.0.remove(path), path),
            false => Ok(()),
        }
    }

    /// Only one below `World::home`, or that one itself. Nothing happens when it is not there.
    pub fn remove_folder(&self, folder: &Path) -> Result<(), NotKept> {
        match self.or_why(self.0.remove_folder(folder), folder) {
            Err(why) if why.trouble == Trouble::Gone => Ok(()),
            result => result,
        }
    }

    pub fn make_folder(&self, folder: &Path) -> Result<(), NotKept> {
        self.or_why(self.0.make_folder(folder), folder)
    }

    /// `from` gets the name `to`. False: there is a file with this name already, and nothing is ever written over.
    pub fn move_to(&self, from: &Path, to: &Path) -> Result<bool, NotKept> {
        if self.0.there(to) {
            return Ok(false);
        }
        let moved = self.0.place(from, to);
        match (self.0.there(from), self.0.there(to)) {
            // Windows can say no although it is done, for example when the answer of a server is lost
            (false, true) => Ok(true),
            // somebody was faster, and the name is his
            (true, true) => Ok(false),
            _ => self.or_why(moved, from).map(|()| true),
        }
    }

    /// `from` gets the first name that is free. `name`: the path with the number 1, 2, 3 …, or `None` for one that may not be used. -> its new path
    pub fn move_to_free(
        &self,
        from: &Path,
        name: impl Fn(usize) -> Option<PathBuf>,
    ) -> Result<PathBuf, NotKept> {
        for number in 1..=MOST_NAMES {
            if let Some(to) = name(number)
                && self.move_to(from, &to)?
            {
                return Ok(to);
            }
        }
        Err(self.no_free_name(from))
    }

    pub fn no_free_name(&self, path: &Path) -> NotKept {
        const ALREADY_EXISTS: i32 = 183;
        NotKept {
            trouble: self
                .0
                .trouble(&io::Error::from_raw_os_error(ALREADY_EXISTS), path),
            path: path.into(),
        }
    }

    pub fn or_why<T>(&self, result: io::Result<T>, path: &Path) -> Result<T, NotKept> {
        result.map_err(|error| NotKept {
            trouble: self.0.trouble(&error, path),
            path: path.into(),
        })
    }
}

/// So many names are tried. When Windows does not let us look, every name counts as taken, and without an end the window would never answer again.
pub(crate) const MOST_NAMES: usize = 1000;

/// `file.json` and `.tmp`: `file.json.tmp`
pub(crate) fn with_end(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}
