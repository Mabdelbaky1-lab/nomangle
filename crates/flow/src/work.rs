//! The window while the workbook is open: what a save brings, what a press does, and when the window may go. Chapters 3 to 7 of the plan.
//!
//! `below` is how far the work is, and `above` is a question that lies over it: when that goes, the window is where it was. Every event changes these two, and
//! the page is made from them anew, so nothing on it can be older than what is so.
//!
//! What would hurt most is a CSV that somebody has not agreed to. So there are three places that write into one, and each begins with a click on a button that
//! says what it does: [`Work::write`], [`Work::write_second`] and "Bring back". The only other way is the box "Always write", and it is only for a save with
//! nothing in it that needs a person.

use std::mem;
use std::path::PathBuf;

use nomangle_core::{Damage, FileHarm, Layout, Limits, Refused, Stop, Table, damage, layout_key};

use crate::copies::{self, NotBack, Why};
use crate::folder::{Finished, Folder, Old, Stopped};
use crate::harm;
use crate::home::Home;
use crate::names::{name_of, sha256};
use crate::numbers::Did;
use crate::own::NotKept;
use crate::page::{List, Page, Text, id};
use crate::pages::{self, Rescue, Second, Version, Waiting};
use crate::reasons;
use crate::save::{Files, Place, Save};
use crate::session::{Act, Event};
use crate::shared::Logged;
use crate::texts::Words;
use crate::world::{Held, Moment, Stamp, Trouble, World};

