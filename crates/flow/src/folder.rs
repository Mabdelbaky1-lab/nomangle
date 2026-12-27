//! The folder of one CSV below `World::home`: what stands in it, and what is written when. How a CSV is written: chapter 13 of `docs/core.md`.
//!
//! A break at any moment leaves a folder in order, or one without a workbook, and then the CSV is opened anew. All folders together are the work of
//! [`crate::home`]: it finds them, makes them and removes them.

use std::cell::RefCell;
use std::collections::HashSet;
use std::io;
use std::mem;
use std::path::{Path, PathBuf};

use nomangle_core::{Alphabet, ColName, Desk, Disk, Note, RULES, Remembered, State, Stop, Table};
use serde::{Deserialize, Serialize};

use crate::names::{name_of, sha256};
use crate::numbers::{About, Did};
use crate::own::{NotKept, Own};
use crate::pages::{Recent, Version};
use crate::world::{Held, Moment, Trouble, World};

const CARD: &str = "file.json";
const STATE: &str = "state.json";
pub(crate) const ORIGINAL: &str = "original.csv";
pub(crate) const NOTE: &str = "note.json";
pub(crate) const ANSWERS: &str = "answers.json";
/// Without its workbook nobody needs them.
const FOR_THE_WORKBOOK: [&str; 3] = [ORIGINAL, NOTE, ANSWERS];
/// The CSV as it should be, while it cannot be written into its place. A folder of its own, because the name of a CSV can be one of ours.
const FINISHED: &str = "finished";

/// Where the window stood last time, in points of the whole desktop. The window asks Windows whether this place still exists.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Place {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// `file.json`: what we know about one CSV.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Card {
    /// Its full path.
    pub csv: PathBuf,
    /// The alphabet that the person has chosen, because this file does not say it. She is asked once for each file, and `note.json` goes away with the
    /// workbook.
    pub letters: Option<Alphabet>,
    /// When its workbook was made, or the last one that it had.
    pub opened: Moment,
    /// `None`: there is none at the moment.
    pub workbook: Option<Workbook>,
    pub written: Option<Written>,
    /// "Always write this file without asking"
    pub always: bool,
}

/// The last writing.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Written {
    pub at: Moment,
    pub did: Did,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Workbook {
    /// It lies in `World::home` itself, because Excel cannot open two files with one name, whatever their folders are.
    pub name: String,
    /// Its sha256 as we made it. With these bytes nobody has saved it yet.
    pub made: String,
    /// The last one that we have read.
    pub read: Option<Seen>,
    /// How often it went over to a second file. When a break came just then, two folders name the same workbook. It belongs to the one with the higher number.
    pub turn: u32,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Seen {
    pub sha256: String,
    /// Everything that stands in it stands in the CSV too.
    pub all_written: bool,
}

/// What is with the workbook from before?
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Old {
    /// There is none, or everything that stands in it stands in the CSV too.
    NothingNew,
    /// Excel has it open at this moment.
    InExcel,
    /// Somebody has saved in it, and nobody has looked yet or not everything is written. Only the engine can say what these bytes hold.
    Perhaps(Vec<u8>),
}

/// Why a CSV was not written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stopped {
    pub stop: Stop,
    /// What Windows said last. This chooses the sentence: `CsvInUse` can mean that Excel has the CSV, and also that it is write-protected.
    pub why: Option<Trouble>,
}

/// What is written into a CSV, or into a second one.
#[derive(Clone, Copy)]
pub struct Finished<'a> {
    pub data: &'a [u8],
    pub rows: &'a Rows,
    pub did: Did,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Folder {
    pub path: PathBuf,
    pub card: Card,
    /// What the CSV must hold, and its earlier versions. Empty until `load`.
    pub state: State,
}

impl Folder {
    /// For a CSV that nobody has opened yet. Nothing of it is on the disk.
    pub(crate) fn new(path: PathBuf, csv: &Path, now: Moment) -> Folder {
        Folder {
            path,
            card: Card {
                csv: csv.into(),
                letters: None,
                opened: now,
                workbook: None,
                written: None,
                always: false,
            },
            state: State::default(),
        }
    }

    /// `None`: there is no `file.json`, or a damaged one. Then the folder counts as a start that broke off.
    pub fn read<W: World>(world: &W, path: &Path) -> Result<Option<Folder>, NotKept> {
        let card = Own(world).read_json(&path.join(CARD))?;
        Ok(card.map(|card| Folder {
            path: path.into(),
            card,
            state: State::default(),
        }))
    }

