//! NoMangle for Windows: the window, the files and the shell. What happens after what stands in `nomangle-flow`.
#![cfg_attr(not(test), windows_subsystem = "windows")]
#![allow(unused)] // START: goes away with the first window

#[cfg(windows)]
mod files;
#[cfg(windows)]
mod kit;
#[cfg(windows)]
mod shell;

#[cfg(windows)]
fn main() {}

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "This program is for Windows. The part that does the work is the crate nomangle-core, and it runs everywhere."
    );
    std::process::exit(1);
}
