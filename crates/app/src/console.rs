//! The answer to a command, in the terminal in which it was typed. A program with windows has no terminal of its own, and Windows does not connect it to the
//! one from which it was started. When the output is a file or a pipe, it goes there: the same letters, as UTF-8.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::io::AsRawHandle;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Console::*;

use crate::files::numbered;

/// Without a terminal, a file and a pipe there is nobody who could read it.
pub fn say(text: &str) {
    let text = format!("{}\n", text.trim_end());
    let _ = match goes_to_a_file() {
        true => io::stdout().write_all(text.as_bytes()),
        false => to_the_terminal(&text),
    };
}

fn goes_to_a_file() -> bool {
    let mut mode = CONSOLE_MODE(0);
    // SAFETY: asks for a handle, and asks Windows about it. Without any output it is empty
    unsafe {
        let output = GetStdHandle(STD_OUTPUT_HANDLE).unwrap_or_default();
        !output.is_invalid() && GetConsoleMode(output, &mut mode).is_err()
    }
}

fn to_the_terminal(text: &str) -> io::Result<()> {
    // SAFETY: takes a number. An error means that we have a terminal already, or that there is none, and then the next line fails
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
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
