//! From the start of the program to its first window, or to the answer in the terminal.

use std::ffi::OsString;
use std::panic::{self, PanicHookInfo};
use std::path::{Path, PathBuf};

use nomangle_flow::home::Home;
use nomangle_flow::session::Session;
use nomangle_flow::shared::Logged;
use nomangle_flow::terminal::{self, Command};
use nomangle_flow::texts::Words;
use nomangle_flow::world::Lang;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::{
    LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories,
};

use crate::command::{self, Call};
use crate::files::resolved;
use crate::kit::plain;
use crate::open_with::OpenWith;
use crate::real::{self, Real};
use crate::run::desk::{self, Wires};
use crate::run::this_pc::ThisPc;
use crate::run::worker::{Pace, Worker};
use crate::{console, region, shell};

/// The number for something that nobody expected.
const UNEXPECTED: i32 = 3;

/// `words`: what stands behind the name of the program. -> the number with which it ends
pub fn start(words: impl IntoIterator<Item = OsString>) -> i32 {
    // SAFETY: only a number. From here on Windows takes its libraries from its own folder, and never from the one in which our .exe was put
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    let call = command::read(words);
    let (home, voice) = (real::home(), Voice::of(&call));
    panic::set_hook({
        let home = home.clone();
        Box::new(move |mistake| ends_with_a_sentence(mistake, home.as_deref(), voice))
    });
    let Some(home) = home else {
        voice.says_that_it_has_to_close();
        return UNEXPECTED;
    };
    match call.command {
        Command::Window(file) => in_a_window(home, call.lang, file, call.others),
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

/// A mistake of ours. Nothing is half written: every step on the disk can be cut off at any place. The person gets a sentence, and the log the place in our
/// source, but never what the mistake says, because a value from a file could stand in it.
fn ends_with_a_sentence(mistake: &PanicHookInfo, home: Option<&Path>, voice: Voice) {
    if let (Some(home), Some(place)) = (home, mistake.location()) {
        let file = Path::new(place.file()).file_name().unwrap_or_default();
        let place = format!("unexpected at={}:{}", file.to_string_lossy(), place.line());
        // The log takes only words that stand in the program. This one is made here, once, a moment before the end
        let place: &'static str = Box::leak(place.into_boxed_str());
        Home(&Real::new(home.into(), None)).log(Logged::Stopped(place));
    }
    voice.says_that_it_has_to_close();
    std::process::exit(UNEXPECTED);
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
    others: Vec<PathBuf>,
) -> i32 {
    desk::run(wish, others, move |wires: Wires| {
        let window = wires.window.unwrap_or_default();
        let ours = wires.window.map(|window| HWND(window as *mut _));
        let world = Real::new(home.clone(), ours);
        keep_the_entry_right(wish);
        let session = Session::new(world, wish);
        let hands = ThisPc { home, window };
        Worker::new(session, hands, wires.front, wires.mailbox, Pace::default()).run(file);
    })
}

/// The person has moved the .exe or uses a newer one: then the entry under "Open with" has to show the way to this one.
fn keep_the_entry_right(wish: Option<Lang>) {
    let lang = wish.unwrap_or_else(region::language);
    if let Ok(exe) = std::env::current_exe() {
        let _ = OpenWith::of_this_person().follow(&exe, shell::stands(&exe), lang); // no reason to refuse the work of the person
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