    pub fn save<W: World>(&self, world: &W) -> Result<(), NotKept> {
        Own(world).keep_json(&self.path.join(CARD), &self.card)
    }

    // ---- the CSV and its versions

    /// Before anything else is done with this CSV: how far did the last writing come? False: there is no `state.json`, or a damaged one.
    pub fn load<W: World>(&mut self, world: &W) -> Result<bool, Stopped> {
        let disk = Watched::new(world);
        match Desk::load(&disk, &self.path, &self.card.csv) {
            Ok(None) if disk.has_something_against_it() => Err(disk.why(Stop::NoBackup)),
            Ok(desk) => {
                let is_known = desk.is_some();
                self.state = desk.map(|desk| desk.state).unwrap_or_default();
                Ok(is_known)
            }
            Err(stop) => {
                self.state = Own(world).json_or_nothing(&self.path.join(STATE)); // `put_back` needs it
                Err(disk.why(stop))
            }
        }
    }

    /// "I am writing now" stands in `state.json`, so the last writing broke off.
    pub(crate) fn is_unfinished<W: World>(&self, world: &W) -> Result<bool, NotKept> {
        let state: Option<State> = Own(world).read_json(&self.path.join(STATE))?;
        Ok(state.is_some_and(|state| state.next.is_some()))
    }

    /// The CSV is opened, and `data` stands in it now. Its earlier versions stay, so `load` has to come first.
    ///
    /// Not with `Desk::open`: that one reads `state.json` once more, and when a virus scanner has it just then, all versions are forgotten.
    pub(crate) fn begin<W: World>(&mut self, world: &W, data: &[u8]) -> Result<(), NotKept> {
        self.state.last = Some(sha256(data));
        self.state.next = None;
        Own(world).keep_json(&self.path.join(STATE), &self.state)
    }

    /// The CSV with this sha256 is the one that we know, or the one that we have just written and could not read again.
    pub(crate) fn is_ours(&self, sha256: &str) -> bool {
        let known = [&self.state.last, &self.state.next];
        known.into_iter().flatten().any(|known| known == sha256)
    }

    /// One writing, from its beginning to its end. False: the CSV holds these bytes already.
    pub fn write<W: World>(&mut self, world: &W, finished: &Finished<'_>) -> Result<bool, Stopped> {
        // before the CSV: whatever comes in between, the next start must know which rows the new file has
        let kept = self.keep_rows(world, finished.rows);
        kept.map_err(|why| Stopped {
            stop: Stop::NoBackup,
            why: Some(why.trouble),
        })?;
        self.at_desk(world, finished.did, |desk, about| {
            desk.write(finished.data, about)
        })
    }

    /// Brings one of [`Folder::versions`] back, or the newest one. The open workbook still has the changes, so they are not written any more.
    pub fn undo<W: World>(&mut self, world: &W, which: Option<usize>) -> Result<bool, Stopped> {
        let is_back = self.at_desk(world, Did::Back, |desk, about| desk.undo(which, about))?;
        self.note_written(world, false);
        Ok(is_back)
    }

    /// After `CsvLost` and `CheckAfter`, and only when the person asks for it.
    pub fn put_back<W: World>(&mut self, world: &W) -> Result<bool, Stopped> {
        let is_back = self.at_desk(world, Did::Back, |desk, about| desk.put_back(about))?;
        self.note_written(world, false);
        Ok(is_back)
    }

