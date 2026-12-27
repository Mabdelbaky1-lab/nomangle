//! The folder `NoMangle`: one folder for each CSV, the workbooks in which people work, and our own few files.
//!
//! Only one program of ours works on a CSV at a time. So whoever wants to change something for one begins with [`Home::take`], and the CSV is his until
//! `World::release` or the end of the program.
//!
//! What a break leaves is always in order, by three rules: a workbook stands in `file.json` before it gets its name; the old one is out of the way before
//! that; and when two folders name the same workbook, it belongs to the one with the higher `turn`.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use nomangle_core::Note;

use crate::folder::{ANSWERS, Finished, Folder, NOTE, ORIGINAL, Old, Stopped, Workbook, Written};
use crate::names::{self, name_of, sha256};
use crate::own::{MOST_NAMES, NotKept, Own, with_end};
use crate::shared::{self, Logged};
use crate::texts::Words;
use crate::world::{Trouble, World};

const FILES: &str = "files";
const WORKBOOKS: &str = "workbooks";

/// So many old workbooks of one CSV stay, and always the very first one. The same numbers as for its versions.
const KEEP: usize = 20;

/// A CSV that is opened now, and what the engine has made of it.
#[derive(Clone, Copy)]
pub struct Fresh<'a> {
    pub data: &'a [u8],
    pub note: &'a Note,
    pub workbook: &'a [u8],
}

/// Why there is no new workbook.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NoWorkbook {
    /// Excel has the old one open, and nothing can take its place. Nothing was changed, so the program goes on with it.
    InExcel,
    NotKept(NotKept),
    Stopped(Stopped),
}

impl From<NotKept> for NoWorkbook {
    fn from(why: NotKept) -> NoWorkbook {
        NoWorkbook::NotKept(why)
    }
}

impl From<Stopped> for NoWorkbook {
    fn from(why: Stopped) -> NoWorkbook {
        NoWorkbook::Stopped(why)
    }
}

/// What "Remove" has left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Removed {
    /// There was nothing of ours.
    Nothing,
    All,
    /// Something in our folder stays: earlier versions, work that somebody has saved, or a file that is not ours.
    Kept,
}

/// Why nothing was deleted. The names are those of the CSV files.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum NotRemoved {
    /// Excel or another window of ours has it.
    Open(String),
    /// It has changes that are not in the CSV, or nobody has looked yet.
    Pending(String),
    /// Its last writing broke off, and the CSV could not be put in order. Our copy can be the only one, and it lies in `folder`.
    Broken {
        file: String,
        folder: PathBuf,
        why: Stopped,
    },
    /// Windows does not let us take the entry in the right-click menu away.
    Entry(Trouble),
    NotKept(NotKept),
}

impl From<NotKept> for NotRemoved {
    fn from(why: NotKept) -> NotRemoved {
        NotRemoved::NotKept(why)
    }
}

pub struct Home<'w, W>(pub &'w W);

