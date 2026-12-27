//! Everything that writes into a CSV: the button "Write", the second file, and an earlier version that comes back.

use std::mem;

use nomangle_core::Stop;

use crate::copies::{self, NotBack};
use crate::folder::{Finished, Folder, Stopped};
use crate::home::Home;
use crate::names::{name_of, sha256};
use crate::numbers::Did;
use crate::pages::{AfterWriting, Rescue, Second, Version};
use crate::reasons;
use crate::save::Save;
use crate::session::Act;
use crate::shared::Logged;
use crate::texts::Words;
use crate::world::{Moment, Trouble, World};

use super::{Above, Again, Below, Step, Stuck, Work};

pub(super) struct SecondFile {
    name: String,
    /// It goes into our folder.
    ours: bool,
}

impl SecondFile {
    fn of<W: World>(world: &W, w: Words, folder: &Folder) -> SecondFile {
        let (path, ours) = Home(world).second_name(&folder.card.csv, w);
        SecondFile {
            name: name_of(&path),
            ours,
        }
    }

    /// `is_apart`: somebody else has changed the CSV.
    pub(super) fn said(&self, is_apart: bool) -> Second<'_> {
        Second {
            name: &self.name,
            ours: self.ours,
            is_apart,
        }
    }
}

impl Work {
    /// The person has pressed "Write", or has agreed to it before for everything that is plain.
    pub(super) fn write<W: World>(&mut self, world: &W, w: Words) -> Step {
        let save = self.below.to_write();
        let Some((save, new)) = save.and_then(|save| Some((save, save.new_csv()?))) else {
            return Step::Show(vec![]);
        };
        let (did, open) = (new.did, save.open());
        let finished = Finished {
            data: new.data,
            rows: &new.rows,
            did,
        };
        let Err(why) = self.folder.write(world, &finished) else {
            return self.has_written(world, did, open, None);
        };
        if let Below::List(save)
        | Below::Stuck(Stuck {
            save: Some(save), ..
        }) = mem::replace(&mut self.below, Below::Waiting)
        {
            self.not_written(world, w, save, why);
        }
        Step::Show(vec![])
    }

    /// The CSV on the disk is ours now, with these bytes. `second`: it is a second file, and nothing stood there before. True: somebody else has changed the first one.
    fn has_written<W: World>(
        &mut self,
        world: &W,
        did: Did,
        open: usize,
        second: Option<bool>,
    ) -> Step {
        Home(world).log(Logged::Written);
        self.folder.note_written(world, open == 0);
        self.csv = world.stamp(&self.folder.card.csv).ok();
        self.facts.changed = false;
        self.facts.unwritten = None;
        self.facts.read_only = self.csv.is_some_and(|stamp| stamp.read_only);
        let in_excel = self.is_in_excel(world);
        self.below = Below::Written(AfterWriting {
            did,
            open,
            by_itself: false,
            in_excel,
            is_new: second.is_some(),
            is_apart: second == Some(true),
        });
        Step::Show(if in_excel {
            vec![Act::BackToExcel]
        } else {
            vec![]
        })
    }

    /// The CSV is as it was. Now the window says why, and what can be done.
    pub(super) fn not_written<W: World>(
        &mut self,
        world: &W,
        w: Words,
        save: Box<Save>,
        why: Stopped,
    ) {
        Home(world).log(Logged::Stopped(why.stop.code()));
        if let Some(what) = Rescue::after(why) {
            self.below = Below::Rescue(what);
            return;
        }
        let csv = &self.folder.card.csv;
        let second = || SecondFile::of(world, w, &self.folder);
        if why.stop == Stop::CsvChanged {
            let stands_there = world.read(csv).map(|data| sha256(&data));
            let is_own = stands_there.is_ok_and(|sha256| self.folder.is_ours(&sha256));
            self.facts.changed = !is_own;
            let at = world.stamp(csv).map(|stamp| stamp.changed);
            self.below = Below::Conflict {
                save,
                at: at.unwrap_or_else(|_| world.now()),
                is_own,
                second: second(),
            };
            return;
        }
        let is_protected = why.why == Some(Trouble::Protected);
        let kept = save.new_csv().filter(|_| is_protected);
        let kept = kept.and_then(|new| self.folder.keep_finished(world, new.data).ok());
        let holder = self.folder.holder(world, why);
        let said = reasons::not_written(
            w,
            &self.file(),
            why,
            holder.as_deref(),
            &kept.unwrap_or_default(),
        );
        let second = can_be_a_second(why).then(second);
        self.below = Below::Stuck(Stuck {
            is_there: why.stop == Stop::NotReadAgain,
            why: said,
            again: if helps_again(why) {
                Again::Write
            } else {
                Again::No
            },
            save: Some(save),
            second,
        });
    }