    fn at_desk<W: World>(
        &mut self,
        world: &W,
        did: Did,
        work: impl FnOnce(&mut Desk<&Watched<'_, W>>, Option<String>) -> Result<bool, Stop>,
    ) -> Result<bool, Stopped> {
        let at = world.now();
        let about = About {
            at,
            did,
            opened: self.card.opened,
        };
        let disk = Watched::new(world);
        let before = self.state.last.clone();
        let mut desk = Desk {
            disk: &disk,
            folder: self.path.clone(),
            csv: self.card.csv.clone(),
            state: mem::take(&mut self.state),
        };
        let result = work(&mut desk, about.line());
        self.state = desk.state;
        // The window shows people where the copies are, and Excel has to be as careful with them as with the CSV
        if let Some(copy) = self.newest_copy() {
            world.pass_mark(&self.card.csv, &copy);
        }
        // also when the last try has written it, and only now it could be read again
        let is_new = result.map_err(|stop| disk.why(stop))? || self.state.last != before;
        if is_new {
            self.card.written = Some(Written { at, did });
            // The CSV is right, and that counts. Without this note the list of the files only shows an older time
            let _ = self.save(world);
        }
        self.tidy(world);
        Ok(is_new)
    }

    /// The rows of versions that are gone go too, and the finished CSV, now that it stands in its place.
    fn tidy<W: World>(&self, world: &W) {
        let backups = self.state.backups.iter().map(|backup| &backup.sha256);
        let now = [&self.state.last, &self.state.next].into_iter().flatten();
        let needed: HashSet<String> = backups.chain(now).map(|sha256| rows_name(sha256)).collect();
        for name in world.names(&self.path).unwrap_or_default() {
            let path = self.path.join(&name);
            // what cannot be removed now goes the next time
            if name.starts_with("rows-") && !needed.contains(&name) {
                let _ = world.remove(&path);
            } else if name == FINISHED {
                let _ = world.remove_folder(&path);
            }
        }
    }

    /// The versions that can come back, the newest first: the number for `undo`, and what the window says about each.
    pub fn versions<W: World>(&self, world: &W) -> Vec<(usize, Version)> {
        let desk = Desk {
            disk: world,
            folder: self.path.clone(),
            csv: self.card.csv.clone(),
            state: self.state.clone(),
        };
        let numbers = desk.versions().into_iter();
        let versions = numbers.filter_map(|number| Some((number, self.version(world, number)?)));
        versions.collect()
    }

    fn version<W: World>(&self, world: &W, number: usize) -> Option<Version> {
        let backup = self.state.backups.get(number)?;
        let copy = world.stamp(&self.path.join(&backup.file));
        let copied = copy.map_or(world.now(), |copy| copy.changed);
        let about = About::read(backup.about.as_deref());
        Some(Version::of(about, number == 0, copied))
    }

    /// After one of the two worst ends: the version that `put_back` brings, and where it lies.
    pub fn from_before<W: World>(&self, world: &W) -> Option<(Version, PathBuf)> {
        let State { last, backups, .. } = &self.state;
        let number = backups
            .iter()
            .rposition(|it| Some(&it.sha256) == last.as_ref())?;
        Some((self.version(world, number)?, self.version_at(number)?))
    }

    /// The copy of what stood in the CSV before the last writing.
    pub fn newest_copy(&self) -> Option<PathBuf> {
        self.version_at(self.state.backups.len().checked_sub(1)?)
    }

    /// No version, no workbook that somebody has saved, nothing that a person has put there. By the names of the files, for `state.json` can be damaged.
    pub(crate) fn holds_only_notes<W: World>(&self, world: &W) -> Result<bool, NotKept> {
        let is_note = |name: &String| {
            let name = name.trim_end_matches(".tmp");
            [CARD, STATE].contains(&name)
                || FOR_THE_WORKBOOK.contains(&name)
                || name.starts_with("rows-")
        };
        Ok(Own(world).names(&self.path)?.iter().all(is_note))
    }

    /// How much "Remove" leaves of it when the versions stay. `None`: there is no version and no workbook that somebody has saved. When nobody can say it at
    /// the moment, there is something.
    pub(crate) fn size_to_keep<W: World>(&self, world: &W) -> Option<u64> {
        let size = |path: &Path| world.stamp(path).map_or(0, |file| file.size);
        let is_untouched = |path: &Path| world.read(path).is_ok_and(|data| self.made(&data));
        let saved = self.workbook(world).filter(|path| !is_untouched(path));
        if saved.is_none() && self.holds_only_notes(world) == Ok(true) {
            return None;
        }
        let gone = FOR_THE_WORKBOOK.map(|name| size(&self.path.join(name)));
        let folder = world.size_of(&self.path);
        let folder = folder.saturating_sub(gone.into_iter().sum());
        Some(folder + saved.map_or(0, |path| size(&path)))
    }

    /// Here lies the version with this number.
    pub fn version_at(&self, number: usize) -> Option<PathBuf> {
        let backup = self.state.backups.get(number)?;
        Some(self.path.join(&backup.file))
    }

    /// The program that has the CSV open, when that was the reason and Windows tells its name.
    pub fn holder<W: World>(&self, world: &W, why: Stopped) -> Option<String> {
        let is_open = why.why == Some(Trouble::InUse);
        is_open.then(|| world.holder(&self.card.csv)).flatten()
    }

    pub(crate) fn keep_rows<W: World>(&self, world: &W, rows: &Rows) -> Result<(), NotKept> {
        Own(world).keep_json(&self.path.join(rows_name(&rows.sha256)), rows)
    }

    /// Which rows the CSV with these bytes has. `note`: of the one that was opened. `None`: somebody else has written it.
    pub(crate) fn rows_of<W: World>(
        &self,
        world: &W,
        note: &Note,
        csv: &[u8],
    ) -> Result<Option<Rows>, NotKept> {
        let sha = sha256(csv);
        match sha == note.sha256 {
            true => Ok(Some(Rows::opened(note))),
            false => self.rows(world, &sha, &note.sha256),
        }
    }

    /// Which rows the CSV with this sha256 has, when it was written from the CSV `opened`. `None`: nobody knows it. Then somebody else has changed the CSV,
    /// also when that was us on an earlier day.
    pub fn rows<W: World>(
        &self,
        world: &W,
        sha256: &str,
        opened: &str,
    ) -> Result<Option<Rows>, NotKept> {
        let rows: Option<Rows> = Own(world).read_json(&self.path.join(rows_name(sha256)))?;
        let fits =
            |rows: &Rows| rows.rules == RULES && rows.sha256 == sha256 && rows.opened == opened;
        Ok(rows.filter(fits))
    }

    /// The CSV as it should be, while its place cannot be written. It goes with the next writing that works. -> where it lies
    pub fn keep_finished<W: World>(&self, world: &W, data: &[u8]) -> Result<PathBuf, NotKept> {
        let own = Own(world);
        let folder = self.path.join(FINISHED);
        own.make_folder(&folder)?;
        let path = folder.join(name_of(&self.card.csv));
        own.keep(&path, data)?;
        own.read_again(&path, data)?;
        world.pass_mark(&self.card.csv, &path);
        Ok(path)
    }

    // ---- the workbook, and what belongs to it

    /// The path of the workbook, while there is one.
    pub fn workbook<W: World>(&self, world: &W) -> Option<PathBuf> {
        let path = world.home().join(&self.card.workbook.as_ref()?.name);
        world.there(&path).then_some(path)
    }

    /// The first look at it, without the engine.
    pub fn old_workbook<W: World>(&self, world: &W) -> Result<Old, NotKept> {
        let Some(path) = self.workbook(world) else {
            return Ok(Old::NothingNew);
        };
        if world.held(&path) == Held::Yes {
            return Ok(Old::InExcel);
        }
        let data = Own(world).or_why(world.read(&path), &path)?;
        Ok(match self.has_nothing_new(&data) {
            true => Old::NothingNew,
            false => Old::Perhaps(data),
        })
    }

    /// Nobody has saved this workbook, or everything in it stands in the CSV. `false` can also mean that nobody has looked yet.
    pub(crate) fn has_nothing_new(&self, workbook: &[u8]) -> bool {
        self.made(workbook) || self.is_all_written(workbook)
    }

    /// With these bytes the workbook is as we made it, so nobody has saved it yet.
    pub(crate) fn made(&self, workbook: &[u8]) -> bool {
        let ours = self.card.workbook.as_ref();
        ours.is_some_and(|ours| ours.made == sha256(workbook))
    }

    fn is_all_written(&self, workbook: &[u8]) -> bool {
        let seen = self.last_read();
        seen.is_some_and(|seen| seen.all_written) && self.has_seen(workbook)
    }

    /// The workbook had these bytes when it was compared the last time.
    pub(crate) fn has_seen(&self, workbook: &[u8]) -> bool {
        let seen = self.last_read();
        seen.is_some_and(|seen| seen.sha256 == sha256(workbook))
    }

    fn last_read(&self) -> Option<&Seen> {
        self.card.workbook.as_ref()?.read.as_ref()
    }

    /// The workbook with these bytes was read. `all_written`: everything that stands in it stands in the CSV too.
    pub fn seen<W: World>(&mut self, world: &W, workbook: &[u8], all_written: bool) {
        self.note_read(
            world,
            Some(Seen {
                sha256: sha256(workbook),
                all_written,
            }),
        );
    }

    /// The CSV has changed, and the workbook has not: does everything that stands in it stand in the CSV too?
    pub(crate) fn note_written<W: World>(&mut self, world: &W, all_written: bool) {
        let read = self.last_read().cloned().map(|seen| Seen {
            all_written,
            ..seen
        });
        self.note_read(world, read);
    }

    fn note_read<W: World>(&mut self, world: &W, read: Option<Seen>) {
        if let Some(ours) = &mut self.card.workbook
            && ours.read != read
        {
            ours.read = read;
            // without this note the next start looks into the workbook itself
            let _ = self.save(world);
        }
    }

    /// The CSV as it was opened for the workbook, and how it was read. `None`: one of the two is gone or damaged, so nobody can say what was changed.
    pub fn opened<W: World>(&self, world: &W) -> Result<Option<(Vec<u8>, Note)>, NotKept> {
        let path = self.path.join(ORIGINAL);
        let note: Option<Note> = Own(world).read_json(&self.path.join(NOTE))?;
        let Some(note) = note.filter(|_| world.there(&path)) else {
            return Ok(None);
        };
        let data = Own(world).or_why(world.read(&path), &path)?;
        Ok((sha256(&data) == note.sha256).then_some((data, note)))
    }

    /// What the person has said about this workbook, for the next time that it is saved.
    pub fn answers<W: World>(&self, world: &W) -> Vec<Remembered> {
        Own(world).json_or_nothing(&self.path.join(ANSWERS))
    }

    pub fn keep_answers<W: World>(&self, world: &W, answers: &[Remembered]) -> Result<(), NotKept> {
        Own(world).keep_json(&self.path.join(ANSWERS), &answers)
    }

    /// The program ends. A workbook that nobody has saved holds nothing that the CSV does not have, so it goes. Another one stays for the next time.
    pub fn close<W: World>(&mut self, world: &W) {
        let Some(path) = self.workbook(world) else {
            return;
        };
        let is_untouched = world.read(&path).is_ok_and(|data| self.made(&data));
        if is_untouched && world.remove(&path).is_ok() {
            self.leave_workbook(world);
        }
    }

    /// The workbook is gone or belongs to another CSV now, so what was kept for it goes too.
    pub(crate) fn leave_workbook<W: World>(&mut self, world: &W) {
        self.card.workbook = None;
        // An error changes nothing: a workbook that is not there counts as none, and one that has gone over belongs to the folder with the higher `turn`
        let _ = self.save(world);
        for name in FOR_THE_WORKBOOK {
            let _ = Own(world).remove(&self.path.join(name));
        }
    }

    // ----

    /// `file.json` goes last. So after a break the CSV still stands in the list of the files, and somebody can delete the rest.
    pub(crate) fn delete<W: World>(&self, world: &W) -> Result<(), NotKept> {
        let own = Own(world);
        for name in own.names(&self.path)? {
            let path = self.path.join(&name);
            if name == CARD {
                continue;
            }
            // for Windows a folder is there too, so only a look into it tells the two apart
            match world.names(&path) {
                Ok(_) => own.remove_folder(&path)?,
                Err(_) => own.remove(&path)?,
            }
        }
        own.remove(&self.path.join(CARD))?;
        own.remove_folder(&self.path)
    }

    /// The line of this CSV in the window `home`.
    pub fn recent(&self) -> Recent {
        Recent {
            name: name_of(&self.card.csv),
            path: self.card.csv.to_string_lossy().into_owned(),
            last: self.card.written.map(|written| (written.at, written.did)),
            always: self.card.always,
        }
    }

    /// By the letters alone, large or small.
    pub(crate) fn is_for(&self, csv: &Path) -> bool {
        let letters = |path: &Path| path.to_string_lossy().to_lowercase();
        letters(&self.card.csv) == letters(csv)
    }

    pub(crate) fn last_used(&self) -> Moment {
        let written = self.card.written.map(|written| written.at);
        written.map_or(self.card.opened, |written| written.max(self.card.opened))
    }
}

/// The disk for one [`Desk`], which only says that something has stopped. This remembers what Windows said.
struct Watched<'w, W> {
    world: &'w W,
    said: RefCell<Option<Trouble>>,
}