impl<W: World> Home<'_, W> {
    // ---- which CSV has which folder

    /// All folders, the one that was used last first. A folder whose `file.json` is damaged is not among them, and one that cannot be read at the moment
    /// does not keep anybody from another CSV.
    pub fn folders(&self) -> Result<Vec<Folder>, NotKept> {
        let read = self.read_all()?.into_iter();
        Ok(in_order(read.flatten().collect()))
    }

    /// For what is done with all of them. Here one that cannot be read is an error, or a file would be forgotten.
    fn every_folder(&self) -> Result<Vec<Folder>, NotKept> {
        let read = self.read_all()?.into_iter();
        Ok(in_order(read.collect::<Result<_, _>>()?))
    }

    fn read_all(&self) -> Result<Vec<Result<Folder, NotKept>>, NotKept> {
        let files = self.path(FILES);
        let names = Own(self.0).names(&files)?.into_iter();
        let read = names.filter_map(|name| Folder::read(self.0, &files.join(name)).transpose());
        Ok(read.collect())
    }

    /// Only files with nearly the same name are compared on the disk: another one can lie on a server that does not answer, and that takes long.
    pub fn find(&self, csv: &Path) -> Result<Option<Folder>, NotKept> {
        let mut folders = self.folders()?;
        let is_the_same = |folder: &Folder| {
            !folder.is_for(csv) // that was decided above
                && may_be_one(&name_of(&folder.card.csv), &name_of(csv))
                && self.0.same_file(&folder.card.csv, csv)
        };
        let at = folders.iter().position(|folder| self.is_for(folder, csv));
        let at = at.or_else(|| folders.iter().position(is_the_same));
        Ok(at.map(|at| folders.swap_remove(at)))
    }

    /// The same letters, large or small, are the same file nearly everywhere. Only in a folder that Linux has made on this PC, `List.csv` and `list.csv` can
    /// be two: then both are there, or only one of them, and that cannot be when they are one.
    fn is_for(&self, folder: &Folder, csv: &Path) -> bool {
        let known = &folder.card.csv;
        folder.is_for(csv)
            && (known == csv
                || match [known, csv].map(|path| self.0.there(path)) {
                    [true, true] => self.0.same_file(known, csv),
                    [one, other] => one == other,
                })
    }

    /// Takes a CSV for our program. `None`: another program of ours works on it. A CSV that we do not know yet gets a folder, but not on the disk.
    ///
    /// Its path is `card.csv` from now on, also when somebody has typed another one that leads to the same file: two programs with two paths would not see
    /// each other.
    pub fn take(&self, csv: &Path) -> Result<Option<Folder>, NotKept> {
        let known = self.find(csv)?;
        let csv = known.map_or_else(|| csv.to_path_buf(), |folder| folder.card.csv);
        if !self.0.claim(&csv) {
            return Ok(None);
        }
        // read again: until a moment ago another program may have worked on it
        let folder = self.find(&csv).and_then(|known| match known {
            Some(known) => Ok(known),
            None => self.new_folder(&csv),
        });
        if folder.is_err() {
            self.0.release(&csv);
        }
        folder.map(Some)
    }

    fn new_folder(&self, csv: &Path) -> Result<Folder, NotKept> {
        let files = self.path(FILES);
        for number in 1..=MOST_NAMES {
            let path = files.join(names::folder(csv, number));
            match Folder::read(self.0, &path)? {
                // it could not be read a moment ago
                Some(folder) if self.is_for(&folder, csv) => return Ok(folder),
                Some(_) => {}
                // without `file.json` it is a start that broke off, and that one is made again
                None => return Ok(Folder::new(path, csv, self.0.now())),
            }
        }
        Err(Own(self.0).no_free_name(&files))
    }

    // ---- opening

    /// A new workbook for this CSV. The old one goes out of its way: into `workbooks\` when somebody has saved in it, else for good.
    ///
    /// -> its path. True: the old one lies in `workbooks\` now without anybody having been asked, because one of our own files is damaged and nobody can say
    /// what is new in it.
    pub fn open(
        &self,
        folder: &mut Folder,
        fresh: Fresh<'_>,
    ) -> Result<(PathBuf, bool), NoWorkbook> {
        let own = Own(self.0);
        let has_a_past = !own.names(&folder.path)?.is_empty();
        let is_known = Folder::read(self.0, &folder.path)?.is_some();
        folder.load(self.0)?;
        own.make_folder(&folder.path)?;
        let is_put_away = self.clear(folder)?;
        let is_lost = is_put_away && folder.opened(self.0)?.is_none();
        let is_found = has_a_past && !is_known && self.clear_unknown(folder)?;
        own.remove(&folder.path.join(ANSWERS))?;
        own.keep(&folder.path.join(ORIGINAL), fresh.data)?;
        own.keep_json(&folder.path.join(NOTE), fresh.note)?;
        folder.begin(self.0, fresh.data)?;
        folder.card.opened = self.0.now();
        let path = self.place_workbook(folder, fresh.workbook)?;
        Ok((path, is_lost || is_found))
    }

    fn place_workbook(&self, folder: &mut Folder, data: &[u8]) -> Result<PathBuf, NotKept> {
        let own = Own(self.0);
        // in the folder of this CSV, where no other program of ours writes
        let temp = folder.path.join("workbook.tmp");
        own.fresh(&temp, data)?;
        self.0.pass_mark(&folder.card.csv, &temp);
        loop {
            let name = self.free_name(folder)?;
            let path = self.path(&name);
            folder.card.workbook = Some(Workbook {
                name,
                made: sha256(data),
                read: None,
                turn: 0,
            });
            folder.save(self.0)?;
            if own.move_to(&temp, &path)? {
                return Ok(path);
            }
        }
    }

    /// Two CSV files with one name get two workbooks with two names, because Excel cannot open two files with one name.
    fn free_name(&self, folder: &Folder) -> Result<String, NotKept> {
        let others = self.folders()?.into_iter();
        let others = others.filter(|other| other.path != folder.path);
        let theirs = others.filter_map(|other| other.card.workbook);
        let taken: HashSet<String> = theirs.map(|book| book.name.to_lowercase()).collect();
        let home = self.0.home();
        let mut names =
            (1..=MOST_NAMES).map(|number| names::workbook(&folder.card.csv, number, &home));
        let is_free = |name: &String| {
            !taken.contains(&name.to_lowercase()) && !self.0.there(&self.path(name))
        };
        let free = names.find(is_free);
        free.ok_or_else(|| Own(self.0).no_free_name(&home))
    }

    /// True: somebody has saved in it, so it lies in `workbooks\` now.
    fn clear(&self, folder: &Folder) -> Result<bool, NoWorkbook> {
        let Some(path) = folder.workbook(self.0) else {
            return Ok(false);
        };
        let own = Own(self.0);
        let data = own.or_why(self.0.read(&path), &path)?;
        let is_saved = !folder.made(&data);
        let cleared = match is_saved {
            true => self.put_away(folder, &path),
            false => own.remove(&path),
        };
        match cleared {
            Ok(()) => Ok(is_saved),
            Err(why) if why.trouble == Trouble::InUse && why.path == path => {
                Err(NoWorkbook::InExcel)
            }
            Err(why) => Err(why.into()),
        }
    }

    /// `file.json` is damaged, so nobody knows which workbook belongs to this folder. One with the name that it would have is most likely the one, and
    /// nobody can compare it any more.
    fn clear_unknown(&self, folder: &Folder) -> Result<bool, NotKept> {
        let path = self.path(&names::workbook(&folder.card.csv, 1, &self.0.home()));
        let is_named = |other: &Folder| other.workbook(self.0).is_some_and(|book| book == path);
        if !self.0.there(&path) || self.every_folder()?.iter().any(is_named) {
            return Ok(false);
        }
        match self.put_away(folder, &path) {
            // Excel has it: the new one gets another name
            Err(why) if why.trouble == Trouble::InUse => Ok(false),
            result => result.map(|()| true),
        }
    }

    /// Into `workbooks\`, under the time when somebody last saved it. The first and the newest 20 stay.
    fn put_away(&self, folder: &Folder, workbook: &Path) -> Result<(), NotKept> {
        let own = Own(self.0);
        let away = folder.path.join(WORKBOOKS);
        let saved = own.or_why(self.0.stamp(workbook), workbook)?.changed;
        own.make_folder(&away)?;
        own.move_to_free(workbook, |number| {
            Some(away.join(names::old_workbook(saved, number)))
        })?;
        let names = own.names(&away)?;
        // what a person has put there is not ours
        let mut ours: Vec<&String> = names
            .iter()
            .filter(|name| names::age(name).is_some())
            .collect();
        ours.sort_by_key(|name| names::age(name));
        let too_many = ours.len().saturating_sub(KEEP);
        for name in ours.into_iter().take(too_many).skip(1) {
            let _ = self.0.remove(&away.join(name)); // the next time does it again
        }
        Ok(())
    }

    // ---- a second file

    /// "Save my version as a second file". The finished CSV stands beside the first one, or in our folder when nothing can be made there. From then on the
    /// workbook belongs to it, and the first CSV is never touched by this workbook again.
    ///
    /// All or nothing: when it does not work, there is no second file, and the workbook still belongs to the first one.
    pub fn second(
        &self,
        first: &mut Folder,
        w: Words,
        finished: &Finished<'_>,
    ) -> Result<Folder, NotKept> {
        let csv = self.place_second(&first.card.csv, w, finished.data)?;
        self.0.claim(&csv);
        let second = self.new_folder(&csv).and_then(|mut second| {
            let handed_over = self.hand_over(first, &mut second, finished);
            if handed_over.is_err() {
                let _ = self.0.remove_folder(&second.path);
            }
            handed_over.map(|()| second)
        });
        if second.is_err() {
            let _ = self.0.remove(&csv); // it was made a moment ago, by us
            self.0.release(&csv);
            return second;
        }
        first.leave_workbook(self.0);
        self.0.release(&first.card.csv);
        second
    }

    /// Where a second file would stand if it was written now, for the window that offers it. True: in our folder.
    ///
    /// Nothing is made here, so another program can still take the name. [`Home::second`] takes the next free one then.
    pub fn second_name(&self, csv: &Path, w: Words) -> (PathBuf, bool) {
        // when our folders cannot be read now, `second` will say so
        let known = self.folders().unwrap_or_default();
        let is_there = |folder: &&Path| self.0.names(folder).is_ok() && !self.0.is_private(folder);
        let beside = csv.parent().filter(is_there);
        let folder = beside.map_or_else(|| self.0.home(), Path::to_path_buf);
        let mut names = (1..=MOST_NAMES).map(|number| folder.join(names::second(w, csv, number)));
        let is_free = |path: &PathBuf| !self.0.there(path) && is_new(&known, path);
        let free = names.find(is_free);
        let path = free.unwrap_or_else(|| folder.join(names::second(w, csv, 1)));
        (path, beside.is_none())
    }

    fn place_second(&self, csv: &Path, w: Words, data: &[u8]) -> Result<PathBuf, NotKept> {
        let known = self.folders()?;
        let place_in = |folder: &Path| {
            let own = Own(self.0);
            // the name that the first CSV has for its own writing: when the power goes now, its next start tidies up
            let temp = folder.join(name_of(&with_end(csv, ".nomangle.tmp")));
            let placed = own.fresh(&temp, data).and_then(|()| {
                own.read_again(&temp, data)?;
                self.0.pass_mark(csv, &temp);
                own.move_to_free(&temp, |number| {
                    let path = folder.join(names::second(w, csv, number));
                    is_new(&known, &path).then_some(path)
                })
            });
            if placed.is_err() {
                let _ = own.remove(&temp);
            }
            placed
        };
        let beside = csv.parent().filter(|folder| !self.0.is_private(folder));
        if let Some(Ok(path)) = beside.map(place_in) {
            return Ok(path);
        }
        let home = self.0.home();
        Own(self.0).make_folder(&home)?;
        place_in(&home)
    }

    fn hand_over(
        &self,
        first: &Folder,
        second: &mut Folder,
        finished: &Finished<'_>,
    ) -> Result<(), NotKept> {
        let own = Own(self.0);
        own.make_folder(&second.path)?;
        for name in [ORIGINAL, NOTE, ANSWERS] {
            let from = first.path.join(name);
            if self.0.there(&from) {
                let data = own.or_why(self.0.read(&from), &from)?;
                own.keep(&second.path.join(name), &data)?;
            }
        }
        second.keep_rows(self.0, finished.rows)?;
        second.begin(self.0, finished.data)?;
        second.card.letters = first.card.letters;
        second.card.opened = first.card.opened;
        second.card.written = Some(Written {
            at: self.0.now(),
            did: finished.did,
        });
        second.card.workbook = first.card.workbook.clone().map(|book| Workbook {
            turn: book.turn + 1,
            ..book
        });
        second.save(self.0)
    }

    // ---- an earlier version

    /// Brings the version with this number back, and writes it into the log.
    pub fn undo(&self, folder: &mut Folder, number: usize) -> Result<(), Stopped> {
        self.logged(folder.undo(self.0, Some(number)))
    }

    /// The same after the two worst ends: what stood in the CSV before.
    pub fn put_back(&self, folder: &mut Folder) -> Result<(), Stopped> {
        self.logged(folder.put_back(self.0))
    }

    fn logged(&self, undone: Result<bool, Stopped>) -> Result<(), Stopped> {
        self.log(match undone {
            Ok(_) => Logged::Undone,
            Err(why) => Logged::Stopped(why.stop.code()),
        });
        undone.map(drop)
    }

    // ---- all of them

    /// Our folder is on this PC.
    pub fn is_there(&self) -> bool {
        self.0.names(&self.0.home()).is_ok()
    }

    /// At every start: a writing that broke off is brought to its end, also when another CSV is opened today.
    pub fn finish_writings(&self) {
        for mut folder in self.folders().unwrap_or_default() {
            // only these: the others may lie on servers that do not answer
            if folder.is_unfinished(self.0) == Ok(true) && self.0.claim(&folder.card.csv) {
                // what cannot be done now is said when this CSV is opened
                let _ = folder.load(self.0);
                self.0.release(&folder.card.csv);
            }
        }
    }

    /// The earlier versions and the Excel files, in bytes.
    pub fn size(&self) -> u64 {
        let folders = self.folders().unwrap_or_default();
        let books = folders.iter().map(|folder| self.size_of_workbook(folder));
        self.0.size_of(&self.path(FILES)) + books.sum::<u64>()
    }

    /// How much of it "Remove" keeps when the box is ticked. `None`: nothing, so there is nothing to ask.
    pub fn size_of_versions(&self) -> Option<u64> {
        let folders = self.folders().unwrap_or_default();
        let sizes = folders
            .iter()
            .filter_map(|folder| folder.size_to_keep(self.0));
        sizes.reduce(|all, size| all + size)
    }

    /// The same for one CSV.
    pub fn size_of(&self, folder: &Folder) -> u64 {
        self.0.size_of(&folder.path) + self.size_of_workbook(folder)
    }

    fn size_of_workbook(&self, folder: &Folder) -> u64 {
        let stamp = folder
            .workbook(self.0)
            .and_then(|path| self.0.stamp(&path).ok());
        stamp.map_or(0, |stamp| stamp.size)
    }

    // ---- deleting

    /// "Delete the copies of this file…": its folder and its workbook. The CSV itself stays. The caller has taken it and has asked.
    pub fn forget(&self, folder: &Folder) -> Result<(), NotRemoved> {
        self.bring_in_order(folder)?;
        if let Some(workbook) = folder.workbook(self.0) {
            // first of all: when Excel has it open, nothing else is gone
            let removed = Own(self.0).remove(&workbook);
            removed.map_err(|why| match why.trouble {
                Trouble::InUse => NotRemoved::Open(name_of(&folder.card.csv)),
                _ => why.into(),
            })?;
        }
        Ok(folder.delete(self.0)?)
    }

    /// When the last writing broke off, our copy can be the only one that is left of this CSV, and only we know where it belongs.
    fn bring_in_order(&self, folder: &Folder) -> Result<(), NotRemoved> {
        if !folder.is_unfinished(self.0)? {
            return Ok(());
        }
        let loaded = folder.clone().load(self.0);
        loaded.map(drop).map_err(|why| NotRemoved::Broken {
            file: name_of(&folder.card.csv),
            folder: folder.path.clone(),
            why,
        })
    }

    /// "Remove". `keep_versions`: the earlier versions and the Excel files in which somebody has saved stay. A CSV always stays, also one that lies in our
    /// folder.
    pub fn remove(&self, keep_versions: bool) -> Result<Removed, NotRemoved> {
        let home = self.0.home();
        let was_there = self.0.has_menu_entry() || !Own(self.0).names(&home)?.is_empty();
        let folders = self.every_folder()?;
        let removed = self.may_all_go(&folders).and_then(|()| {
            let entry = self.0.set_menu_entry(false);
            entry.map_err(|error| NotRemoved::Entry(self.0.trouble(&error, &self.0.exe())))?;
            for folder in &folders {
                self.remove_one(folder.clone(), keep_versions)?;
            }
            let is_empty = self.remove_shared(keep_versions)?;
            Ok(match is_empty {
                false => Removed::Kept,
                true if was_there => Removed::All,
                true => Removed::Nothing,
            })
        });
        for folder in &folders {
            self.0.release(&folder.card.csv);
        }
        removed
    }

    /// First a look at all of them, so either everything goes or nothing.
    fn may_all_go(&self, folders: &[Folder]) -> Result<(), NotRemoved> {
        for folder in folders {
            let name = || name_of(&folder.card.csv);
            if !self.0.claim(&folder.card.csv) {
                return Err(NotRemoved::Open(name()));
            }
            match folder.old_workbook(self.0)? {
                Old::NothingNew => {}
                Old::InExcel => return Err(NotRemoved::Open(name())),
                Old::Perhaps(_) => return Err(NotRemoved::Pending(name())),
            }
            self.bring_in_order(folder)?;
        }
        Ok(())
    }

    fn remove_one(&self, mut folder: Folder, keep_versions: bool) -> Result<(), NotRemoved> {
        if !keep_versions {
            return self.forget(&folder);
        }
        self.clear(&folder).map_err(|why| match why {
            NoWorkbook::NotKept(why) => why.into(),
            _ => NotRemoved::Open(name_of(&folder.card.csv)),
        })?;
        folder.leave_workbook(self.0);
        if folder.holds_only_notes(self.0)? {
            folder.delete(self.0)?;
        }
        Ok(())
    }

    /// True: nothing is left in our folder, so it is gone too.
    fn remove_shared(&self, keep_versions: bool) -> Result<bool, NotKept> {
        let (own, home) = (Own(self.0), self.0.home());
        for name in shared::OURS {
            own.remove(&home.join(name))?;
            own.remove(&with_end(&home.join(name), ".tmp"))?;
        }
        self.remove_untouched_samples()?;
        let files = self.path(FILES);
        // without the versions, what is left there now are starts that broke off
        if !keep_versions || own.names(&files)?.is_empty() {
            own.remove_folder(&files)?;
        }
        let is_empty = own.names(&home)?.is_empty();
        if is_empty {
            own.remove_folder(&home)?;
        }
        Ok(is_empty)
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.0.home().join(name)
    }
}

