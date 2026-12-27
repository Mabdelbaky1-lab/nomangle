//! The two threads and what goes between them. The window draws and passes on what the person does. The session works on the other thread, so a file with a
//! million rows never freezes the window, and it never sees a handle of Windows.

use std::path::PathBuf;

use nomangle_flow::folder::Place;
use nomangle_flow::page::Page;
use nomangle_flow::session::Event;
use nomangle_flow::world::Lang;

#[cfg(windows)]
pub mod desk;
pub mod front;
#[cfg(windows)]
pub mod this_pc;
pub mod worker;

/// What the second thread gets.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Mail {
    Event(Event),
    /// The person has closed the window in the middle of the work.
    Close,
    /// Something has happened in the folder of the workbook. Was the owner file there in that moment?
    Stirred {
        owner_file: bool,
    },
    /// The person has started the program once more for the same CSV and looks for the workbook now.
    Summoned,
}

/// What the thread of the window gets. It does one after the other.
#[derive(Clone, PartialEq, Debug)]
pub enum Order {
    Show(Box<Page>),
    /// For as long as the work lasts. The next page ends it.
    Busy(Box<Page>),
    Say(Notice),
    Language(Lang),
    MoveTo(Place),
    Appear,
    /// Above the other windows, and nothing else.
    Raise,
    BackToExcel,
    Minimise,
    PickFile,
    Copy(String),
    End(i32),
}

/// What has no page, because the session does not know it. A plain box of Windows says them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Notice {
    /// Another program of ours has this CSV, and we cannot bring its window to the front.
    StillOpen(PathBuf),
    /// Windows could not show a folder or a text, for the reason with this number.
    Windows(i32),
    /// Another program has the clipboard.
    NotCopied,
    /// So many files were dropped on top of those that get a window.
    LeftOut(usize),
}
