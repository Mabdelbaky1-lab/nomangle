//! The window while the workbook is open: what a save brings, what a press does, and when the window may go.
//!
//! `below` is how far the work is, and `above` is a question that lies over it: when that goes, the window is where it was. Every event changes these two, and
//! the page is made from them anew, so nothing on it can be older than what is so.
//!
//! What would hurt most is a CSV that somebody has not agreed to. So everything that writes into one stands in `write.rs`: three functions, and each begins
//! with a click on a button that says what it does. The only other way is the box "Always write", and it is only for a save with nothing in it that needs a
//! person.

mod compare;
mod leave;
mod shown;
mod write;

use std::mem;
use std::path::PathBuf;

use nomangle_core::{Damage, FileHarm, Layout, Limits, Table, damage, layout_key};

use crate::copies::{self, Why};
use crate::folder::Folder;
use crate::harm;
use crate::home::Home;
use crate::names::{name_of, sha256};
use crate::page::{List, id};
use crate::pages::{AfterWriting, Rescue, Same, Version, Waiting};
use crate::reasons;
use crate::save::{Place, Save};
use crate::session::{Act, Event};
use crate::texts::Words;
use crate::world::{Held, Moment, Stamp, World};
use write::SecondFile;

/// What the session does after an event.
pub enum Step {
    /// Everything is as before, so no page is made: a list can have 300,000 lines. Only for the two events that come all the time. Behind every other one the page
    /// is made anew, so an old one never stays with buttons that mean something else by now.
    Quiet,
    /// The page as it is now, and then these.
    Show(Vec<Act>),
    /// Excel could not open the workbook, and the person gives up. Nothing was touched.
    Left,
    End(i32),
}

pub struct Work {
    folder: Folder,
    /// Of our file in Excel.
    workbook: PathBuf,
    facts: Waiting,
    harm: Harm,
    /// Under this key the look of the columns is kept for the next export. `None`: it is not kept.
    key: Option<String>,
    excel: Excel,
    /// What Windows said about the CSV when it was looked at the last time.
    csv: Option<Stamp>,
    below: Below,
    above: Option<Above>,
    /// Why the last press did not work.
    why: Why,
    list: InTheList,
    /// The window has come up once to say that the file keeps its order.
    knows_the_order: bool,
    /// The same for the answers that keep something out of the CSV.
    knows_the_answers: bool,
    /// The next save is shown, also with "Always write": the person has just taken something back, or comes back to old work.
    shows_next: bool,
    /// A save came while the window spoke of the CSV itself. It is compared behind that.
    is_behind: bool,
}

/// What Excel alone would have done.
struct Harm {
    found: Damage,
    examples: Vec<(FileHarm, [String; 2])>,
}

/// What the person does in the list without changing anything.
#[derive(Default)]
struct InTheList {
    search: String,
    selected: Option<usize>,
}

/// What we have seen of Excel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Excel {
    /// It was asked for the workbook, and nobody has seen it open yet.
    Starting,
    Open,
    Closed,
}

enum Below {
    /// Nothing was saved yet, or the person does not want to decide now.
    Waiting,
    /// This is new, and nothing of it is written.
    List(Box<Save>),
    /// Saved, and nothing is new. The save is kept as long as a sentence has a link that needs it.
    Same {
        said: Same,
        save: Option<Box<Save>>,
    },
    Written(AfterWriting),
    /// The version from this time is back.
    Undone {
        at: Moment,
        in_excel: bool,
    },
    /// Nothing was written.
    Stuck(Stuck),
    /// Somebody else has written the CSV.
    Conflict {
        save: Box<Save>,
        at: Moment,
        /// She has brought back a version herself that is older than the workbook.
        is_own: bool,
        second: SecondFile,
    },
    /// The CSV itself is in danger.
    Rescue(Rescue),
}

impl Below {
    /// What the blue button would write.
    fn to_write(&self) -> Option<&Save> {
        match self {
            Below::List(save) => Some(save),
            Below::Stuck(stuck) if stuck.again == Again::Write => stuck.save.as_deref(),
            _ => None,
        }
    }
}

struct Stuck {
    /// The new file has its place, and nobody could read it again.
    is_there: bool,
    why: Why,
    again: Again,
    /// What was to be written.
    save: Option<Box<Save>>,
    /// It can still be written into this one.
    second: Option<SecondFile>,
}

/// What "Try again" does.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Again {
    No,
    /// The workbook was not compared with what stands on the disk, so that is done once more.
    Compare,
    /// Exactly what the person has agreed to is written once more.
    Write,
}

