//! From the start of the program to its first window, or to the answer in the terminal.

use std::ffi::OsString;
use std::panic::{self, PanicHookInfo};
use std::path::{Path, PathBuf};

use nomangle_flow::home::Home;
use nomangle_flow::session::Session;
use nomangle_flow::shared::Logged;
use nomangle_flow::terminal::{self, Command};
use nomangle_flow::texts::Words;
use nomangle_flow::world::{Lang, Stands};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};

use crate::command::{self, Call};
use crate::files::resolved;
use crate::kit::plain;
use crate::menu_entry::{MenuEntry, tell_windows};
use crate::real::{self, Real};
use crate::run::desk::{self, Wires};
use crate::run::this_pc::ThisPc;
use crate::run::worker::{Pace, Worker};
use crate::store::Wishes;
use crate::{console, region, shell};

/// The number for something that nobody expected.
const UNEXPECTED: i32 = 3;

/// `words`: what stands behind the name of the program. -> the number with which it ends
pub fn start(words: impl IntoIterator<Item = OsString>) -> i32 {
    // SAFETY: only a number. From here on Windows takes its libraries from its own folder, and never from the one in which our .exe was put
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    let call = command::read(words);
    let (home, voice) = (real::home(), Voice::of(&call));
    ends_with_a_sentence_after_a_mistake(home.clone(), voice);
    let Some(home) = home else {
        voice.says_that_it_has_to_close();
        return UNEXPECTED;
    };
    match call.command {
        Command::Window(file) => in_a_window(home, call.lang, file, (call.others, call.left_out)),
        command => in_the_terminal(home, voice.lang, command),
    }
}

/// How the program speaks when there is no window yet, or none any more.
#[derive(Clone, Copy)]
struct Voice {
    lang: Lang,
    has_a_window: bool,
}

impl Voice {
    /// A terminal of Windows turns no lines, so Arabic is only for the one who asks for it.
    fn of(call: &Call) -> Voice {
        let has_a_window = matches!(call.command, Command::Window(_));
        let usual = match has_a_window {
            true => region::language(),
            false => Lang::En,
        };
        Voice {
            lang: call.lang.unwrap_or(usual),
            has_a_window,
        }
    }

    fn says_that_it_has_to_close(self) {
        let words = Words(self.lang);
        let sentence = words.t("no.unexpected", &[]);
        match self.has_a_window {
            true => plain::say(HWND::default(), words, &sentence),
            false => console::say(&sentence),
        }
    }
}

/// A mistake of ours. Nothing is half written: every step on the disk can be cut off at any place.
fn ends_with_a_sentence_after_a_mistake(home: Option<PathBuf>, voice: Voice) {
    panic::set_hook(Box::new(move |mistake| {
        if let Some(home) = &home {
            log(mistake, home);
        }
        voice.says_that_it_has_to_close();
        std::process::exit(UNEXPECTED);
    }));
}

/// The place in our source, but never what the mistake says, because a value from a file could stand in it.
fn log(mistake: &PanicHookInfo, home: &Path) {
    let Some(place) = mistake.location() else {
        return;
    };
    let file = Path::new(place.file()).file_name().unwrap_or_default();
    let place = format!("unexpected at={}:{}", file.to_string_lossy(), place.line());
    // The log takes only words that stand in the program. This one is made here, once, a moment before the end
    let place: &'static str = Box::leak(place.into_boxed_str());
    Home(&Real::new(home.into(), None)).log(Logged::Stopped(place));
}

fn in_the_terminal(home: PathBuf, lang: Lang, command: Command) -> i32 {
    let known = |file: PathBuf| resolved(&file).unwrap_or(file);
    let command = match command {
        Command::Check(file) => Command::Check(known(file)),
        Command::Undo { file, list } => Command::Undo {
            file: known(file),
            list,
        },
        other => other,
    };
    let (answer, code) = terminal::run(&mut Real::new(home, None), &command, lang);
    console::say(&answer);
    code
}

