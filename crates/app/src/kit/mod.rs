//! One function shows every `Page`. The controls are Windows' own, nothing is drawn that Windows can draw.

pub mod layout;
pub mod signs;
pub mod theme;

#[cfg(windows)]
pub mod appear;
#[cfg(windows)]
pub mod draw;
#[cfg(windows)]
pub mod look;