impl<'w, W: World> Watched<'w, W> {
    fn new(world: &'w W) -> Watched<'w, W> {
        Watched {
            world,
            said: RefCell::default(),
        }
    }

    fn note<T>(&self, result: io::Result<T>, path: &Path) -> io::Result<T> {
        if let Err(error) = &result {
            self.said.replace(Some(self.world.trouble(error, path)));
        }
        result
    }

    /// Something was there, and Windows did not let us have it.
    fn has_something_against_it(&self) -> bool {
        self.said.borrow().is_some_and(|said| said != Trouble::Gone)
    }

    fn why(&self, stop: Stop) -> Stopped {
        Stopped {
            stop,
            why: self.said.take(),
        }
    }
}

impl<W: World> Disk for Watched<'_, W> {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.note(self.world.read(path), path)
    }
    fn new_file(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        self.note(self.world.new_file(path, data), path)
    }
    fn swap(&self, new: &Path, csv: &Path, old: &Path) -> io::Result<()> {
        self.note(self.world.swap(new, csv, old), csv)
    }
    fn place(&self, temp: &Path, path: &Path) -> io::Result<()> {
        self.note(self.world.place(temp, path), path)
    }
    fn over(&self, temp: &Path, path: &Path) -> io::Result<()> {
        self.note(self.world.over(temp, path), path)
    }
    fn there(&self, path: &Path) -> bool {
        self.world.there(path)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        self.note(self.world.remove(path), path)
    }
}