    /// "Save my version as a second file". From then on everything here belongs to that one.
    pub(super) fn write_second<W: World>(&mut self, world: &W, w: Words) -> Step {
        let (Below::Conflict { save, .. }
        | Below::Stuck(Stuck {
            save: Some(save), ..
        })) = &self.below
        else {
            return Step::Show(vec![]);
        };
        let Some(new) = save.second_csv() else {
            return self.stay(vec![w.without_link("changed.back", &[]).text]);
        };
        let (did, open) = (new.did, save.open());
        let is_apart = matches!(self.below, Below::Conflict { is_own: false, .. });
        let finished = Finished {
            data: new.data,
            rows: &new.rows,
            did,
        };
        match Home(world).second(&mut self.folder, w, &finished) {
            Ok(second) => {
                self.folder = second;
                self.has_written(world, did, open, Some(is_apart))
            }
            Err(why) => self.stay(reasons::own_folder(w, &why)),
        }
    }

    // ---- back

    pub(super) fn bring_back<W: World>(
        &mut self,
        world: &W,
        w: Words,
        versions: Vec<(usize, Version)>,
        chosen: usize,
    ) -> Step {
        let version = versions.get(chosen);
        match copies::bring_back(world, w, &mut self.folder, version) {
            Ok(at) => self.is_back(world, at),
            Err(NotBack::Rescue(what)) => {
                self.below = Below::Rescue(what);
                Step::Show(vec![])
            }
            Err(NotBack::Why(why)) => {
                self.above = Some(Above::Undo { versions, chosen });
                self.stay(why)
            }
        }
    }

    pub(super) fn put_back<W: World>(&mut self, world: &W, w: Words, what: Rescue) -> Step {
        match copies::put_back(world, w, &mut self.folder, what) {
            Ok(at) => {
                let step = self.is_back(world, at);
                match mem::take(&mut self.is_behind) {
                    true => self.compare_again(world, w),
                    false => step,
                }
            }
            Err((what, why)) => {
                self.below = Below::Rescue(what);
                self.stay(why)
            }
        }
    }

    /// The workbook still holds what was taken back. So the next save is shown, and nothing of it is written by itself.
    fn is_back<W: World>(&mut self, world: &W, at: Moment) -> Step {
        self.csv = world.stamp(&self.folder.card.csv).ok();
        self.facts.changed = false;
        self.facts.unwritten = None;
        self.shows_next = true;
        self.below = Below::Undone {
            at,
            in_excel: self.is_in_excel(world),
        };
        Step::Show(vec![])
    }
}

/// The new CSV cannot take the place of the old one, and that does not pass by itself. Beside it or in our folder there is a place for it.
fn can_be_a_second(why: Stopped) -> bool {
    let is_there = why.stop == Stop::NotReadAgain;
    !is_there
        && matches!(
            why.why,
            Some(
                Trouble::Gone
                    | Trouble::ReadOnly
                    | Trouble::NoRight
                    | Trouble::OwnRights
                    | Trouble::SecondName
                    | Trouble::Private
            )
        )
}

/// Somebody can put the file back or take the protection away. Rights of its own, a second name and a folder that Windows keeps private stay.
fn helps_again(why: Stopped) -> bool {
    !matches!(
        why.why,
        Some(Trouble::OwnRights | Trouble::SecondName | Trouble::Private)
    )
}