fn in_a_window(
    home: PathBuf,
    wish: Option<Lang>,
    file: Option<PathBuf>,
    (others, left_out): (Vec<PathBuf>, usize),
) -> i32 {
    desk::run(wish, others, left_out, move |wires: Wires| {
        let window = wires.window.unwrap_or_default();
        let ours = wires.window.map(|window| HWND(window as *mut _));
        let world = Real::new(home.clone(), ours);
        keep_the_entry_right(&world);
        let session = Session::new(world, wish);
        let hands = ThisPc { home, window };
        Worker::new(session, hands, wires.front, wires.mailbox, Pace::default()).run(file);
    })
}

/// The person has moved the .exe, uses a newer one or has chosen the other language: then the entry in the right-click menu has to say so too.
fn keep_the_entry_right(world: &Real) {
    if let Ok(exe) = std::env::current_exe() {
        let (stands, lang) = (shell::stands(&exe), world.chosen_language());
        // no reason to refuse the work of the person
        let _ = match stands {
            Stands::Store => {
                let wishes = Wishes::of_this_person();
                if wishes.is_first_start() {
                    tell_windows();
                }
                wishes.keep_language(lang)
            }
            _ => MenuEntry::of_this_person().follow(&exe, stands, lang),
        };
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command as Start;
    use std::time::Duration;
    use std::{env, fs, thread};

    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};

    use super::*;
    use crate::kit::draw::as_a_sentence;
    use crate::testing::{Folder, Program, Screen, windows_of, words_in};

    #[test]
    fn a_mistake_of_ours_ends_with_a_sentence_and_a_line_in_the_log() {
        let (_screen, home) = (Screen::mine(60), Folder::new("mistake"));
        let words = [
            "start::tests::a_program_with_a_mistake",
            "--exact",
            "--ignored",
        ];
        let program = Start::new(env::current_exe().unwrap())
            .args(words)
            .env("HOME_OF_THE_TEST", &home.0)
            .spawn();
        let mut program = Program(program.unwrap());
        let window = loop {
            match windows_of(program.0.id()).first() {
                Some(window) => break *window,
                None => thread::sleep(Duration::from_millis(50)),
            }
        };
        let must = as_a_sentence(&Words(Lang::En).t("no.unexpected", &[]), Lang::En);
        let said = words_in(window);
        assert!(said.contains(&must), "{said}");
        // SAFETY: a message without anything in it
        unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
        assert_eq!(program.0.wait().unwrap().code(), Some(UNEXPECTED));
        let log = fs::read_to_string(home.0.join("log.txt")).unwrap();
        assert!(log.contains("unexpected at=start.rs:"), "{log}");
        assert!(!log.contains("0104"), "{log}");
    }

    /// It ends the program in which it runs, so it needs one of its own.
    #[test]
    #[ignore = "started by the test above"]
    fn a_program_with_a_mistake() {
        let voice = Voice {
            lang: Lang::En,
            has_a_window: true,
        };
        ends_with_a_sentence_after_a_mistake(
            env::var_os("HOME_OF_THE_TEST").map(PathBuf::from),
            voice,
        );
        let _ = thread::spawn(|| panic!("0104 is a value from a file")).join();
    }

    fn voice(words: &[&str]) -> (Lang, bool) {
        let voice = Voice::of(&command::read(words.iter().map(OsString::from)));
        (voice.lang, voice.has_a_window)
    }

    #[test]
    fn a_terminal_speaks_arabic_only_when_it_is_told_to() {
        assert_eq!(voice(&["check", "list.csv"]), (Lang::En, false));
        assert_eq!(
            voice(&["check", "list.csv", "--lang", "ar"]),
            (Lang::Ar, false)
        );
        assert_eq!(voice(&["list.csv"]), (region::language(), true));
        assert_eq!(voice(&["list.csv", "--lang", "ar"]), (Lang::Ar, true));
    }
}
