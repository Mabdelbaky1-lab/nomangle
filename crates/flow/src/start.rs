//! The windows before a CSV is open: `first` or `home`, and the questions that stand above them.
//!
//! After each event the page is made anew from what is known here. So there is one way from the state to the page, and no page can be forgotten.

use std::path::PathBuf;

use crate::copies::{self, After, Copies, Why};
use crate::folder::Folder;
use crate::home::Home;
use crate::names::name_of;
use crate::own::NotKept;
use crate::page::{Page, id};
use crate::pages::{self, Recent};
use crate::reasons;
use crate::session::{Act, Event};
use crate::texts::Words;
use crate::world::{Lang, Stands, World};

/// So many files stand in `home`. Who looks for an older one opens it as every other CSV, and it is known.
const MOST_RECENT: usize = 50;

/// What the session has to do after an event, besides showing the page as it is now.
#[derive(Clone, PartialEq, Debug)]
pub enum Next {
    Nothing,
    Do(Act),
    /// The person has chosen this CSV.
    Open(PathBuf),
}

pub struct Start {
    /// The CSV files that were opened here, the one that was used last first. None: the window is `first`, else it is `home`.
    files: Vec<Folder>,
    selected: usize,
    /// The box in `first`: shall we stand in the right-click menu? Nothing is done before one of the two big buttons is pressed.
    wants_entry: bool,
    above: Option<Above>,
    /// Why the last thing that the person has done was not possible.
    why: Why,
}

/// A question above the first window. Its X goes back.
enum Above {
    /// `bytes`: how big our folder is, when there is one.
    Pc {
        bytes: Option<u64>,
    },
    /// `versions`: how big they are, when there are any. `keep`: the box.
    Remove {
        versions: Option<u64>,
        keep: bool,
    },
    Removed,
    Copies(Box<Copies>),
}

impl Above {
    fn pc<W: World>(world: &W) -> Above {
        let home = Home(world);
        Above::Pc {
            bytes: home.is_there().then(|| home.size()),
        }
    }

    fn remove<W: World>(world: &W, keep: bool) -> Above {
        Above::Remove {
            versions: Home(world).size_of_versions(),
            keep,
        }
    }
}

impl Start {
    pub fn new<W: World>(world: &W, w: Words) -> Start {
        let mut start = Start {
            files: vec![],
            selected: 0,
            wants_entry: may_have_an_entry(world),
            above: None,
            why: vec![],
        };
        if let Err(why) = start.read_files(world) {
            start.why = reasons::own_folder(w, &why);
        }
        start
    }

    /// Everything of ours is gone, and nothing may come back.
    pub fn is_removed(&self) -> bool {
        matches!(self.above, Some(Above::Removed))
    }

    // ---- what a person sees

    pub fn page<W: World>(&self, world: &W, w: Words) -> Page {
        let page = match &self.above {
            None if self.files.is_empty() => {
                let program = world.program();
                pages::first(w, world.stands(), self.wants_entry, program.as_deref())
            }
            None => {
                let files: Vec<Recent> = self.files.iter().map(Folder::recent).collect();
                pages::home(
                    w,
                    &files,
                    self.selected,
                    world.now(),
                    world.program().is_some(),
                )
            }
            Some(Above::Pc { bytes }) => {
                let folder = world.home().to_string_lossy().into_owned();
                pages::pc(w, &folder, *bytes, world.has_menu_entry(), world.stands())
            }
            Some(Above::Remove { versions, keep }) => pages::remove(w, *versions, *keep),
            Some(Above::Removed) => {
                pages::removed(w, &world.exe().to_string_lossy(), world.stands())
            }
            Some(Above::Copies(copies)) => copies.page(world, w),
        };
        let page = match world.has_another_entry() {
            true => pages::with_another_entry(w, page),
            false => page,
        };
        pages::with_reason(page, &self.why)
    }

    /// While this event is worked on. `now`: the page as it is.
    pub fn busy(&self, w: Words, now: &Page, event: &Event) -> Option<Page> {
        let Event::Press(_, id) = event else {
            return None;
        };
        let file = match (&self.above, *id) {
            (Some(Above::Copies(copies)), id) => return copies.busy(w, now, id),
            (None, id::LIST) => name_of(&self.marked()?.card.csv),
            (None, id::SAMPLE) => w.t("sample.file", &[]),
            _ => return None,
        };
        Some(pages::opening(w, &file, false))
    }

