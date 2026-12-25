//! What a window has to do for the program, and what it says. There are two: ours (`window.rs`), and the plain one (`plain.rs`) for the day on which
//! Windows cannot make ours.

use std::path::PathBuf;
use std::rc::Rc;

use nomangle_flow::folder::Place;
use nomangle_flow::page::Page;
use nomangle_flow::session::Event;
use nomangle_flow::world::Lang;
use windows::Win32::Foundation::HWND;
use windows::core::Result;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Said {
    Event(Event),
    /// Files were dropped on the window.
    Dropped(Vec<PathBuf>),
    /// There may be something to do on the thread of the window.
    Called,
    /// The person has started the program once more for the CSV of this window.
    Summoned,
}

pub trait Face {
    /// For the boxes and dialogs that stand in front of this window.
    fn handle(&self) -> HWND;
    /// Shows this page and makes the window visible, but not when the person has closed it: only `appear` brings such a window back.
    /// An error means that Windows has no room for a control: then the plain window must do it.
    fn show(&self, page: Rc<Page>) -> Result<()>;
    /// Whether the page stands there, so that the next order can follow. The plain window needs a moment for each one.
    fn is_ready(&self) -> bool {
        true
    }
    /// From now on in this language. The next page begins on its side.
    fn speak(&self, lang: Lang);
    /// The place where the person had it last time, when there is still a screen.
    fn move_to(&self, place: Place);
    /// Above all other windows, but the keyboard stays where it is.
    fn appear(&self);
    /// Above the other windows, and nothing else. One that the person has closed stays closed, and one that nobody has seen yet comes by itself.
    fn raise(&self);
    /// The person looks for this window: it comes to the front, with the keyboard.
    fn come_to_the_front(&self);
    /// The person has closed the window, and the work behind it is not over yet.
    fn hide(&self);
    /// The keyboard goes back to where the person was working. Our window stays above it, so the next step can be seen.
    fn back_to_the_other_program(&self);
    fn minimise(&self);
    /// The end of the window ends the loop of its thread.
    fn close(&self);
}
