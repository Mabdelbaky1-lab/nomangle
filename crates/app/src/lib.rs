//! NoMangle for Windows: the window, the files and the shell. What happens after what stands in `nomangle-flow`, and every sentence too.

pub mod clipboard;
pub mod command;
pub mod kit;
pub mod region;
pub mod rights;
pub mod run;
pub mod trouble;
pub mod watch;

#[cfg(windows)]
pub mod claim;
#[cfg(windows)]
pub mod console;
#[cfg(windows)]
pub mod files;
#[cfg(windows)]
pub mod menu_entry;
#[cfg(windows)]
pub mod real;
#[cfg(windows)]
pub mod registry;
#[cfg(windows)]
pub mod shell;
#[cfg(windows)]
pub mod start;
#[cfg(windows)]
pub mod store;
#[cfg(all(test, windows))]
mod testing;
