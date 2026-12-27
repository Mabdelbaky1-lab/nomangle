//! From the path of a CSV to its workbook in Excel, or to a question, or to the reason why not.
//!
//! While a question stands in the window, the CSV is ours alone already: nobody opens it a second time behind it, and nobody deletes our copies.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use nomangle_core::{Layout, Limits, Table, layout_key, open_written, sheet_name, write_workbook};

use crate::copies::{self, Why};
use crate::csv::{self, Csv, NotOpened};
use crate::excerpt::{Reading, readings};
use crate::folder::{Folder, Old, Stopped};
use crate::home::{Fresh, Home, NoWorkbook, NotRemoved};
use crate::names::name_of;
use crate::own::NotKept;
use crate::page::{Excerpt, Page, id};
use crate::pages::{self, Rescue};
use crate::reasons;
use crate::save::{Files, Save};
use crate::session::{Act, Event};
use crate::shared::Logged;
use crate::texts::Words;
use crate::work::Work;
use crate::world::{Moment, World};

/// How Windows says that no program opens files of this kind.
const NO_PROGRAM: i32 = 1155;

/// What an event has led to.
pub enum Opened {
    /// There is a workbook. The acts ask Excel for it.
    Work(Box<Work>, Vec<Act>),
    /// The window asks something, or it says why the CSV cannot be opened.
    Asks(Box<Opening>, Vec<Act>),
    /// Another window of ours has this CSV, under this path.
    Elsewhere(PathBuf),
    /// The person does not go on. Nothing is open, and nothing was touched.
    Left,
}

pub struct Opening {
    csv: PathBuf,
    asks: Asks,
    /// Why the last answer did not work.
    why: Why,
}

enum Asks {
    /// It cannot be opened, and it is free for others again.
    No {
        why: Why,
        excerpt: Vec<Excerpt>,
        /// A moment later it can be possible.
        again: bool,
    },
    /// In which alphabet was it written?
    Alphabet {
        folder: Folder,
        few: Vec<Reading>,
        all: Vec<Reading>,
        shows_all: bool,
        chosen: usize,
    },
    /// There is a workbook from before, saved at this time, with something in it that the CSV does not have.
    Again { folder: Folder, saved: Moment },
    /// The last writing has ended badly.
    Rescue { folder: Folder, what: Rescue },
}

/// The command in the right-click menu of a CSV, or a choice in our first window.
pub fn open<W: World>(world: &W, w: Words, csv: &Path) -> Opened {
    let home = Home(world);
    match home.take(csv) {
        Ok(Some(folder)) => begin(world, w, folder),
        Ok(None) => {
            let known = home.find(csv).ok().flatten();
            // before its first workbook is made, a CSV has no folder yet
            Opened::Elsewhere(known.map_or_else(|| csv.into(), |folder| folder.card.csv))
        }
        Err(why) => no(csv, reasons::own_folder(w, &why), vec![], true),
    }
}

impl Opening {
    pub fn page<W: World>(&self, world: &W, w: Words) -> Page {
        let file = name_of(&self.csv);
        let page = match &self.asks {
            Asks::No {
                why,
                excerpt,
                again,
            } => pages::cannot_open(w, &file, why.clone(), excerpt.clone(), *again),
            Asks::Alphabet {
                few,
                all,
                shows_all,
                chosen,
                ..
            } => {
                let more = !shows_all && all.len() > few.len();
                let shown = if *shows_all { all } else { few };
                pages::alphabet(w, &file, shown, *chosen, more)
            }
            Asks::Again { saved, .. } => pages::again(w, &file, *saved, world.now()),
            Asks::Rescue { what, .. } => pages::rescue(w, &file, *what),
        };
        pages::with_reason(page, &self.why)
    }

    /// What the window shows when this event takes long.
    pub fn busy(&self, w: Words, now: &Page, event: &Event) -> Option<Page> {
        let Event::Press(_, id) = event else {
            return None;
        };
        let file = name_of(&self.csv);
        match (&self.asks, *id) {
            (Asks::Rescue { .. }, id::MAIN) => Some(pages::writing(w, &file, now)),
            (Asks::Again { .. }, id::ANSWER..=id::LAST_ANSWER) | (_, id::MAIN) => {
                Some(pages::opening(w, &file, false))
            }
            _ => None,
        }
    }

    pub fn on<W: World>(mut self: Box<Self>, world: &W, w: Words, event: &Event) -> Opened {
        match (event, &mut self.asks) {
            (Event::Choose(_, line), Asks::Alphabet { chosen, .. }) => *chosen = *line,
            (Event::Press(_, id), _) => return self.press(world, w, *id),
            _ => {}
        }
        Opened::Asks(self, vec![])
    }

