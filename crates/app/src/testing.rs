//! What several tests need on a real Windows.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use crate::files::resolved;

/// A folder for one test. It goes away with everything in it.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let folder = std::env::temp_dir().join(format!("nomangle {name} {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Folder(resolved(&folder).unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Ends all tests when this one still waits for a window after so many seconds. Without it the machine would wait too, until its time is over.
pub struct Patience(#[expect(dead_code, reason = "its end is the message")] Sender<()>);

impl Patience {
    pub fn of(seconds: u64) -> Patience {
        let (test, end) = channel();
        let name = thread::current().name().unwrap_or_default().to_owned();
        thread::spawn(move || {
            let time = Duration::from_secs(seconds);
            if end.recv_timeout(time) == Err(RecvTimeoutError::Timeout) {
                eprintln!("{name} still waits after {seconds} seconds");
                std::process::exit(101);
            }
        });
        Patience(test)
    }
}

/// Another program that has a file open as Excel has it: the others may read, but neither write nor rename it. It ends when it is dropped.
pub struct Editor(Child);

impl Editor {
    pub fn open(file: &Path) -> Editor {
        let line = format!(
            "$file = [IO.File]::Open('{}', 'Open', 'ReadWrite', 'Read'); 'open'; [Console]::In.ReadLine()",
            file.display()
        );
        let mut program = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &line])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut answer = String::new();
        let output = program.stdout.take().unwrap();
        BufReader::new(output).read_line(&mut answer).unwrap();
        assert_eq!(answer.trim(), "open");
        Editor(program)
    }
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
