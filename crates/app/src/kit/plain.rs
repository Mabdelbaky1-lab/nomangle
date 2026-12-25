//! The plain window: the same page in a box that Windows makes. It is there for the day on which Windows cannot make our own window, and it can do everything
//! that ours can. Only it is not pretty, a long list comes in parts, and there is no field to search in it.

#[cfg(windows)]
mod dialog;
pub mod sheet;

#[cfg(windows)]
pub use dialog::{Plain, say};
