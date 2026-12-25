//! The answer to a command, in the terminal in which it was typed. A program with windows has no terminal of its own, and Windows does not connect it to the
//! one from which it was started. When the output is a file or a pipe, it goes there: the same letters, as UTF-8.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::io::{AsRawHandle, BorrowedHandle};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Console::*;

use crate::files::numbered;

/// Without a terminal, a file and a pipe there is nobody who could read it. When the file cannot take it, because the disk is full, it stands in the terminal.
pub fn say(text: &str) {
    let text = format!("{}\n", text.trim_end());
    let given = given_output(); // before the next line, because Windows may put the terminal in its place there
    // SAFETY: takes a number. An error means that we have a terminal already, or that there is none
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    let given = given.filter(|output| !is_a_terminal(output));
    if !given.is_some_and(|mut file| file.write_all(text.as_bytes()).is_ok()) {
        let _ = to_the_terminal(&text);
    }
}

/// What stands behind a `>` or a `|`. `None`: nothing does.
fn given_output() -> Option<File> {
    // SAFETY: asks for a handle that stays open as long as the program runs. Ours is a second one for the same file
    let output = unsafe {
        let output = GetStdHandle(STD_OUTPUT_HANDLE)
            .ok()
            .filter(|output| !output.0.is_null())?;
        BorrowedHandle::borrow_raw(output.0).try_clone_to_owned()
    };
    output.ok().map(File::from)
}

/// Only a program that is connected to the terminal gets an answer, else it looks like a file.
fn is_a_terminal(output: &File) -> bool {
    // SAFETY: asks about an open handle
    unsafe { GetConsoleMode(HANDLE(output.as_raw_handle()), &mut CONSOLE_MODE(0)) }.is_ok()
}

fn to_the_terminal(text: &str) -> io::Result<()> {
    let terminal = OpenOptions::new().write(true).open("CONOUT$")?;
    // The terminal did not wait for us, so its next question stands in this line already
    write(&terminal, "\n")?;
    text.split_inclusive('\n')
        .try_for_each(|line| write(&terminal, line))
}

/// As UTF-16: with bytes the letters would depend on what the person has set in the terminal.
fn write(terminal: &File, line: &str) -> io::Result<()> {
    let letters: Vec<u16> = line.encode_utf16().collect();
    let mut rest = &letters[..];
    while !rest.is_empty() {
        let mut count = 0;
        // SAFETY: an open handle and a text with its length
        numbered(unsafe {
            WriteConsoleW(
                HANDLE(terminal.as_raw_handle()),
                rest,
                Some(&mut count),
                None,
            )
        })?;
        rest = rest.get(count.max(1) as usize..).unwrap_or_default();
    }
    Ok(())
}
