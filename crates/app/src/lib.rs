//! NoMangle for Windows: the window, the files and the shell. What happens after what stands in `nomangle-flow`, and every sentence too.

pub mod clipboard;
pub mod kit;

#[cfg(windows)]
pub mod files;
#[cfg(windows)]
pub mod registry;
#[cfg(windows)]
pub mod shell;