/// `rows-<16 letters of sha256>.json`: which rows a CSV has that we wrote. Numbers, and the titles of new columns.
/// The CSV on the disk is found by its sha256, so this file can never belong to another version.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Rows {
    pub rules: u32,
    pub sha256: String,
    /// sha256 of the CSV that was opened when this one was written: the numbers in `lines` are its rows. When another one is open now
    /// (the person began anew, and Undo went back further than that), this file says nothing about it, and the CSV counts as changed by somebody else:
    /// chapter 10.8 of `docs/core.md`, point 5.
    pub opened: String,
    pub lines: Vec<(Option<usize>, usize)>, // first old row and how many follow, or null and how many new ones
    /// One name for each field of the longest row, in the order of the file (new ones from `ColName::new_ones`). Not only for the titles:
    /// a change in a field without a title must be in the list too.
    pub columns: Vec<ColName>,
}

impl Rows {
    /// The CSV that was opened stands on the disk until something is written.
    pub fn opened(note: &Note) -> Rows {
        let lines: Vec<Option<usize>> = (0..note.rows).map(Some).collect();
        let columns = (0..note.columns).map(ColName::Old).collect();
        Rows::pack(&note.sha256, &note.sha256, &lines, columns)
    }

    pub fn pack(
        sha256: &str,
        opened: &str,
        lines: &[Option<usize>],
        columns: Vec<ColName>,
    ) -> Rows {
        let mut runs: Vec<(Option<usize>, usize)> = Vec::new();
        for line in lines {
            match (runs.last_mut(), line) {
                (Some((Some(first), count)), Some(row)) if *first + *count == *row => *count += 1,
                (Some((None, count)), None) => *count += 1,
                _ => runs.push((*line, 1)),
            }
        }
        Rows {
            rules: RULES,
            sha256: sha256.into(),
            opened: opened.into(),
            lines: runs,
            columns,
        }
    }

