//! One function shows every `Page`. The controls are Windows' own, nothing is drawn that Windows can draw.

pub mod digits;
pub mod layout;
pub mod order;
pub mod parts;
pub mod place;
pub mod plain;
pub mod signs;
pub mod theme;

#[cfg(windows)]
pub mod appear;
#[cfg(windows)]
mod buttons;
#[cfg(windows)]
mod controls;
#[cfg(windows)]
pub mod draw;
#[cfg(windows)]
mod drop;
#[cfg(windows)]
mod excerpt;
#[cfg(windows)]
pub mod face;
#[cfg(windows)]
mod hint;
#[cfg(windows)]
mod list;
#[cfg(windows)]
pub mod look;
#[cfg(windows)]
mod speech;
#[cfg(windows)]
mod tip;
#[cfg(windows)]
pub mod win32;
#[cfg(windows)]
pub mod window;
