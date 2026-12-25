//! What a person does with our copies of one CSV that is not open: she brings an earlier version back, or deletes all of them.

use std::path::{Path, PathBuf};

use nomangle_core::Stop;

use crate::folder::{Folder, Old, Stopped};
use crate::home::{Home, NotRemoved};
use crate::names::name_of;
use crate::page::{Page, id};
use crate::pages::{self, Rescue, Version};
use crate::reasons;
use crate::texts::{Words, isolated};
use crate::world::{Moment, World};

/// Why something was not possible just now, one sentence after the other. The window stays and shows it, so the person can try once more.
pub type Why = Vec<String>;

/// The windows about one CSV. It is ours alone as long as one of them stands there, so whoever closes them calls `release`.
pub struct Copies {
    folder: Folder,
    asks: Asks,
}

enum Asks {
    /// Which version shall come back?
    Which {
        versions: Vec<(usize, Version)>,
        chosen: usize,
    },
    /// The one from this time is back. This step can be taken back too.
    Back(Moment),
    Rescue(Rescue),
    Delete {
        bytes: u64,
        /// What would be lost besides the versions.
        warnings: Vec<String>,
    },
}

/// What comes after an answer.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum After {
    Stay,
    /// This file, in its folder.
    Show(PathBuf),
    Close,
}

/// This CSV, for our program alone: until `World::release` or our end.
pub fn take<W: World>(world: &W, w: Words, csv: &Path) -> Result<Folder, Why> {
    let taken = Home(world).take(csv);
    let taken = taken.map_err(|why| reasons::own_folder(w, &why))?;
    taken.ok_or_else(|| reasons::not_removed(w, &NotRemoved::Open(name_of(csv))))
}

impl Copies {
    /// "Undo…"
    pub fn to_undo<W: World>(world: &W, w: Words, csv: &Path) -> Result<Copies, Why> {
        Copies::ask(world, w, csv, |folder| match folder.load(world) {
            Ok(_) => Asks::which(world, w, folder),
            Err(why) => match rescue_after(why) {
                Some(rescue) => Ok(Asks::Rescue(rescue)),
                None => Err(not_undone(world, w, folder, why, &folder.path)),
            },
        })
    }

    /// "Delete the copies of this file…"
    pub fn to_delete<W: World>(world: &W, w: Words, csv: &Path) -> Result<Copies, Why> {
        Copies::ask(world, w, csv, |folder| Asks::delete(world, w, folder))
    }

    /// When there is nothing to ask, the CSV is free again at once.
    fn ask<W: World>(
        world: &W,
        w: Words,
        csv: &Path,
        question: impl FnOnce(&mut Folder) -> Result<Asks, Why>,
    ) -> Result<Copies, Why> {
        let mut folder = take(world, w, csv)?;
        match question(&mut folder) {
            Ok(asks) => Ok(Copies { folder, asks }),
            Err(why) => {
                world.release(&folder.card.csv);
                Err(why)
            }
        }
    }

    pub fn release<W: World>(&self, world: &W) {
        world.release(&self.folder.card.csv);
    }

    pub fn page<W: World>(&self, world: &W, w: Words) -> Page {
        let (file, now) = (self.name(), world.now());
        match &self.asks {
            Asks::Which { versions, chosen } => {
                let versions: Vec<Version> = versions.iter().map(|(_, it)| it.clone()).collect();
                pages::undo(w, &file, &versions, *chosen, now)
            }
            Asks::Back(at) => pages::undone(w, &file, *at, now, false),
            Asks::Rescue(what) => pages::rescue(w, &file, *what),
            Asks::Delete { bytes, warnings } => pages::forget(w, &file, *bytes, warnings),
        }
    }

    /// While the CSV is written.
    pub fn busy(&self, w: Words, now: &Page, id: u16) -> Option<Page> {
        let writes = matches!(
            (&self.asks, id),
            (Asks::Which { .. } | Asks::Rescue(_), id::MAIN) | (Asks::Back(_), id::UNDO)
        );
        writes.then(|| pages::writing(w, &self.name(), now))
    }

    pub fn choose(&mut self, line: usize) {
        if let Asks::Which { chosen, .. } = &mut self.asks {
            *chosen = line;
        }
    }

    pub fn press<W: World>(&mut self, world: &W, w: Words, id: u16) -> Result<After, Why> {
        match (&self.asks, id) {
            (_, id::HARMLESS) => Ok(After::Close),
            (Asks::Which { versions, chosen }, id::MAIN) => {
                let version = versions.get(*chosen).cloned();
                self.bring_back(world, w, version)
            }
            (Asks::Back(_), id::UNDO) => {
                let newest = self.folder.versions(world).into_iter().next();
                self.bring_back(world, w, newest)
            }
            (Asks::Back(_), id::SHOW_IN_FOLDER) => Ok(After::Show(self.folder.card.csv.clone())),
            (Asks::Rescue(_), id::MAIN) => self.put_back(world, w),
            (Asks::Rescue(_), id::SHOW_IN_FOLDER) => {
                let kept = self.folder.newest(world);
                Ok(kept.map_or(After::Stay, |(_, path)| After::Show(path)))
            }
            (Asks::Delete { .. }, id::ANSWER) => self.delete(world, w),
            _ => Ok(After::Stay),
        }
    }

