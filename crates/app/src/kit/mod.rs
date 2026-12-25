//! One function draws every `Page`. Windows' own controls, nothing of our own.

pub mod layout;
pub mod signs;

#[cfg(windows)]
pub mod appear;