    // ---- what a person does

    pub fn on<W: World>(&mut self, world: &W, w: Words, event: &Event) -> Next {
        let done = match event {
            Event::Open(csv) => {
                self.go_back(world);
                Ok(Next::Open(csv.clone()))
            }
            Event::Press(_, id) => self.press(world, w, *id),
            Event::Tick(_, on) => self.tick(world, w, *on),
            Event::Select(_, line) => {
                self.selected = *line;
                Ok(Next::Nothing)
            }
            Event::Choose(_, line) => {
                if let Some(Above::Copies(copies)) = &mut self.above {
                    copies.choose(*line);
                }
                Ok(Next::Nothing)
            }
            Event::Language(lang) => keep_language(world, w, *lang),
            Event::Look => {
                self.look_again(world);
                return Next::Nothing;
            }
            // nothing is open in Excel, nothing is searched, and the place of the window is known to the session
            Event::Saved(_)
            | Event::Closed
            | Event::NotOpened(_)
            | Event::NoAnswer
            | Event::Search(..)
            | Event::Moved(_) => return Next::Nothing,
        };
        self.why = done.as_ref().err().cloned().unwrap_or_default();
        done.unwrap_or(Next::Nothing)
    }

    fn press<W: World>(&mut self, world: &W, w: Words, id: u16) -> Result<Next, Why> {
        match (&mut self.above, id) {
            (None, _) => return self.press_below(world, w, id),
            (Some(Above::Copies(copies)), _) => match copies.press(world, w, id)? {
                After::Stay => {}
                After::Show(file) => return Ok(Next::Do(Act::ShowInFolder(file))),
                After::Close => self.go_back(world),
            },
            (Some(Above::Pc { .. }), id::SHOW_IN_FOLDER) => {
                return Ok(Next::Do(Act::ShowFolder(world.home())));
            }
            (Some(Above::Pc { .. }), id::LICENCES) => return self.show_licences(world, w),
            (Some(Above::Pc { .. }), id::REMOVE) => self.above = Some(Above::remove(world, true)),
            (Some(Above::Pc { .. }), id::HARMLESS) => self.go_back(world),
            (Some(Above::Remove { keep, .. }), id::MAIN) => {
                let keep = *keep;
                self.remove(world, w, keep)?;
            }
            (Some(Above::Remove { .. }), id::HARMLESS) => self.above = Some(Above::pc(world)),
            (Some(Above::Removed), id::SHOW_IN_FOLDER) => {
                return Ok(Next::Do(Act::ShowInFolder(world.exe())));
            }
            (Some(Above::Removed), id::HARMLESS) => return Ok(Next::Do(Act::End(0))),
            _ => {}
        }
        Ok(Next::Nothing)
    }

    /// `first` and `home`.
    fn press_below<W: World>(&mut self, world: &W, w: Words, id: u16) -> Result<Next, Why> {
        let marked = self.marked().map(|file| file.card.csv.clone());
        match (id, marked) {
            (id::OPEN, None) => {
                self.keep_wish(world, w)?;
                return Ok(Next::Do(Act::PickFile));
            }
            (id::OPEN, Some(_)) => return Ok(Next::Do(Act::PickFile)),
            (id::SAMPLE, _) => {
                self.keep_wish(world, w)?;
                let sample = Home(world).sample(w);
                let sample = sample.map_err(|why| reasons::own_folder(w, &why))?;
                return Ok(Next::Open(sample));
            }
            (id::LIST, Some(csv)) => return Ok(Next::Open(csv)),
            (id::UNDO, Some(csv)) => {
                self.above = Some(Above::Copies(Copies::to_undo(world, w, &csv)?.into()));
            }
            (id::FORGET, Some(csv)) => {
                self.above = Some(Above::Copies(Copies::to_delete(world, w, &csv)?.into()));
            }
            (id::WHAT_CHANGES, _) => self.above = Some(Above::pc(world)),
            (id::HARMLESS, _) => return Ok(Next::Do(Act::End(0))),
            _ => {}
        }
        Ok(Next::Nothing)
    }

