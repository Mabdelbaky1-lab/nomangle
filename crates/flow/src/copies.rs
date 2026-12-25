//! What a person does with our copies of one CSV that is not open: she brings an earlier version back, or deletes all of them.

use std::path::{Path, PathBuf};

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
        /// With their numbers. An old version goes only when a writing has worked, so they are right as long as this question stands there.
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
            Err(why) => match Rescue::after(why) {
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
        let writes = matches!(self.asks, Asks::Which { .. } | Asks::Rescue(_)) && id == id::MAIN;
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
                let version = versions.get(*chosen);
                self.asks = match bring_back(world, w, &mut self.folder, version) {
                    Ok(at) => Asks::Back(at),
                    Err(NotBack::Rescue(what)) => Asks::Rescue(what),
                    Err(NotBack::Why(why)) => return Err(why),
                };
                Ok(After::Stay)
            }
            // nothing is written without the question: which version?
            (Asks::Back(_), id::UNDO) => {
                self.asks = Asks::which(world, w, &self.folder)?;
                Ok(After::Stay)
            }
            (Asks::Back(_), id::SHOW_IN_FOLDER) => Ok(After::Show(self.folder.card.csv.clone())),
            (Asks::Rescue(what), id::MAIN) => {
                match put_back(world, w, &mut self.folder, *what) {
                    Ok(at) => self.asks = Asks::Back(at),
                    Err((what, why)) => {
                        self.asks = Asks::Rescue(what);
                        return Err(why);
                    }
                }
                Ok(After::Stay)
            }
            (Asks::Rescue(_), id::SHOW_IN_FOLDER) => {
                let kept = self.folder.from_before(world);
                Ok(kept.map_or(After::Stay, |(_, path)| After::Show(path)))
            }
            (Asks::Delete { .. }, id::ANSWER) => self.delete(world, w),
            _ => Ok(After::Stay),
        }
    }

    fn name(&self) -> String {
        name_of(&self.folder.card.csv)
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
        let versions = versions(world, w, folder)?;
        Ok(Asks::Which {
            versions,
            chosen: 0,
        })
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

// ---- the same steps for a CSV that is open

/// Why a version is not back.
pub(crate) enum NotBack {
    /// The CSV itself is in danger now, and the window speaks of nothing else.
    Rescue(Rescue),
    Why(Why),
}

/// The newest first, with their numbers. There is at least one.
pub(crate) fn versions<W: World>(
    world: &W,
    w: Words,
    folder: &Folder,
) -> Result<Vec<(usize, Version)>, Why> {
    let versions = folder.versions(world);
    match versions.is_empty() {
        true => Err(nothing_to_undo(w, folder)),
        false => Ok(versions),
    }
}

/// -> the time by which the person knows the version that stands there now
pub(crate) fn bring_back<W: World>(
    world: &W,
    w: Words,
    folder: &mut Folder,
    version: Option<&(usize, Version)>,
) -> Result<Moment, NotBack> {
    let Some((number, version)) = version else {
        return Err(NotBack::Why(nothing_to_undo(w, folder)));
    };
    let kept = folder.version_at(*number).unwrap_or_default();
    let Err(why) = Home(world).undo(folder, *number) else {
        return Ok(version.at());
    };
    Err(match Rescue::after(why) {
        Some(what) => NotBack::Rescue(what),
        None => NotBack::Why(not_undone(world, w, folder, why, &kept)),
    })
}

/// After one of the two worst ends: the version from before comes back. `what`: what the window says now. It goes on saying it when this does not work,
/// and only the reason why it is still so comes below it.
pub(crate) fn put_back<W: World>(
    world: &W,
    w: Words,
    folder: &mut Folder,
    what: Rescue,
) -> Result<Moment, (Rescue, Why)> {
    let version = folder.from_before(world);
    let (at, kept) = version.map_or((world.now(), PathBuf::new()), |(version, path)| {
        (version.at(), path)
    });
    let Err(why) = Home(world).put_back(folder) else {
        return Ok(at);
    };
    let holder = folder.holder(world, why);
    let said = reasons::not_put_back(w, why, holder.as_deref(), &kept);
    Err((Rescue::after(why).unwrap_or(what), said))
}

fn nothing_to_undo(w: Words, folder: &Folder) -> Why {
    let file = isolated(&name_of(&folder.card.csv));
    vec![w.t("no.nothing-to-undo", &[("file", &file)])]
}

fn not_undone<W: World>(world: &W, w: Words, folder: &Folder, why: Stopped, kept: &Path) -> Why {
    let holder = folder.holder(world, why);
    reasons::not_undone(w, folder, why, holder.as_deref(), kept)
}