    fn name(&self) -> String {
        name_of(&self.folder.card.csv)
    }

    fn bring_back<W: World>(
        &mut self,
        world: &W,
        w: Words,
        version: Option<(usize, Version)>,
    ) -> Result<After, Why> {
        let Some((number, version)) = version else {
            return Err(nothing_to_undo(w, &self.folder));
        };
        let kept = self.folder.version_at(number).unwrap_or_default();
        let undone = Home(world).undo(&mut self.folder, number);
        let Err(why) = undone else {
            self.asks = Asks::Back(version.at());
            return Ok(After::Stay);
        };
        if let Some(rescue) = rescue_after(why) {
            self.asks = Asks::Rescue(rescue);
            return Ok(After::Stay);
        }
        if let Asks::Which { versions, .. } = &mut self.asks {
            // the numbers are other ones when an old version has gone
            *versions = self.folder.versions(world);
        }
        Err(not_undone(world, w, &self.folder, why, &kept))
    }

    /// The window says already what has happened. So only the reason why that is still so comes below it.
    fn put_back<W: World>(&mut self, world: &W, w: Words) -> Result<After, Why> {
        let newest = self.folder.newest(world);
        let (at, kept) = newest.map_or((world.now(), PathBuf::new()), |(version, path)| {
            (version.at(), path)
        });
        let Err(why) = Home(world).put_back(&mut self.folder) else {
            self.asks = Asks::Back(at);
            return Ok(After::Stay);
        };
        if let Some(rescue) = rescue_after(why) {
            self.asks = Asks::Rescue(rescue);
        }
        let holder = self.folder.holder(world, why);
        Err(reasons::not_put_back(w, why, holder.as_deref(), &kept))
    }

    fn delete<W: World>(&mut self, world: &W, w: Words) -> Result<After, Why> {
        let now = Asks::delete(world, w, &self.folder)?;
        if !self.asks.has_said_all_of(&now) {
            self.asks = now;
            return Ok(After::Stay);
        }
        match Home(world).forget(&self.folder) {
            Ok(()) => Ok(After::Close),
            Err(why) => Err(reasons::not_removed(w, &why)),
        }
    }
}

impl Asks {
    fn which<W: World>(world: &W, w: Words, folder: &Folder) -> Result<Asks, Why> {
        let versions = folder.versions(world);
        match versions.is_empty() {
            true => Err(nothing_to_undo(w, folder)),
            false => Ok(Asks::Which {
                versions,
                chosen: 0,
            }),
        }
    }

    fn delete<W: World>(world: &W, w: Words, folder: &Folder) -> Result<Asks, Why> {
        let csv = &folder.card.csv;
        let old = folder.old_workbook(world);
        let pending = match old.map_err(|why| reasons::own_folder(w, &why))? {
            Old::InExcel => {
                return Err(reasons::not_removed(w, &NotRemoved::Open(name_of(csv))));
            }
            Old::Perhaps(_) => reasons::not_removed(w, &NotRemoved::Pending(name_of(csv))),
            Old::NothingNew => vec![],
        };
        // then our copies can be the last ones
        let gone = world.stamp(csv).err();
        let gone = gone.map(|error| reasons::not_read(w, world.trouble(&error, csv), None));
        Ok(Asks::Delete {
            bytes: Home(world).size_of(folder),
            warnings: pending.into_iter().chain(gone).collect(),
        })
    }

    /// Somebody can have saved in Excel while the question stood there. A person says yes only to what she has read.
    fn has_said_all_of(&self, now: &Asks) -> bool {
        match (self, now) {
            (Asks::Delete { warnings: said, .. }, Asks::Delete { warnings, .. }) => {
                warnings.iter().all(|warning| said.contains(warning))
            }
            _ => false,
        }
    }
}

fn rescue_after(why: Stopped) -> Option<Rescue> {
    match why.stop {
        Stop::CsvLost => Some(Rescue::Lost),
        Stop::CheckAfter => Some(Rescue::CheckAfter),
        _ => None,
    }
}

fn nothing_to_undo(w: Words, folder: &Folder) -> Why {
    let file = isolated(&name_of(&folder.card.csv));
    vec![w.t("no.nothing-to-undo", &[("file", &file)])]
}

fn not_undone<W: World>(world: &W, w: Words, folder: &Folder, why: Stopped, kept: &Path) -> Why {
    let holder = folder.holder(world, why);
    reasons::not_undone(w, folder, why, holder.as_deref(), kept)
}
