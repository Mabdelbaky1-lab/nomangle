//! NoMangle for Windows. Everything that it does stands in the library beside this file and in `nomangle-flow`.
#![cfg_attr(not(test), windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    let words = std::env::args_os().skip(1);
    std::process::exit(nomangle_app::start::start(words));
}

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "This program is for Windows. The part that does the work is the crate nomangle-core, and it runs everywhere."
    );
    std::process::exit(1);
}
