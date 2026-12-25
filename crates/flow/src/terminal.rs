//! `check`, `undo` and `remove` in a terminal: the same rules, other words around them. Nothing is asked here.

use std::path::PathBuf;

use crate::world::{Lang, World};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    /// Without a command: the window. Nothing for the terminal.
    Window(Option<PathBuf>),
    Check(PathBuf),
    Undo {
        file: PathBuf,
        list: bool,
    },
    Remove,
    Help,
    Version,
    /// Something else was typed.
    Unknown,
}

/// -> the text for the terminal and the number at the end: 0 done, 1 wrong command, 2 nothing touched, 3 unexpected.
pub fn run<W: World>(world: &mut W, command: &Command, lang: Lang) -> (String, i32) {
    todo!()
}