    fn tick<W: World>(&mut self, world: &W, w: Words, on: bool) -> Result<Next, Why> {
        match &mut self.above {
            None if self.files.is_empty() => self.wants_entry = on,
            None => self.write_without_asking(world, w, on)?,
            Some(Above::Pc { .. }) => {
                let changed = change_entry(world, w, on);
                self.wants_entry = world.has_menu_entry(); // both boxes for the entry say the same
                changed?;
            }
            Some(Above::Remove { keep, .. }) => *keep = on,
            Some(Above::Removed | Above::Copies(_)) => {}
        }
        Ok(Next::Nothing)
    }

    // ---- the files

    fn marked(&self) -> Option<&Folder> {
        self.files.get(self.selected)
    }

    /// The marked file stays marked, wherever it stands now.
    fn read_files<W: World>(&mut self, world: &W) -> Result<(), NotKept> {
        let marked = self.marked().map(|file| file.path.clone());
        self.files = Home(world).folders()?;
        self.files.truncate(MOST_RECENT);
        let is_marked = |file: &Folder| marked.as_ref() == Some(&file.path);
        self.selected = self.files.iter().position(is_marked).unwrap_or(0);
        if !self.files.is_empty() {
            // `home` has no box for the entry. When `first` comes again one day, its box says what is so
            self.wants_entry = world.has_menu_entry();
        }
        Ok(())
    }

    /// Another window of ours can have opened or written a CSV in the meantime. When that is so, what was said before is old too.
    fn look_again<W: World>(&mut self, world: &W) {
        if self.above.is_some() {
            return;
        }
        let before = self.files.clone();
        // Nobody has asked for it, so an error is not said. Who does something with a file learns why it is not possible
        if self.read_files(world).is_ok() && self.files != before {
            self.why.clear();
        }
    }

    fn go_back<W: World>(&mut self, world: &W) {
        if let Some(Above::Copies(copies)) = self.above.take() {
            copies.release(world);
        }
        self.look_again(world);
    }

    /// The box in `home`: "Always write this file without asking".
    fn write_without_asking<W: World>(&mut self, world: &W, w: Words, on: bool) -> Result<(), Why> {
        let Some(marked) = self.marked() else {
            return Ok(());
        };
        let mut folder = copies::take(world, w, &marked.card.csv)?;
        folder.card.always = on;
        let kept = folder.save(world);
        world.release(&folder.card.csv);
        self.look_again(world);
        kept.map_err(|why| reasons::own_folder(w, &why))
    }

    // ---- our traces on this PC

    /// The entry in the right-click menu becomes what the box in `first` says. When Windows refuses that, the box says what is so, and the next press goes on.
    fn keep_wish<W: World>(&mut self, world: &W, w: Words) -> Result<(), Why> {
        if !may_have_an_entry(world) || self.wants_entry == world.has_menu_entry() {
            return Ok(());
        }
        let changed = change_entry(world, w, self.wants_entry);
        self.wants_entry = world.has_menu_entry();
        changed
    }

    fn show_licences<W: World>(&mut self, world: &W, w: Words) -> Result<Next, Why> {
        let licences = Home(world).licences();
        self.above = Some(Above::pc(world)); // our folder can be a new one
        let licences = licences.map_err(|why| reasons::own_folder(w, &why))?;
        Ok(Next::Do(Act::OpenText(licences)))
    }

    fn remove<W: World>(&mut self, world: &W, w: Words, keep: bool) -> Result<(), Why> {
        let removed = Home(world).remove(keep);
        self.above = Some(match removed {
            Ok(_) => Above::Removed,
            Err(_) => Above::remove(world, keep),
        });
        removed
            .map(drop)
            .map_err(|why| reasons::not_removed(w, &why))
    }
}

fn may_have_an_entry<W: World>(world: &W) -> bool {
    world.stands() != Stands::Temporary
}

fn change_entry<W: World>(world: &W, w: Words, on: bool) -> Result<(), Why> {
    let changed = world.set_menu_entry(on);
    changed.map_err(|error| reasons::no_entry(w, world.trouble(&error, &world.exe())))
}

fn keep_language<W: World>(world: &W, w: Words, lang: Lang) -> Result<Next, Why> {
    let kept = Home(world).change_settings(|settings| settings.language = Some(lang));
    kept.map(|()| Next::Nothing)
        .map_err(|why| reasons::own_folder(w, &why))
}
