//! A save: what is new in the workbook, compared with the CSV on the disk. And what the person does with it before anything is written.

use std::mem;

use nomangle_core::{Note, Refused, Stop};

use crate::folder::Stopped;
use crate::home::Home;
use crate::names::sha256;
use crate::own::NotKept;
use crate::pages::Same;
use crate::reasons;
use crate::save::{Files, Place, Save};
use crate::session::Act;
use crate::shared::Logged;
use crate::texts::Words;
use crate::world::{Trouble, World};

use super::{Above, Again, Below, Excel, InTheList, Step, Stuck, Why, Work};

/// Which save a comparison has found, and which CSV it was compared with.
enum Compared {
    /// The one on the disk: we have written it, or it was opened.
    Ours(Box<Save>),
    /// The one that was opened, because somebody else has written the one on the disk.
    Foreign(Box<Save>),
    /// The same, because there is none on the disk.
    Gone(Box<Save>),
}

/// The workbook cannot be compared.
pub(super) struct NotCompared {
    why: Why,
    again: bool,
    /// For the log.
    code: &'static str,
}

impl NotCompared {
    /// Our own folder cannot be read or written.
    pub(super) fn own(w: Words, why: &NotKept) -> NotCompared {
        NotCompared {
            why: reasons::own_folder(w, why),
            again: true,
            code: "own-folder",
        }
    }

    fn refused(w: Words, why: &Refused) -> NotCompared {
        NotCompared {
            why: vec![reasons::refused(w, why)],
            again: why.try_again(),
            code: why.code(),
        }
    }
}

impl Work {
    pub(super) fn saved<W: World>(&mut self, world: &W, w: Words, workbook: &[u8]) -> Step {
        self.excel = Excel::Open;
        if let Below::Rescue(_) = self.below {
            self.is_behind = true;
            return Step::Show(vec![]);
        }
        self.compare(world, w, workbook);
        self.appear()
    }

    /// Our window comes above Excel, without taking the keyboard. For "nothing changed" it does not, but for one time: somebody who has sorted and
    /// saved looks for an answer, and only our window can say that the file keeps its order. The same for somebody who types a value once more after she
    /// has decided that the CSV keeps another one.
    fn appear(&mut self) -> Step {
        let save = match &self.below {
            Below::List(save) => Some(save),
            Below::Same { save, .. } => save.as_ref(),
            _ => None,
        };
        let speaks_of_order = save.is_some_and(|save| save.order_line().is_some());
        let speaks_of_answers = matches!(&self.below, Below::Same { said, .. } if said.held > 0);
        let is_quiet = match self.below {
            Below::Waiting => true,
            Below::Same { .. } => {
                (!speaks_of_order || self.knows_the_order)
                    && (!speaks_of_answers || self.knows_the_answers)
            }
            _ => false,
        };
        self.knows_the_order |= speaks_of_order;
        self.knows_the_answers |= speaks_of_answers;
        Step::Show(if is_quiet { vec![] } else { vec![Act::Appear] })
    }

    /// The workbook as it is on the disk now.
    pub(super) fn compare_again<W: World>(&mut self, world: &W, w: Words) -> Step {
        match world.read(&self.workbook) {
            Ok(workbook) => self.compare(world, w, &workbook),
            Err(error) => {
                let why = NotKept {
                    trouble: world.trouble(&error, &self.workbook),
                    path: self.workbook.clone(),
                };
                return self.stay(reasons::own_folder(w, &why));
            }
        }
        Step::Show(vec![])
    }

    /// What is new in this workbook? Afterwards `below` says it.
    pub(super) fn compare<W: World>(&mut self, world: &W, w: Words, workbook: &[u8]) {
        // The old save goes before there is a new one: with a million rows each of them is more than a gigabyte
        self.below = Below::Waiting;
        self.above = None;
        self.why.clear();
        self.list = InTheList::default();
        self.facts.unwritten = None;
        let is_known = self.folder.has_seen(workbook);
        let may_write = self.folder.card.always && !self.shows_next && !is_known;
        self.shows_next = false;

        let found = match self.find(world, w, workbook) {
            Ok(found) => found,
            Err(not) => return self.not_compared(world, w, not),
        };
        let (Compared::Ours(save) | Compared::Foreign(save) | Compared::Gone(save)) = &found;
        self.note(world, save, workbook);
        match found {
            Compared::Ours(save) => self.settle(world, w, save, may_write),
            Compared::Foreign(save) if save.is_all_written() => {
                let csv = world.read(&self.folder.card.csv);
                let is_own = csv.is_ok_and(|csv| self.folder.is_ours(&sha256(&csv)));
                self.facts.changed = !is_own;
                Home(world).log(Logged::Nothing);
            }
            Compared::Foreign(save) => {
                let why = Stopped {
                    stop: Stop::CsvChanged,
                    why: None,
                };
                self.not_written(world, w, save, why);
            }
            Compared::Gone(save) => {
                let why = Stopped {
                    stop: Stop::CsvGone,
                    why: Some(Trouble::Gone),
                };
                self.not_written(world, w, save, why);
                if let Below::Stuck(stuck) = &mut self.below {
                    // it was not compared with what stands there when the CSV comes back
                    stuck.again = Again::Compare;
                }
            }
        }
    }

