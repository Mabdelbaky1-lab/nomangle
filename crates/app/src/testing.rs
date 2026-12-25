//! What several tests need on a real Windows.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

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