enum Above {
    /// Excel does not answer.
    Silent,
    /// Windows could not open the workbook, for this reason.
    NotStarted(i32),
    Damage,
    /// The questions that she has answered.
    Decided,
    Ask(Place),
    Undo {
        versions: Vec<(usize, Version)>,
        chosen: usize,
    },
    CloseEarly,
    CloseUnwritten,
}

impl Work {
    /// `table`: the CSV as it was opened for the workbook.
    pub(crate) fn new<W: World>(world: &W, w: Words, folder: Folder, table: &Table) -> Work {
        let region = world.region();
        let found = damage(table, &region);
        let examples = harm::examples(w, table, &region, &found.file);
        let name = folder.card.workbook.as_ref().map(|book| &*book.name);
        let workbook = world.home().join(name.unwrap_or_default());
        let csv = world.stamp(&folder.card.csv).ok();
        let facts = Waiting {
            damage: found.cells.values().map(|(count, _)| count).sum(),
            falls_together: found.file.contains(&FileHarm::Separator),
            // for a workbook that we have just made this is done already, and doing it twice changes nothing
            marked: world.pass_mark(&folder.card.csv, &workbook),
            read_only: csv.is_some_and(|stamp| stamp.read_only),
            always: folder.card.always.then_some(true),
            ..Waiting::default()
        };
        Work {
            folder,
            workbook,
            facts,
            harm: Harm { found, examples },
            key: layout_key(table),
            excel: Excel::Starting,
            csv,
            below: Below::Waiting,
            above: None,
            why: vec![],
            list: InTheList::default(),
            knows_the_order: false,
            knows_the_answers: false,
            shows_next: false,
            is_behind: false,
        }
    }

    /// `hidden`: the columns look as last time, and so many are hidden. `is_kept`: an old workbook was put away that nobody knows any more.
    pub(crate) fn is_new(&mut self, hidden: Option<usize>, is_kept: bool) {
        self.facts.look = hidden;
        self.facts.kept = is_kept;
    }

    /// Excel opens the workbook, or it has it open already. From now on we hear when it is saved.
    pub(crate) fn ask_excel<W: World>(&mut self, world: &W) -> Vec<Act> {
        let watch = Act::Watch(self.workbook.clone());
        if world.held(&self.workbook) == Held::Yes {
            self.excel = Excel::Open;
            return vec![watch];
        }
        vec![Act::OpenInExcel(self.workbook.clone()), watch]
    }

    /// A workbook from before. What is saved in it already is shown at once.
    pub(crate) fn go_on<W: World>(&mut self, world: &W, w: Words) {
        self.begin_anew(world);
        self.csv = None;
        self.look_at_the_csv(world);
        if self.facts.changed {
            return; // the window says so, and nobody wants to write yet
        }
        let Ok(workbook) = world.read(&self.workbook) else {
            return; // Excel is just writing it, and then we hear of it
        };
        if self.folder.has_nothing_new(&workbook) {
            return;
        }
        self.shows_next = true;
        self.compare(world, w, &workbook);
        if let Below::Same { said, .. } = &self.below
            && said.order.is_none()
            && said.held == 0
        {
            self.below = Below::Waiting; // nobody has saved a moment ago
        }
    }

    /// `state.json` is damaged, so nothing says what the CSV must hold. When the one on the disk was opened or written by us, that is the one.
    fn begin_anew<W: World>(&mut self, world: &W) {
        if self.folder.state.last.is_some() {
            return;
        }
        let Ok(csv) = world.read(&self.folder.card.csv) else {
            return;
        };
        let Ok(Some((_, note))) = self.folder.opened(world) else {
            return;
        };
        if let Ok(Some(_)) = self.folder.rows_of(world, &note, &csv) {
            // without it the next writing stops: somebody else seems to have written the CSV
            let _ = self.folder.begin(world, &csv);
        }
    }

    fn file(&self) -> String {
        name_of(&self.folder.card.csv)
    }

    /// The save that stands in the list.
    fn save(&self) -> Option<&Save> {
        match &self.below {
            Below::List(save) => Some(save),
            _ => None,
        }
    }

    // ---- what happens

    pub fn on<W: World>(&mut self, world: &W, w: Words, event: &Event) -> Step {
        match event {
            Event::Saved(workbook) => self.saved(world, w, workbook),
            Event::Closed => self.closed(world, w),
            Event::Look => self.look(world),
            Event::NoAnswer if self.is_starting() => self.ask(Above::Silent),
            Event::NotOpened(number) if self.excel == Excel::Starting => {
                self.not_started(w, *number)
            }
            Event::Press(_, id) => {
                self.why.clear();
                self.press(world, w, *id)
            }
            Event::Tick(_, on) => self.tick(world, w, *on),
            Event::Search(_, text) => {
                self.list = InTheList {
                    search: text.clone(),
                    selected: None,
                };
                Step::Show(vec![])
            }
            Event::Select(_, line) => {
                self.list.selected = Some(*line);
                Step::Quiet // the window has marked the line already
            }
            Event::Choose(_, line) => {
                if let Some(Above::Undo { chosen, .. }) = &mut self.above {
                    *chosen = *line;
                }
                Step::Show(vec![])
            }
            _ => Step::Show(vec![]),
        }
    }