/// A CSV that had this name before has its own versions, and they are not mixed with those of another one.
fn is_new(known: &[Folder], csv: &Path) -> bool {
    !known.iter().any(|folder| folder.is_for(csv))
}

fn in_order(mut folders: Vec<Folder>) -> Vec<Folder> {
    give_each_workbook_to_one(&mut folders);
    folders.sort_by_key(|folder| Reverse(folder.last_used()));
    folders
}

/// When a break came while a workbook went over to a second file, two folders name it.
fn give_each_workbook_to_one(folders: &mut [Folder]) {
    let books = folders
        .iter()
        .filter_map(|folder| folder.card.workbook.as_ref());
    let mut owners: HashMap<String, u32> = HashMap::new();
    for book in books {
        let turn = owners.entry(book.name.to_lowercase()).or_default();
        *turn = book.turn.max(*turn);
    }
    for folder in folders {
        let is_its_own =
            |book: &mut Workbook| owners.get(&book.name.to_lowercase()) == Some(&book.turn);
        folder.card.workbook = folder.card.workbook.take_if(is_its_own);
    }
}

/// Windows has a second, short name for many files: `PRODUC~1.CSV`.
fn may_be_one(name: &str, other: &str) -> bool {
    name.to_lowercase() == other.to_lowercase() || name.contains('~') || other.contains('~')
}