/// What the session does after an event.
pub enum Step {
    /// Everything is as before, so no page has to be made: a list can have 300,000 lines.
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
    /// Saved, and nothing is new. The save is kept as long as the sentence about the order has a link.
    Same {
        order: Option<Text>,
        save: Option<Box<Save>>,
    },
    Written {
        did: Did,
        /// So many questions have no answer yet.
        open: usize,
        by_itself: bool,
        in_excel: bool,
    },
    /// The version from this time is back.
    Undone { at: Moment, in_excel: bool },
    /// Nothing was written.
    Stuck(Stuck),
    /// Somebody else has written the CSV.
    Conflict {
        save: Box<Save>,
        at: Moment,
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

struct SecondFile {
    name: String,
    /// It goes into our folder.
    ours: bool,
}

enum Above {
    /// Excel does not answer.
    Silent,
    /// Windows could not open the workbook, for this reason.
    NotStarted(i32),
    Damage,
    Ask(Place),
    Undo {
        versions: Vec<(usize, Version)>,
        chosen: usize,
    },
    CloseEarly,
    CloseUnwritten,
}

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
struct NotCompared {
    why: Why,
    again: bool,
    /// For the log.
    code: &'static str,
}

impl NotCompared {
    /// Our own folder cannot be read or written.
    fn own(w: Words, why: &NotKept) -> NotCompared {
        NotCompared {
            why: reasons::own_folder(w, why),
            again: true,
            code: "own-folder",
        }
    }
}

impl SecondFile {
    fn of<W: World>(world: &W, w: Words, folder: &Folder) -> SecondFile {
        let (path, ours) = Home(world).second_name(&folder.card.csv, w);
        SecondFile {
            name: name_of(&path),
            ours,
        }
    }

    fn said(&self) -> Second<'_> {
        Second {
            name: &self.name,
            ours: self.ours,
        }
    }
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
            // for a workbook that we have just made this is done already, and doing it twice changes nothing
            marked: world.pass_mark(&folder.card.csv, &workbook),
            read_only: csv.is_some_and(|stamp| stamp.read_only),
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
        if let Below::Same { order: None, .. } = self.below {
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

    // ---- the page

    pub fn page<W: World>(&self, world: &W, w: Words) -> Page {
        let page = match &self.above {
            Some(above) => self.page_above(world, w, above),
            None => self.page_below(world, w),
        };
        pages::with_reason(page, &self.why)
    }

    fn page_above<W: World>(&self, world: &W, w: Words, above: &Above) -> Page {
        let file = self.file();
        match above {
            Above::Silent => pages::opening(w, &file, true),
            Above::NotStarted(number) => {
                pages::cannot_open(w, &file, reasons::not_started(w, *number), vec![], true)
            }
            Above::Damage => self.damage(w),
            Above::Ask(place) => {
                let page = self.save().and_then(|save| save.question(*place));
                page.unwrap_or_else(|| self.page_below(world, w))
            }
            Above::Undo { versions, chosen } => {
                let versions: Vec<Version> = versions.iter().map(|(_, it)| it.clone()).collect();
                pages::undo(w, &file, &versions, *chosen, world.now())
            }
            Above::CloseEarly => pages::close_early(w, &file),
            Above::CloseUnwritten => match self.save().map(|save| save.listing().news) {
                Some(news) => pages::close_unwritten(w, &file, &news.parts(w), news.button(w)),
                None => self.page_below(world, w),
            },
        }
    }

    fn page_below<W: World>(&self, world: &W, w: Words) -> Page {
        let (file, now) = (self.file(), world.now());
        match &self.below {
            Below::Waiting => pages::waiting(w, &file, &self.facts),
            Below::List(save) => {
                let always = self.folder.card.always;
                let mut page = save.listing().page(always, &self.list.search);
                if let (Some(list), Some(line)) = (&mut page.list, self.list.selected) {
                    list.selected = Some(line);
                }
                page
            }
            Below::Same { order, .. } => pages::same(w, &file, order.clone()),
            Below::Written {
                did,
                open,
                by_itself,
                in_excel,
            } => {
                let always = by_itself.then_some(self.folder.card.always);
                pages::written(w, &file, did, *open, always, *in_excel)
            }
            Below::Undone { at, in_excel } => pages::undone(w, &file, *at, now, *in_excel),
            Below::Stuck(stuck) => {
                let second = stuck.second.as_ref().map(SecondFile::said);
                let again = stuck.again != Again::No;
                pages::cannot_write(w, &file, stuck.why.clone(), again, second)
            }
            Below::Conflict { at, second, .. } => {
                pages::conflict(w, &file, *at, now, second.said())
            }
            Below::Rescue(what) => pages::rescue(w, &file, *what),
        }
    }

    fn damage(&self, w: Words) -> Page {
        pages::damage(w, &self.file(), &self.harm.found, &self.harm.examples)
    }

    /// The save that stands in the list.
    fn save(&self) -> Option<&Save> {
        match &self.below {
            Below::List(save) => Some(save),
            _ => None,
        }
    }

    /// What the window shows when this event takes long.
    pub fn busy(&self, w: Words, now: &Page, event: &Event) -> Option<Page> {
        let compares = || Some(pages::comparing(w, &self.file()));
        let writes = || Some(pages::writing(w, &self.file(), now));
        let Event::Press(_, id) = event else {
            let is_compared = match event {
                Event::Saved(_) => !matches!(self.below, Below::Rescue(_)),
                Event::Closed => self.is_free_to_leave(),
                _ => false,
            };
            return is_compared.then(compares).flatten();
        };
        match (&self.above, &self.below, *id) {
            (Some(Above::CloseUnwritten | Above::Undo { .. }), _, id::MAIN) => writes(),
            (Some(Above::Ask(_)), _, id::ANSWER..=id::LAST_ANSWER) => compares(),
            (_, _, id::HARMLESS) if self.is_free_to_leave() => compares(),
            (Some(_), ..) => None,
            (_, Below::Stuck(stuck), id::MAIN) if stuck.again == Again::Compare => compares(),
            (_, Below::List(_) | Below::Stuck(_) | Below::Rescue(_), id::MAIN) => writes(),
            (_, Below::Stuck(_) | Below::Conflict { .. }, id::ANSWER) => writes(),
            (_, _, id::ORDER) => compares(),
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
                self.ask(Above::NotStarted(*number))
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
            _ => Step::Quiet,
        }
    }

    fn is_starting(&self) -> bool {
        let is_waiting = matches!(self.below, Below::Waiting) && self.above.is_none();
        is_waiting && self.excel == Excel::Starting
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
            (Above::CloseUnwritten, id::HARMLESS) => self.end(world, 4),
            // Excel can have closed the workbook while the question stood there
            _ if self.is_free_to_leave() => self.leave(world, w),
            _ => Step::Show(vec![]),
        }
    }

    fn press_below<W: World>(&mut self, world: &W, w: Words, id: u16) -> Step {
        match id {
            id::MAIN => self.main(world, w),
            id::HARMLESS => self.close(world, w),
            id::ANSWER => self.write_second(world, w),
            id::ORDER => self.turn_order(world, w),
            id::DECIDE => self.ask(Above::Ask(Place::default())),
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
                    Below::Rescue(_) => self.folder.newest(world).map(|(_, path)| path),
                    _ => Some(self.folder.card.csv.clone()),
                };
                Step::Show(path.map(Act::ShowInFolder).into_iter().collect())
            }
            id::MINIMISE => Step::Show(vec![Act::Minimise]),
            _ => Step::Quiet,
        }
    }

    /// The big blue button.
    fn main<W: World>(&mut self, world: &W, w: Words) -> Step {
        match &self.below {
            Below::List(_) => self.write(world, w),
            Below::Stuck(stuck) => match stuck.again {
                Again::Write => self.write(world, w),
                Again::Compare => self.compare_again(world, w),
                Again::No => Step::Quiet,
            },
            Below::Rescue(what) => self.put_back(world, w, *what),
            _ => Step::Quiet,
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
        let was_silent = is_open && matches!(self.above, Some(Above::Silent));
        if was_silent {
            self.above = None;
        }
        self.look_at_the_csv(world);
        match was_silent || before != self.facts {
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
            Some(Ok(data)) => self.folder.state.last == Some(sha256(&data)),
            Some(Err(_)) => return, // somebody is writing it, so it is looked at again
            None => false,
        };
        self.csv = Some(stamp);
        self.facts.read_only = stamp.read_only;
        self.facts.changed = !is_ours;
    }

    // ---- a save

    fn saved<W: World>(&mut self, world: &W, w: Words, workbook: &[u8]) -> Step {
        self.excel = Excel::Open;
        if let Below::Rescue(_) = self.below {
            self.is_behind = true;
            return Step::Quiet;
        }
        self.compare(world, w, workbook);
        self.appear()
    }

    /// Our window comes above Excel, without taking the keyboard. For "nothing changed" it does not.
    fn appear(&self) -> Step {
        let is_quiet = matches!(self.below, Below::Waiting | Below::Same { .. });
        Step::Show(if is_quiet { vec![] } else { vec![Act::Appear] })
    }

    /// The workbook as it is on the disk now.
    fn compare_again<W: World>(&mut self, world: &W, w: Words) -> Step {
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
    fn compare<W: World>(&mut self, world: &W, w: Words, workbook: &[u8]) {
        // The old save goes before there is a new one: with a million rows each of them is more than a gigabyte
        self.below = Below::Waiting;
        self.above = None;
        self.why.clear();
        self.list = InTheList::default();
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
                self.facts.changed = true;
                Home(world).log(Logged::Nothing);
            }
            Compared::Foreign(save) => {
                let why = Stop::CsvChanged;
                self.not_written(
                    world,
                    w,
                    save,
                    Stopped {
                        stop: why,
                        why: None,
                    },
                );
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

    fn not_compared<W: World>(&mut self, world: &W, w: Words, not: NotCompared) {
        Home(world).log(Logged::Stopped(not.code));
        let safe = w.t("no.write.safe", &[]);
        self.below = Below::Stuck(Stuck {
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
            if let Below::Written { by_itself, .. } = &mut self.below {
                *by_itself = true;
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

    fn find<W: World>(
        &self,
        world: &W,
        w: Words,
        workbook: &[u8],
    ) -> Result<Compared, NotCompared> {
        let own = |why: NotKept| NotCompared::own(w, &why);
        let csv = &self.folder.card.csv;
        let disk = match world.read(csv) {
            Ok(disk) => Some(disk),
            Err(error) => match world.trouble(&error, csv) {
                Trouble::Gone => None,
                trouble => {
                    let holder = world.holder(csv);
                    return Err(NotCompared {
                        why: vec![reasons::not_read(w, trouble, holder.as_deref())],
                        again: true,
                        code: Stop::CsvInUse.code(),
                    });
                }
            },
        };
        let is_gone = disk.is_none();
        let opened = || {
            let opened = self.folder.opened(world).map_err(own)?;
            opened.ok_or_else(|| {
                own(NotKept {
                    trouble: Trouble::Gone,
                    path: self.folder.path.clone(),
                })
            })
        };
        let memory = self.folder.answers(world);
        let is_first = !Home(world).settings().knows_the_list;
        let file = self.file();
        let compare = |files| {
            let save = Save::new(w, &file, workbook, files, &memory, is_first);
            save.map(Box::new)
        };
        let refused = |why: Refused| NotCompared {
            why: vec![reasons::refused(w, &why)],
            again: why.try_again(),
            code: why.code(),
        };
        if let Some(disk) = disk {
            let (opened, note) = opened()?;
            let rows = self.folder.rows_of(world, &note, &disk).map_err(own)?;
            if let Some(rows) = rows {
                let files = Files {
                    opened,
                    note,
                    disk,
                    rows,
                };
                match compare(files) {
                    Err(Refused::CsvChanged) => {} // our own note about its rows does not fit it
                    found => return found.map(Compared::Ours).map_err(refused),
                }
            }
        }
        let (opened, note) = opened()?;
        let save = compare(Files::from_the_start(opened, note)).map_err(refused)?;
        Ok(match is_gone {
            true => Compared::Gone(save),
            false => Compared::Foreign(save),
        })
    }

    // ---- in the list

    fn open_line(&mut self) -> Step {
        let Below::List(save) = &self.below else {
            return Step::Quiet;
        };
        let InTheList { search, selected } = &self.list;
        match save.listing().question(search, *selected) {
            Some(at) => self.ask(Above::Ask(Place {
                at,
                ..Place::default()
            })),
            None => Step::Quiet,
        }
    }

    fn answer<W: World>(&mut self, world: &W, w: Words, place: Place, pressed: u16) -> Step {
        let Below::List(save) = &mut self.below else {
            return Step::Show(vec![]);
        };
        match save.answer(place, pressed) {
            Ok(next) => {
                // the CSV does not depend on it: without this note she is asked again after the next save
                let _ = self.folder.keep_answers(world, &save.memory());
                self.above = (next.at < save.open()).then_some(Above::Ask(next));
                self.list = InTheList::default();
                self.show_when_nothing_is_new(world);
                Step::Show(vec![])
            }
            Err(why) => {
                self.above = Some(Above::Ask(place));
                self.stay(vec![reasons::refused(w, &why)])
            }
        }
    }

    /// The rows as they stand in Excel, or as they stand in the file.
    fn turn_order<W: World>(&mut self, world: &W, w: Words) -> Step {
        let save = match mem::replace(&mut self.below, Below::Waiting) {
            Below::Same {
                save: Some(save), ..
            }
            | Below::List(save) => save,
            other => {
                self.below = other;
                return Step::Quiet;
            }
        };
        self.list = InTheList::default();
        let mut save = save;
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

    // ---- writing

    /// The person has pressed "Write", or has agreed to it before for everything that is plain.
    fn write<W: World>(&mut self, world: &W, w: Words) -> Step {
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
            return self.has_written(world, did, open);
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

    /// The CSV on the disk is ours now, with these bytes.
    fn has_written<W: World>(&mut self, world: &W, did: Did, open: usize) -> Step {
        Home(world).log(Logged::Written);
        self.folder.note_written(world, open == 0);
        self.csv = world.stamp(&self.folder.card.csv).ok();
        self.facts.changed = false;
        self.facts.read_only = self.csv.is_some_and(|stamp| stamp.read_only);
        let in_excel = self.is_in_excel(world);
        self.below = Below::Written {
            did,
            open,
            by_itself: false,
            in_excel,
        };
        Step::Show(if in_excel {
            vec![Act::BackToExcel]
        } else {
            vec![]
        })
    }

    /// The CSV is as it was. Now the window says why, and what can be done.
    fn not_written<W: World>(&mut self, world: &W, w: Words, save: Box<Save>, why: Stopped) {
        Home(world).log(Logged::Stopped(why.stop.code()));
        if let Some(what) = Rescue::after(why) {
            self.below = Below::Rescue(what);
            return;
        }
        let csv = &self.folder.card.csv;
        let second = || SecondFile::of(world, w, &self.folder);
        if why.stop == Stop::CsvChanged {
            self.facts.changed = true;
            let at = world.stamp(csv).map(|stamp| stamp.changed);
            self.below = Below::Conflict {
                save,
                at: at.unwrap_or_else(|_| world.now()),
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
    fn write_second<W: World>(&mut self, world: &W, w: Words) -> Step {
        let (Below::Conflict { save, .. }
        | Below::Stuck(Stuck {
            save: Some(save), ..
        })) = &self.below
        else {
            return Step::Quiet;
        };
        let Some(new) = save.second_csv() else {
            return self.stay(vec![w.without_link("changed.back", &[]).text]);
        };
        let (did, open) = (new.did, save.open());
        let finished = Finished {
            data: new.data,
            rows: &new.rows,
            did,
        };
        match Home(world).second(&mut self.folder, w, &finished) {
            Ok(second) => {
                self.folder = second;
                self.has_written(world, did, open)
            }
            Err(why) => self.stay(reasons::own_folder(w, &why)),
        }
    }

    // ---- back

    fn bring_back<W: World>(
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

    fn put_back<W: World>(&mut self, world: &W, w: Words, what: Rescue) -> Step {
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
        self.shows_next = true;
        self.below = Below::Undone {
            at,
            in_excel: self.is_in_excel(world),
        };
        Step::Show(vec![])
    }

    // ---- the end

    /// "Not now", "Close", "Decide later", Esc and the X.
    fn close<W: World>(&mut self, world: &W, w: Words) -> Step {
        let in_excel = self.is_in_excel(world);
        match &self.below {
            Below::List(_) if !in_excel => self.ask(Above::CloseUnwritten),
            Below::List(_) | Below::Stuck(_) | Below::Conflict { .. } if in_excel => {
                self.below = Below::Waiting;
                self.look_at_the_csv(world); // what was in the way stands in this window too
                Step::Show(vec![Act::BackToExcel])
            }
            Below::Stuck(_) | Below::Conflict { .. } | Below::Undone { .. } if !in_excel => {
                self.end(world, 4)
            }
            Below::Rescue(_) => self.end(world, 3),
            _ if in_excel => self.ask(Above::CloseEarly),
            _ => self.leave(world, w),
        }
    }

    /// Nobody holds the workbook for three seconds.
    fn closed<W: World>(&mut self, world: &W, w: Words) -> Step {
        self.excel = Excel::Closed;
        if let Some(Above::CloseEarly | Above::Silent | Above::NotStarted(_)) = self.above {
            self.above = None; // that is settled
        }
        if self.above.is_some() || !self.is_free_to_leave() {
            return Step::Quiet; // the person has something before her, and when she is done with it, this is asked again
        }
        match self.leave(world, w) {
            Step::Show(mut acts) => {
                acts.push(Act::Appear);
                Step::Show(acts)
            }
            step => step,
        }
    }

    /// Excel is closed, and nothing stands in the window that waits for the person.
    fn is_free_to_leave(&self) -> bool {
        let waits = matches!(
            self.below,
            Below::List(_) | Below::Stuck(_) | Below::Conflict { .. } | Below::Rescue(_)
        );
        self.excel == Excel::Closed && !waits
    }

    /// People save and close in one go. So the workbook is looked at once more, and only when everything in it stands in the CSV, the window goes.
    fn leave<W: World>(&mut self, world: &W, w: Words) -> Step {
        let workbook = match self.folder.old_workbook(world) {
            Ok(Old::NothingNew) => return self.end(world, 0),
            Ok(Old::Perhaps(workbook)) => workbook,
            Ok(Old::InExcel) => {
                self.excel = Excel::Open;
                return Step::Show(vec![]);
            }
            Err(why) => {
                self.not_compared(world, w, NotCompared::own(w, &why));
                return Step::Show(vec![]);
            }
        };
        self.compare(world, w, &workbook);
        match &self.below {
            Below::Waiting | Below::Same { .. } => self.end(world, 0),
            Below::List(save) if save.new_csv().is_some() => self.ask(Above::CloseUnwritten),
            _ => Step::Show(vec![]),
        }
    }

    fn is_all_written<W: World>(&self, world: &W) -> bool {
        if !world.there(&self.workbook) {
            return true;
        }
        let workbook = world.read(&self.workbook);
        workbook.is_ok_and(|workbook| self.folder.has_nothing_new(&workbook))
    }

    fn end<W: World>(&mut self, world: &W, code: i32) -> Step {
        self.folder.close(world);
        world.release(&self.folder.card.csv);
        Step::End(code)
    }
}

/// Nothing is new. The big rest of the save goes, unless the person can still ask for the new order of the rows.
fn same(save: Box<Save>) -> Below {
    let order = save.order_line().cloned();
    let has_a_link = order.as_ref().is_some_and(|order| order.link.is_some());
    Below::Same {
        order,
        save: has_a_link.then_some(save),
    }
}

/// The new CSV cannot take the place of the old one, and that does not pass by itself. Beside it or in our folder there is a place for it.
fn can_be_a_second(why: Stopped) -> bool {
    matches!(
        why.why,
        Some(
            Trouble::Gone
                | Trouble::ReadOnly
                | Trouble::NoRight
                | Trouble::OwnRights
                | Trouble::SecondName
        )
    )
}

/// Somebody can put the file back or take the protection away. Rights of its own and a second name stay.
fn helps_again(why: Stopped) -> bool {
    !matches!(why.why, Some(Trouble::OwnRights | Trouble::SecondName))
}
