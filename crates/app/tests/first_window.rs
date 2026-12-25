//! The finished program as a double click starts it: every part of it together, and the real session. What it does with a CSV is tried in `tests/windows`.
#![cfg(windows)]

use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use nomangle_app::kit::draw::as_a_sentence;
use nomangle_app::kit::win32::first_window;
use nomangle_flow::page::id;
use nomangle_flow::samples;
use nomangle_flow::world::Lang;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::*;

/// So long a machine may need for one step.
const PATIENCE: Duration = Duration::from_secs(20);

struct Program {
    itself: Child,
    folder: PathBuf,
}

impl Program {
    fn start(lang: &str) -> Program {
        let folder = env::temp_dir().join(format!("nomangle first {lang} {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let itself = Command::new(env!("CARGO_BIN_EXE_nomangle"))
            .args(["--lang", lang])
            .env("NOMANGLE_HOME", folder.join("home"))
            .spawn()
            .unwrap();
        Program { itself, folder }
    }

    /// The window, as soon as it has this headline.
    fn says(&self, headline: &str) -> HWND {
        let end = Instant::now() + PATIENCE;
        let mut said = None;
        while Instant::now() < end {
            let window = first_window(|window| self.shows(window));
            said = window.map(headline_of);
            if let Some(window) = window
                && said.as_deref() == Some(headline)
            {
                return window;
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("the window says {said:?} and not {headline:?}");
    }

    fn shows(&self, window: HWND) -> bool {
        let mut owner = 0;
        // SAFETY: asks for numbers
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut owner));
            owner == self.itself.id() && IsWindowVisible(window).as_bool()
        }
    }

    /// The number with which it ends, or `None` when it goes on.
    fn end(&mut self) -> Option<i32> {
        let end = Instant::now() + PATIENCE;
        while Instant::now() < end {
            if let Some(status) = self.itself.try_wait().unwrap() {
                return status.code();
            }
            thread::sleep(Duration::from_millis(50));
        }
        None
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.itself.kill();
        let _ = self.itself.wait();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

/// The control itself has to say it: of another program `GetWindowText` knows only the titles.
fn headline_of(window: HWND) -> String {
    let mut letters = [0u16; 500];
    let mut count = 0;
    let room = WPARAM(letters.len());
    // SAFETY: Windows writes at most as many letters as there is room for
    unsafe {
        if let Ok(label) = GetDlgItem(Some(window), id::HEADLINE.into()) {
            let place = LPARAM(letters.as_mut_ptr() as isize);
            let how = SMTO_ABORTIFHUNG;
            SendMessageTimeoutW(label, WM_GETTEXT, room, place, how, 2000, Some(&mut count));
        }
    }
    String::from_utf16_lossy(letters.get(..count).unwrap_or_default())
}

fn send(window: HWND, message: u32, number: u16) {
    // SAFETY: a message with a number
    unsafe {
        PostMessageW(
            Some(window),
            message,
            WPARAM(number.into()),
            LPARAM::default(),
        )
    }
    .unwrap();
}

#[test]
fn the_first_window_comes_and_leaves_nothing_behind() {
    for (lang, word) in [(Lang::En, "en"), (Lang::Ar, "ar")] {
        let headline = |name| as_a_sentence(&samples::page(name, lang).unwrap().headline, lang);
        let mut program = Program::start(word);
        let window = program.says(&headline("first"));
        send(window, WM_COMMAND, id::WHAT_CHANGES);
        assert_eq!(program.says(&headline("pc")), window);
        send(window, WM_CLOSE, 0); // the X of a question goes back
        program.says(&headline("first"));
        send(window, WM_CLOSE, 0);
        assert_eq!(program.end(), Some(0));
        assert!(!program.folder.join("home").exists());
    }
}