    fn is_starting(&self) -> bool {
        self.is_waiting() && self.excel == Excel::Starting
    }

    fn is_waiting(&self) -> bool {
        matches!(self.below, Below::Waiting) && self.above.is_none()
    }

    /// Windows has not started Excel. The window for that says that the CSV was not touched, so it never lies over one that speaks of a writing.
    fn not_started(&mut self, w: Words, number: i32) -> Step {
        let why = match &mut self.below {
            Below::Written(AfterWriting { in_excel, .. }) | Below::Undone { in_excel, .. } => {
                *in_excel = false;
                reasons::not_started(w, number)
            }
            Below::Rescue(_) => vec![], // the CSV itself is in danger, and that comes first
            _ => return self.ask(Above::NotStarted(number)),
        };
        self.excel = Excel::Closed;
        self.stay(why)
    }

    /// A question lies over what the window has shown. The text in the search box is gone with its window.
    fn ask(&mut self, above: Above) -> Step {
        self.above = Some(above);
        self.list = InTheList::default();
        Step::Show(vec![])
    }

    fn press<W: World>(&mut self, world: &W, w: Words, id: u16) -> Step {
        match self.above.take() {
            Some(above) => self.press_above(world, w, above, id),
            None => self.press_below(world, w, id),
        }
    }

    /// `above` is taken away already. Whoever wants it to stay puts it back.
    fn press_above<W: World>(&mut self, world: &W, w: Words, above: Above, id: u16) -> Step {
        match (above, id) {
            (Above::NotStarted(_), id::MAIN) => {
                Step::Show(vec![Act::OpenInExcel(self.workbook.clone())])
            }
            (Above::NotStarted(_), id::HARMLESS) => {
                self.excel = Excel::Closed;
                if self.waits_for_her() {
                    return Step::Show(vec![]); // it is not written yet, and nobody needs Excel for that
                }
                self.folder.close(world);
                world.release(&self.folder.card.csv);
                Step::Left
            }
            (Above::Damage, id::COPY) => {
                let list = self.damage(w).list;
                self.above = Some(Above::Damage);
                Step::Show(
                    list.as_ref()
                        .map(List::copied)
                        .map(Act::Copy)
                        .into_iter()
                        .collect(),
                )
            }
            (Above::Decided, id::MAIN | id::LIST) => {
                let line = self.list.selected.unwrap_or(0);
                self.ask_again(world, w, line)
            }
            (Above::Ask(place), id::ANSWER..=id::LAST_ANSWER) => self.answer(world, w, place, id),
            (Above::Undo { versions, chosen }, id::MAIN) => {
                self.bring_back(world, w, versions, chosen)
            }
            (Above::Silent, id::HARMLESS) => self.ask(Above::CloseEarly),
            (Above::CloseEarly, id::ANSWER) => {
                let code = if self.is_all_written(world) { 0 } else { 4 };
                self.end(world, code)
            }
            (Above::CloseUnwritten, id::MAIN) => self.write(world, w),
            (Above::CloseUnwritten, id::DECIDE) => self.ask(Above::Ask(Place::default())),
            (Above::CloseUnwritten, id::HARMLESS) => self.end(world, 4),
            // Excel can have closed the workbook while the question stood there
            _ if self.is_free_to_leave(world) => self.leave(world, w),
            _ => Step::Show(vec![]),
        }
    }

    fn press_below<W: World>(&mut self, world: &W, w: Words, id: u16) -> Step {
        match id {
            id::MAIN => self.main(world, w),
            id::HARMLESS => self.close(world, w),
            id::ANSWER => self.write_second(world, w),
            id::ORDER => self.turn_order(world, w),
            // after a writing the list is gone, and the questions with it
            id::DECIDE if matches!(self.below, Below::Written(_)) => {
                let step = self.compare_again(world, w);
                match self.save().is_some_and(|save| save.open() > 0) {
                    true => self.ask(Above::Ask(Place::default())),
                    false => step,
                }
            }
            id::DECIDE => self.ask(Above::Ask(Place::default())),
            id::ANSWERS => self.ask(Above::Decided),
            id::UNWRITTEN => self.compare_again(world, w),
            id::DAMAGE => self.ask(Above::Damage),
            id::PLAIN_LOOK => self.forget_look(world),
            id::LIST => self.open_line(),
            id::COPY => {
                let list = self.save().map(|save| save.listing().copied());
                Step::Show(list.map(Act::Copy).into_iter().collect())
            }
            id::UNDO => match copies::versions(world, w, &self.folder) {
                Ok(versions) => self.ask(Above::Undo {
                    versions,
                    chosen: 0,
                }),
                Err(why) => self.stay(why),
            },
            id::SHOW_IN_FOLDER => {
                let path = match self.below {
                    Below::Rescue(_) => self.folder.from_before(world).map(|(_, path)| path),
                    _ => Some(self.folder.card.csv.clone()),
                };
                Step::Show(path.map(Act::ShowInFolder).into_iter().collect())
            }
            id::MINIMISE => Step::Show(vec![Act::Minimise]),
            _ => Step::Show(vec![]),
        }
    }