    pub(super) fn not_compared<W: World>(&mut self, world: &W, w: Words, not: NotCompared) {
        Home(world).log(Logged::Stopped(not.code));
        let safe = w.t("no.write.safe", &[]);
        self.below = Below::Stuck(Stuck {
            is_there: false,
            why: not.why.into_iter().chain([safe]).collect(),
            again: if not.again { Again::Compare } else { Again::No },
            save: None,
            second: None,
        });
    }

    /// `save` was compared with the CSV on the disk, and that one is ours.
    fn settle<W: World>(&mut self, world: &W, w: Words, save: Box<Save>, may_write: bool) {
        if save.is_all_written() {
            Home(world).log(Logged::Nothing);
            self.below = same(save);
            return;
        }
        let news = save.listing().news;
        Home(world).log(Logged::Changes {
            changed: news.numbers.cells,
            added: news.numbers.added,
            removed: news.numbers.removed,
            unclear: news.asks,
        });
        let is_plain = save.listing().is_plain;
        self.below = Below::List(save);
        if may_write && is_plain {
            self.write(world, w);
            if let Below::Written(after) = &mut self.below {
                after.by_itself = true;
            }
            return;
        }
        if !Home(world).settings().knows_the_list {
            // an error means that the first explanation comes once more
            let _ = Home(world).change_settings(|settings| settings.knows_the_list = true);
        }
    }

    /// What is kept beside the workbook. Without it the person is asked once more, and nothing else happens: so no error stops the work.
    fn note<W: World>(&mut self, world: &W, save: &Save, workbook: &[u8]) {
        self.folder.seen(world, workbook, save.is_all_written());
        let _ = self.folder.keep_answers(world, &save.memory());
        if let Some(key) = &self.key {
            let _ = Home(world).keep_layout(key, save.layout());
        }
    }

    /// First against the CSV on the disk. When that one is not ours, against the one that was opened: so a second file can hold everything.
    fn find<W: World>(
        &self,
        world: &W,
        w: Words,
        workbook: &[u8],
    ) -> Result<Compared, NotCompared> {
        let refused = |why: Refused| NotCompared::refused(w, &why);
        let disk = self.on_the_disk(world, w)?;
        let is_gone = disk.is_none();
        if let Some(disk) = disk
            && let Some(files) = self.with_the_disk(world, w, disk)?
        {
            match self.save_of(world, w, workbook, files) {
                Err(Refused::CsvChanged) => {} // our own note about its rows does not fit it
                found => return found.map(Compared::Ours).map_err(refused),
            }
        }
        let (opened, note) = self.opened(world, w)?;
        let files = Files::from_the_start(opened, note);
        let save = self.save_of(world, w, workbook, files).map_err(refused)?;
        Ok(match is_gone {
            true => Compared::Gone(save),
            false => Compared::Foreign(save),
        })
    }

    /// `None`: there is no CSV any more.
    fn on_the_disk<W: World>(&self, world: &W, w: Words) -> Result<Option<Vec<u8>>, NotCompared> {
        let csv = &self.folder.card.csv;
        let error = match world.read(csv) {
            Ok(disk) => return Ok(Some(disk)),
            Err(error) => error,
        };
        match world.trouble(&error, csv) {
            Trouble::Gone => Ok(None),
            trouble => {
                let holder = world.holder(csv);
                Err(NotCompared {
                    why: vec![reasons::not_read(w, trouble, holder.as_deref())],
                    again: true,
                    code: Stop::CsvInUse.code(),
                })
            }
        }
    }

    /// `None`: somebody else has written the CSV, and nobody knows which of its rows is which.
    fn with_the_disk<W: World>(
        &self,
        world: &W,
        w: Words,
        disk: Vec<u8>,
    ) -> Result<Option<Files>, NotCompared> {
        let (opened, note) = self.opened(world, w)?;
        let rows = self.folder.rows_of(world, &note, &disk);
        let rows = rows.map_err(|why| NotCompared::own(w, &why))?;
        Ok(rows.map(|rows| Files {
            opened,
            note,
            disk,
            rows,
        }))
    }