    fn press<W: World>(self, world: &W, w: Words, id: u16) -> Opened {
        if id == id::HARMLESS {
            // whether it was ours or not: it is free now
            world.release(&self.csv);
            return Opened::Left;
        }
        match (self.asks, id) {
            (Asks::No { .. }, id::MAIN) => open(world, w, &self.csv),
            (Asks::Again { folder, .. }, id::ANSWER) => go_on(world, w, folder),
            (Asks::Again { folder, .. }, _) => anew(world, w, folder),
            (Asks::Rescue { folder, what }, id::MAIN) => put_back(world, w, folder, what),
            (Asks::Rescue { folder, what }, _) => {
                let kept = folder.from_before(world);
                let acts = kept.map(|(_, path)| Act::ShowInFolder(path));
                ask(folder, |folder| Asks::Rescue { folder, what }, vec![], acts)
            }
            (
                Asks::Alphabet {
                    mut folder,
                    few,
                    all,
                    shows_all,
                    chosen,
                },
                id,
            ) => {
                let shown = if shows_all { &all } else { &few };
                let letters = shown.get(chosen).map(|reading| reading.letters);
                if id == id::MAIN {
                    folder.card.letters = letters;
                    return anew(world, w, folder);
                }
                let chosen = all.iter().position(|one| Some(one.letters) == letters);
                let asks = |folder| Asks::Alphabet {
                    folder,
                    few,
                    all,
                    shows_all: true,
                    chosen: chosen.unwrap_or_default(),
                };
                ask(folder, asks, vec![], None)
            }
            (asks, _) => Opened::Asks(Box::new(Opening { asks, ..self }), vec![]),
        }
    }
}

// ---- step by step

/// The folder is ours alone. First what broke off the last time, then the workbook from before.
fn begin<W: World>(world: &W, w: Words, mut folder: Folder) -> Opened {
    if world.program().is_none() {
        return refuse(world, &folder, reasons::not_started(w, NO_PROGRAM), false);
    }
    if let Err(why) = folder.load(world) {
        return broken(world, w, folder, why);
    }
    match folder.old_workbook(world) {
        Ok(Old::NothingNew) => anew(world, w, folder),
        Ok(Old::InExcel) => go_on(world, w, folder),
        Ok(Old::Perhaps(workbook)) => perhaps(world, w, folder, &workbook),
        Err(why) => not_kept(world, w, &folder, &why),
    }
}

/// Somebody has saved in the old workbook. When that is in the CSV already, or only another program has written the CSV since, nobody is asked for nothing.
fn perhaps<W: World>(world: &W, w: Words, folder: Folder, workbook: &[u8]) -> Opened {
    let (opened, note) = match folder.opened(world) {
        Ok(Some(opened)) => opened,
        // it cannot be compared with anything any more, so it is kept beside the new one
        Ok(None) => return anew(world, w, folder),
        Err(why) => return not_kept(world, w, &folder, &why),
    };
    let csv = &folder.card.csv;
    let disk = match world.read(csv) {
        Ok(disk) => disk,
        Err(error) => {
            let trouble = world.trouble(&error, csv);
            let holder = world.holder(csv);
            let why = vec![reasons::not_read(w, trouble, holder.as_deref())];
            return refuse(world, &folder, why, true);
        }
    };
    let files = match folder.rows_of(world, &note, &disk) {
        Ok(Some(rows)) => Files {
            opened,
            note,
            disk,
            rows,
        },
        Ok(None) => Files::from_the_start(opened, note),
        Err(why) => return not_kept(world, w, &folder, &why),
    };
    let memory = folder.answers(world);
    let save = Save::new(w, &name_of(csv), workbook, files, &memory, false);
    if save.is_ok_and(|save| save.is_all_written()) {
        return anew(world, w, folder);
    }
    let path = folder.workbook(world).unwrap_or_default();
    let saved = world.stamp(&path).map(|stamp| stamp.changed);
    let saved = saved.unwrap_or_else(|_| world.now());
    ask(folder, |folder| Asks::Again { folder, saved }, vec![], None)
}