    /// Do they belong to this CSV, row for row and column for column? `opened`: the one that they come from. The file with the numbers can be damaged, and
    /// one wrong number would fill the memory or point to a row that is not there.
    pub fn fit(&self, table: &Table, opened: &Note) -> bool {
        let mut counts = self.lines.iter().map(|(_, count)| *count);
        let all = counts.try_fold(0, usize::checked_add);
        let is_there = |(first, count): &(Option<usize>, usize)| {
            let end = first.unwrap_or_default().checked_add(*count);
            first.is_none() || end.is_some_and(|end| end <= opened.rows)
        };
        all == Some(table.rows.len())
            && self.columns.len() == table.width
            && self.lines.iter().all(is_there)
    }

    pub fn lines(&self) -> Vec<Option<usize>> {
        self.lines
            .iter()
            .flat_map(|(first, count)| (0..*count).map(move |n| first.map(|first| first + n)))
            .collect()
    }
}

fn rows_name(sha256: &str) -> String {
    format!("rows-{}.json", sha256.chars().take(16).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::Rows;

    #[test]
    fn rows_are_packed_and_come_back() {
        for lines in [
            vec![],
            vec![
                Some(0),
                Some(1),
                Some(2),
                None,
                None,
                Some(3),
                Some(5),
                Some(4),
            ],
            vec![None],
            (0..100_000).map(Some).collect(),
        ] {
            let rows = Rows::pack("x", "y", &lines, vec![]);
            assert_eq!(rows.lines(), lines);
            assert_eq!(
                serde_json::from_str::<Rows>(&serde_json::to_string(&rows).unwrap()).unwrap(),
                rows
            );
        }
        assert_eq!(
            Rows::pack(
                "x",
                "y",
                &(0..100_000).map(Some).collect::<Vec<_>>(),
                vec![]
            )
            .lines
            .len(),
            1
        );
    }
}