    /// The CSV as it was opened, and what we have noted about it.
    fn opened<W: World>(&self, world: &W, w: Words) -> Result<(Vec<u8>, Note), NotCompared> {
        let gone = NotKept {
            trouble: Trouble::Gone,
            path: self.folder.path.clone(),
        };
        let opened = self.folder.opened(world);
        let opened = opened.and_then(|opened| opened.ok_or(gone));
        opened.map_err(|why| NotCompared::own(w, &why))
    }

    fn save_of<W: World>(
        &self,
        world: &W,
        w: Words,
        workbook: &[u8],
        files: Files,
    ) -> Result<Box<Save>, Refused> {
        let memory = self.folder.answers(world);
        let is_first = !Home(world).settings().knows_the_list;
        let save = Save::new(w, &self.file(), workbook, files, &memory, is_first);
        save.map(Box::new)
    }

    // ---- in the list

    pub(super) fn open_line(&mut self) -> Step {
        let Below::List(save) = &self.below else {
            return Step::Show(vec![]);
        };
        let InTheList { search, selected } = &self.list;
        match save.listing().question(search, *selected) {
            Some(at) => self.ask(Above::Ask(Place {
                at,
                ..Place::default()
            })),
            None => Step::Show(vec![]),
        }
    }

    pub(super) fn answer<W: World>(
        &mut self,
        world: &W,
        w: Words,
        place: Place,
        pressed: u16,
    ) -> Step {
        let Below::List(save) = &mut self.below else {
            return Step::Show(vec![]);
        };
        match save.answer(place, pressed) {
            Ok(next) => {
                // the CSV does not depend on it: without this note she is asked again after the next save
                let _ = self.folder.keep_answers(world, &save.memory());
                self.above = (next.at < save.open()).then_some(Above::Ask(next));
                self.knows_the_answers = false;
                self.show_when_nothing_is_new(world);
                Step::Show(vec![])
            }
            Err(why) => {
                self.above = Some(Above::Ask(place));
                self.stay(vec![reasons::refused(w, &why)])
            }
        }
    }

    /// The save that this page was made from, also when nothing is new in it.
    pub(super) fn last_save(&self) -> Option<&Save> {
        match &self.below {
            Below::List(save) => Some(save),
            Below::Same { save, .. } => save.as_deref(),
            _ => None,
        }
    }

    /// She wants to answer this question once more. It is open from now on, and when she goes away without an answer, it stands in the list again.
    pub(super) fn ask_again<W: World>(&mut self, world: &W, w: Words, line: usize) -> Step {
        let mut save = match mem::replace(&mut self.below, Below::Waiting) {
            Below::Same {
                save: Some(save), ..
            }
            | Below::List(save) => save,
            other => {
                self.below = other;
                return Step::Show(vec![]);
            }
        };
        self.list = InTheList::default();
        let place = save.ask_again(line);
        if let Ok(Some(_)) = place {
            let _ = self.folder.keep_answers(world, &save.memory());
            self.folder.note_written(world, false);
        }
        self.below = Below::List(save);
        match place {
            Ok(place) => {
                self.above = place.map(Above::Ask);
                self.show_when_nothing_is_new(world);
                Step::Show(vec![])
            }
            Err(why) => {
                self.show_when_nothing_is_new(world);
                self.stay(vec![reasons::refused(w, &why)])
            }
        }
    }

    /// The rows as they stand in Excel, or as they stand in the file.
    pub(super) fn turn_order<W: World>(&mut self, world: &W, w: Words) -> Step {
        let mut save = match mem::replace(&mut self.below, Below::Waiting) {
            Below::Same {
                save: Some(save), ..
            }
            | Below::List(save) => save,
            other => {
                self.below = other;
                return Step::Show(vec![]);
            }
        };
        self.list = InTheList::default();
        let turned = save.turn_order();
        self.below = Below::List(save);
        self.show_when_nothing_is_new(world);
        match turned {
            Ok(()) => Step::Show(vec![]),
            Err(why) => self.stay(vec![reasons::refused(w, &why)]),
        }
    }

    /// Her answers can bring everything back to what the file has. Then there is no list any more.
    fn show_when_nothing_is_new<W: World>(&mut self, world: &W) {
        match mem::replace(&mut self.below, Below::Waiting) {
            Below::List(save) if save.is_all_written() => {
                self.folder.note_written(world, true);
                self.below = same(save);
            }
            other => self.below = other,
        }
    }
}

/// Nothing is new. The big rest of the save goes, unless the person can still ask for the new order of the rows, or change an answer.
fn same(save: Box<Save>) -> Below {
    let said = Same {
        order: save.order_line().cloned(),
        is_new: !save.is_as_opened(),
        held: save.held(),
    };
    let order = said.order.as_ref();
    let has_a_link = said.held > 0 || order.is_some_and(|order| order.link.is_some());
    Below::Same {
        said,
        save: has_a_link.then_some(save),
    }
}