/// A new workbook, made of the CSV as it is now.
fn anew<W: World>(world: &W, w: Words, mut folder: Folder) -> Opened {
    let table = match csv::read(world, &folder.card.csv, folder.card.letters) {
        Ok(Csv::Table(table)) => table,
        Ok(Csv::Letters { data, guess }) => {
            let read = |all| readings(&data, guess, world.system_alphabet(), all);
            let (few, all) = (read(false), read(true));
            let asks = |folder| Asks::Alphabet {
                folder,
                few,
                all,
                shows_all: false,
                chosen: 0,
            };
            return ask(folder, asks, vec![], None);
        }
        Err(why) => {
            world.release(&folder.card.csv);
            let file = name_of(&folder.card.csv);
            let again = matches!(why, NotOpened::Windows { .. });
            let NotOpened::Refused { place, .. } = &why else {
                return no(&folder.card.csv, why.said(w, &file), vec![], again);
            };
            return no(&folder.card.csv, why.said(w, &file), place.clone(), again);
        }
    };
    let layout = layout_key(&table).map(|key| Home(world).layout(&key));
    let layout = layout.unwrap_or_default();
    let made = workbook_of(&table, &name_of(&folder.card.csv), &layout);
    let made = made.map_err(|error| NotKept {
        trouble: world.trouble(&error, &folder.path),
        path: folder.path.clone(),
    });
    let opened = made.map_err(NoWorkbook::NotKept).and_then(|workbook| {
        let fresh = Fresh {
            data: &table.data,
            note: &table.note(),
            workbook: &workbook,
        };
        Home(world).open(&mut folder, fresh)
    });
    match opened {
        Ok((_, is_kept)) => {
            let (rows, columns) = (table.rows.len(), table.width);
            Home(world).log(Logged::Opened { rows, columns });
            let look = Some(layout).filter(|layout| *layout != Layout::default());
            let mut work = Work::new(world, w, folder, &table);
            work.is_new(look.map(|look| look.hidden.len()), is_kept);
            let acts = work.ask_excel(world);
            Opened::Work(Box::new(work), acts)
        }
        // somebody has opened it a moment ago
        Err(NoWorkbook::InExcel) => go_on(world, w, folder),
        Err(NoWorkbook::NotKept(why)) => not_kept(world, w, &folder, &why),
        Err(NoWorkbook::Stopped(why)) => broken(world, w, folder, why),
    }
}

fn workbook_of(table: &Table, file: &str, layout: &Layout) -> std::io::Result<Vec<u8>> {
    let mut book = Cursor::new(Vec::new());
    write_workbook(table, &sheet_name(file), layout, &mut book)?;
    Ok(book.into_inner())
}

/// The workbook from before, with everything that is in it.
fn go_on<W: World>(world: &W, w: Words, folder: Folder) -> Opened {
    let table = match folder.opened(world) {
        Ok(opened) => opened.and_then(|(csv, note)| {
            let limits = Limits::default();
            open_written(csv, &note, &limits).ok()
        }),
        Err(why) => return not_kept(world, w, &folder, &why),
    };
    let Some(table) = table else {
        // Without our notes nobody can say what is new in it, and as long as Excel has it, nothing can take its place
        let open = NotRemoved::Open(name_of(&folder.card.csv));
        return refuse(world, &folder, reasons::not_removed(w, &open), true);
    };
    let mut work = Work::new(world, w, folder, &table);
    drop(table); // what follows compares, and that needs the memory
    let acts = work.ask_excel(world);
    work.go_on(world, w);
    Opened::Work(Box::new(work), acts)
}

fn put_back<W: World>(world: &W, w: Words, mut folder: Folder, what: Rescue) -> Opened {
    match copies::put_back(world, w, &mut folder, what) {
        Ok(_) => begin(world, w, folder),
        Err((what, why)) => ask(folder, |folder| Asks::Rescue { folder, what }, why, None),
    }
}

// ---- the ends

fn ask(folder: Folder, asks: impl FnOnce(Folder) -> Asks, why: Why, act: Option<Act>) -> Opened {
    let opening = Opening {
        csv: folder.card.csv.clone(),
        asks: asks(folder),
        why,
    };
    Opened::Asks(Box::new(opening), act.into_iter().collect())
}

/// The two worst ends of a writing have a window of their own.
fn broken<W: World>(world: &W, w: Words, folder: Folder, why: Stopped) -> Opened {
    if let Some(what) = Rescue::after(why) {
        return ask(folder, |folder| Asks::Rescue { folder, what }, vec![], None);
    }
    let holder = folder.holder(world, why);
    let file = name_of(&folder.card.csv);
    let said = reasons::stopped(w, &file, why, holder.as_deref(), &folder.path);
    refuse(world, &folder, said, true)
}

fn not_kept<W: World>(world: &W, w: Words, folder: &Folder, why: &NotKept) -> Opened {
    refuse(world, folder, reasons::own_folder(w, why), true)
}

/// Whoever only says no does not keep the CSV from others.
fn refuse<W: World>(world: &W, folder: &Folder, why: Why, again: bool) -> Opened {
    world.release(&folder.card.csv);
    no(&folder.card.csv, why, vec![], again)
}

fn no(csv: &Path, why: Why, excerpt: Vec<Excerpt>, again: bool) -> Opened {
    let opening = Opening {
        csv: csv.into(),
        asks: Asks::No {
            why,
            excerpt,
            again,
        },
        why: vec![],
    };
    Opened::Asks(Box::new(opening), vec![])
}
