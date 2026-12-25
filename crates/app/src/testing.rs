//! What several tests need on a real Windows.

use std::ffi::c_void;
use std::fs;
use std::io::{BufRead, BufReader, Write, stderr};
use std::iter::successors;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::Shell::DROPFILES;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::files::resolved;
use crate::kit::win32::first_window;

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

/// One test after the other has the screen. A window that another one opens meanwhile would take the keyboard away from it.
static SCREEN: Mutex<()> = Mutex::new(());

pub struct Screen {
    /// Its end is the message that the test is over.
    _test: Sender<()>,
    _mine: MutexGuard<'static, ()>,
}

impl Screen {
    /// Ends all tests when this one still waits for a window after so many seconds. Without that the machine would wait too, until its time is over.
    pub fn mine(seconds: u64) -> Screen {
        let mine = SCREEN.lock().unwrap_or_else(PoisonError::into_inner); // a test that fails closes its window too
        let (test, end) = channel();
        let name = thread::current().name().unwrap_or_default().to_owned();
        thread::spawn(move || {
            let time = Duration::from_secs(seconds);
            if end.recv_timeout(time) == Err(RecvTimeoutError::Timeout) {
                let open = windows_of(std::process::id()).into_iter().map(words_in);
                let open: Vec<String> = open.collect();
                let open = open.join("\n");
                // `eprintln` would hand it to the test, and a test that hangs shows nothing any more
                let _ = writeln!(
                    stderr(),
                    "{name} still waits after {seconds} seconds. Open:\n{open}"
                );
                std::process::exit(101);
            }
        });
        Screen {
            _test: test,
            _mine: mine,
        }
    }
}

/// The windows of a program that can be seen.
pub fn windows_of(program: u32) -> Vec<HWND> {
    let mut found = Vec::new();
    first_window(|window| {
        let mut owner = 0;
        // SAFETY: asks for numbers
        let is_seen = unsafe {
            GetWindowThreadProcessId(window, Some(&mut owner));
            IsWindowVisible(window).as_bool()
        };
        if is_seen && owner == program {
            found.push(window);
        }
        false
    });
    found
}

/// The title of a window, and the words of everything that stands in it.
pub fn words_in(window: HWND) -> String {
    let next = |handle, which| {
        // SAFETY: asks for a handle
        unsafe { GetWindow(handle, which) }.ok()
    };
    let parts = successors(next(window, GW_CHILD), |part| next(*part, GW_HWNDNEXT));
    let words: Vec<String> = parts.map(words_of).collect();
    format!("{}: {}", words_of(window), words.join(" | "))
}

/// Without a message to the thread of the window, because it may be one that hangs.
fn words_of(window: HWND) -> String {
    let mut letters = [0; 300];
    // SAFETY: Windows writes at most as many letters as there is room for
    let count = unsafe { InternalGetWindowText(window, &mut letters) };
    String::from_utf16_lossy(letters.get(..count.max(0) as usize).unwrap_or_default())
}

// The crate has it in a part that we do not use for anything else
windows::core::link!("kernel32.dll" "system" fn GlobalAlloc(how: u32, bytes: usize) -> *mut c_void);

/// What Windows sends with `WM_DROPFILES` when somebody drops these files on a window.
pub fn dropping(files: &[&str]) -> WPARAM {
    let head = DROPFILES {
        pFiles: size_of::<DROPFILES>() as u32, // the names begin behind it
        fWide: true.into(),
        ..Default::default()
    };
    let names = files.iter().flat_map(|file| file.encode_utf16().chain([0]));
    let names: Vec<u16> = names.chain([0]).collect();
    // SAFETY: the memory is as long as what is written into it. From then on it belongs to whoever gets the message
    unsafe {
        let memory = GlobalAlloc(0, size_of::<DROPFILES>() + size_of_val(names.as_slice()));
        assert!(!memory.is_null());
        memory.cast::<DROPFILES>().write(head);
        let place = memory.byte_add(size_of::<DROPFILES>());
        place
            .cast::<u16>()
            .copy_from_nonoverlapping(names.as_ptr(), names.len());
        WPARAM(memory as usize)
    }
}

/// It ends at the latest when it is dropped.
pub struct Program(pub Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Another program that has a file open as Excel has it: the others may read, but neither write nor rename it.
pub struct Editor(#[expect(dead_code, reason = "its end is what counts")] Program);

impl Editor {
    pub fn open(file: &Path) -> Editor {
        let line = format!(
            "$file = [IO.File]::Open('{}', 'Open', 'ReadWrite', 'Read'); 'open'; [Console]::In.ReadLine()",
            file.display()
        );
        let started = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &line])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn();
        let mut program = Program(started.unwrap());
        let mut answer = String::new();
        let output = program.0.stdout.take().unwrap();
        BufReader::new(output).read_line(&mut answer).unwrap();
        assert_eq!(answer.trim(), "open");
        Editor(program)
    }
}
