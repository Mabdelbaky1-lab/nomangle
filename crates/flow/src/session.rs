//! One file, from the first click to the end. Events go in, acts come out. No clock, no thread, no window: so every way can be played in a test.

use std::path::PathBuf;

use crate::folder::Place;
use crate::page::Page;
use crate::world::{Lang, World};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Event {
    /// A CSV was chosen, dropped, or given by "Open with".
    Open(PathBuf),
    /// The window: a button, an answer or a link, by its number in `page::id`.
    ///
    /// The first number of these five is the `turn` of the page on which it happened. When another page stands there now, nothing is done:
    /// Excel may have saved in between, or the next question may stand there, and the person has not seen what would be written.
    Press(u32, u16),
    Tick(u32, bool),
    Search(u32, String),
    /// The selected line of the list.
    Select(u32, usize),
    /// One of `Page::choices`.
    Choose(u32, usize),
    Language(Lang),
    /// The workbook has other bytes than before. Comes at most once for each save, and only when the file is whole (`Refused::try_again` of the
    /// core says when it is not). Not whole for ten seconds: it comes as it is, so the window can say it.
    Saved(Vec<u8>),
    /// Nobody has the workbook open any more.
    Closed,
    /// Every two seconds, and when the window comes to the front: is the CSV still ours?
    Look,
    /// Windows could not start a program for the workbook.
    NotOpened(i32),
    /// The program for the workbook has not answered for ten seconds.
    NoAnswer,
    /// The person has moved the window or changed its size.
    Moved(Place),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Show(Box<Page>),
    /// Above the other windows, with a sound, without taking the keyboard.
    Appear,
    OpenInExcel(PathBuf),
    /// Look at this file from now on, until `Forget`.
    Watch(PathBuf),
    Forget,
    PickFile,
    /// Another window of ours has this CSV already: that one comes to the front, and the workbook with it.
    GoTo(PathBuf),
    ShowInFolder(PathBuf),
    ShowFolder(PathBuf),
    /// Opens a file of ours as a double click would: `licences.txt`.
    OpenText(PathBuf),
    Copy(String),
    /// The window speaks this language from now on and begins at its side. Always the first act of a session.
    Language(Lang),
    /// The window goes to the place where the person had it last time. Without this act it chooses one.
    MoveTo(Place),
    /// The keyboard goes back to the program that had it before the person clicked here. Our window stays above it.
    BackToExcel,
    Minimise,
    /// The window goes away and the program ends with this number: 0 done, 1 wrong command, 2 nothing touched, 3 unexpected, 4 changes not written.
    End(i32),
}

pub struct Session<W: World> {
    pub world: W,
    // the opened file, its note, the last review, the answers, what stands on the disk: package 2
}

impl<W: World> Session<W> {
    /// `lang`: what stands behind `--lang`, for this one start.
    pub fn new(world: W, lang: Option<Lang>) -> Session<W> {
        Session { world }
    }
    /// The first window, when no file was given.
    pub fn start(&mut self) -> Vec<Act> {
        todo!()
    }
    pub fn on(&mut self, event: Event) -> Vec<Act> {
        todo!()
    }
    /// What the window shows when this event needs longer than one second. Asked before `on`, which may take half a minute.
    pub fn busy(&self, event: &Event) -> Option<Page> {
        todo!()
    }
    /// The same page in the other language, without doing anything again.
    pub fn page(&self) -> Page {
        todo!()
    }
}