    /// The big blue button.
    fn main<W: World>(&mut self, world: &W, w: Words) -> Step {
        match &self.below {
            Below::List(_) => self.write(world, w),
            Below::Stuck(stuck) => match stuck.again {
                Again::Write => self.write(world, w),
                Again::Compare => self.compare_again(world, w),
                Again::No => Step::Show(vec![]),
            },
            Below::Rescue(what) => self.put_back(world, w, *what),
            _ => Step::Show(vec![]),
        }
    }

    /// The window stays, and says why it does.
    fn stay(&mut self, why: Why) -> Step {
        self.why = why;
        Step::Show(vec![])
    }

    fn tick<W: World>(&mut self, world: &W, w: Words, on: bool) -> Step {
        if let Some(Above::Ask(place)) = &mut self.above {
            place.same = on;
            return Step::Show(vec![]);
        }
        let before = mem::replace(&mut self.folder.card.always, on);
        if let Err(why) = self.folder.save(world) {
            // the next save goes by what stands there now, so the box shows that
            let kept = Folder::read(world, &self.folder.path).ok().flatten();
            self.folder.card.always = kept.map_or(before, |kept| kept.card.always);
            return self.stay(reasons::own_folder(w, &why));
        }
        self.facts.always = Some(on);
        Step::Show(vec![])
    }

    fn forget_look<W: World>(&mut self, world: &W) -> Step {
        if let Some(key) = self.key.take() {
            // when it cannot be forgotten now, the next workbook looks like this one, and says so again
            let _ = Home(world).keep_layout(&key, &Layout::default());
        }
        self.facts.look = None;
        Step::Show(vec![])
    }

    // ---- Excel and the CSV

    /// Excel has the workbook open, or it is going to: then nobody would hear a save when this window goes.
    fn is_in_excel<W: World>(&self, world: &W) -> bool {
        match (self.excel, world.held(&self.workbook)) {
            (Excel::Starting, _) | (_, Held::Yes) => true,
            // when Windows cannot say it, the window stays
            (Excel::Open, held) => held == Held::Unknown,
            (Excel::Closed, _) => false,
        }
    }

    /// Every two seconds, so it costs next to nothing when all is as before.
    fn look<W: World>(&mut self, world: &W) -> Step {
        let before = self.facts;
        let is_open = self.excel != Excel::Open && world.held(&self.workbook) == Held::Yes;
        if is_open {
            self.excel = Excel::Open;
        }
        let has_come = is_open && matches!(self.above, Some(Above::Silent | Above::NotStarted(_)));
        if has_come {
            self.above = None;
        }
        self.look_at_the_csv(world);
        if self.facts.changed && !before.changed && self.is_waiting() {
            // our window lies behind Excel now, and she would go on for an hour in a table that is old already
            return Step::Show(vec![Act::Appear]);
        }
        match has_come || before != self.facts {
            true => Step::Show(vec![]),
            false => Step::Quiet,
        }
    }

    /// Somebody else can write the CSV at any time. Only when Windows says something new about it, it is read.
    fn look_at_the_csv<W: World>(&mut self, world: &W) {
        let csv = &self.folder.card.csv;
        let Ok(stamp) = world.stamp(csv) else {
            return; // it is gone, or its drive is. Whoever writes hears of it, and it can come back before that
        };
        if self.csv == Some(stamp) {
            return;
        }
        // nobody waits for gigabytes to hear that they are not ours
        let can_be_ours = stamp.size <= Limits::default().csv_bytes;
        let is_ours = match can_be_ours.then(|| world.read(csv)) {
            Some(Ok(data)) => self.folder.is_ours(&sha256(&data)),
            Some(Err(_)) => return, // somebody is writing it, so it is looked at again
            None => false,
        };
        self.csv = Some(stamp);
        self.facts.read_only = stamp.read_only;
        self.facts.changed = !is_ours;
    }
}
