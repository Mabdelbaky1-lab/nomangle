//! The commands, with the finished program and with a real terminal around it. A program that has windows gets no terminal from Windows, and a terminal does not
//! wait for it when somebody types its name. So neither its words nor the number at its end are a matter of course.
#![cfg(windows)]

use std::fs::{self, File, OpenOptions};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, thread};

use nomangle_app::region;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Console::*;

/// `WINBASE.H`: a terminal of its own that nobody sees.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// What `check` says about this file in every region: the zeros in front, and the title of the column in its own letters. Excel splits the lines only at the
/// separator of this Windows, so the file has that one.
fn csv() -> String {
    let separator = region::region().list.to_string();
    "الرمز;Name\r\n0104;Clay cup\r\n0105;Date syrup\r\n".replace(';', &separator)
}

const FIRST: &str = "list (2).csv: 3 rows, 2 columns";
const LAST: &str = "none of this happens";
const SAID: [&str; 3] = [FIRST, "0104 -> 104", LAST];
const TITLE: &str = "الرمز";

/// A folder with the CSV in it. The program is found by its name alone, as after an installation.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let folder = env::temp_dir().join(format!("nomangle {name} {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("list (2).csv"), csv()).unwrap();
        Place(folder)
    }

    fn run(&self, program: &str, words: &[&str]) -> Command {
        let ours = Path::new(env!("CARGO_BIN_EXE_nomangle")).parent().unwrap();
        let known = env::var_os("PATH").unwrap_or_default();
        let path = env::join_paths([ours.into()].into_iter().chain(env::split_paths(&known)));
        let mut command = Command::new(program);
        command
            .args(words)
            .current_dir(&self.0)
            .env("PATH", path.unwrap())
            .env("NOMANGLE_HOME", self.0.join("home"));
        command
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }

    /// What stands on the screen when somebody has given this command. This process has no terminal, or that of the person who runs the tests, so
    /// `the_other_half` gets one of its own.
    fn screen_after(&self, command: &[&str]) -> String {
        let half = ["the_other_half", "--exact", "--ignored"];
        let status = Command::new(env::current_exe().unwrap())
            .args(half)
            .env("PLACE", &self.0)
            .env("COMMAND", command.join("\n"))
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        assert!(status.unwrap().success());
        self.read("screen.txt")
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn assert_says(parts: &[&str], text: &str, place: &str) {
    for part in parts {
        assert!(
            text.contains(part),
            "{place} does not say {part:?}: {text:?}"
        );
    }
}

fn assert_says_everything(text: &str, place: &str) {
    assert_says(&SAID, text, place);
    assert_says(&[TITLE], text, place);
}

/// The ways of the first page, with the number for "done", for "nothing was touched" and for "no command of ours". A script waits without `start` too.
#[test]
fn a_script_can_wait_for_the_end_and_gets_the_number() {
    let place = Place::new("script");
    let scripts = [
        ("a.cmd", "nomangle"),
        ("b.cmd", "start /wait nomangle"),
        ("c.cmd", "start /b /wait nomangle"),
    ];
    for (name, start) in scripts {
        let lines = format!("@{start} %*\r\n@exit /b %errorlevel%\r\n");
        fs::write(place.0.join(name), lines).unwrap();
    }
    for (words, number) in [
        (&["check", "list (2).csv"][..], 0),
        (&["check", "no such file.csv"], 2),
        (&["--no-such-word"], 1),
    ] {
        for (name, start) in scripts {
            let script = [&["/d", "/c", name], words].concat();
            let status = place.run("cmd", &script).status().unwrap();
            assert_eq!(status.code(), Some(number), "{start}: {words:?}");
        }

        let line = words.join("' '");
        let line = format!("nomangle '{line}' | Out-Host; exit $LASTEXITCODE");
        let shell = ["-NoProfile", "-NonInteractive", "-Command", &line];
        let output = place.run("powershell", &shell).output().unwrap();
        assert_eq!(output.status.code(), Some(number), "PowerShell: {words:?}");
        let said = String::from_utf8_lossy(&output.stdout);
        assert_eq!(said.contains(FIRST), number == 0, "PowerShell: {said}");
    }
    assert_eq!(place.read("list (2).csv"), csv());
    assert!(!place.0.join("home").exists(), "`check` keeps nothing");
}

#[test]
fn in_a_terminal_the_words_stand_on_the_screen_and_a_file_gets_them_as_utf8() {
    let place = Place::new("terminal");
    let typed = "@nomangle check \"list (2).csv\"\r\n\
         @nomangle check \"list (2).csv\" > direct.txt\r\n\
         @start /b /wait nomangle check \"list (2).csv\" > waited.txt\r\n\
         @start /wait nomangle check \"list (2).csv\" > other.txt\r\n";
    fs::write(place.0.join("typed.cmd"), typed).unwrap();
    let screen = place.screen_after(&["cmd", "/d", "/c", "typed.cmd"]);
    assert_says_everything(&screen, "the screen");
    for name in ["direct.txt", "waited.txt"] {
        assert_says_everything(&place.read(name), name);
    }
    // Without /b, `start` keeps the file for itself, and the words come to the screen once more
    assert_eq!(place.read("other.txt"), "");
    assert_eq!(screen.matches(LAST).count(), 2);
}

/// Nobody would know that the words are lost. A full disk says no to them, and so does this file, which `<` opens only for reading.
#[test]
fn words_that_the_file_does_not_take_stand_on_the_screen() {
    let place = Place::new("full");
    let typed = "@nomangle check \"list (2).csv\" 1<\"list (2).csv\"\r\n";
    fs::write(place.0.join("typed.cmd"), typed).unwrap();
    let screen = place.screen_after(&["cmd", "/d", "/c", "typed.cmd"]);
    assert_says_everything(&screen, "the screen");
    assert_eq!(place.read("list (2).csv"), csv());
}

/// Both ways wait for the end. PowerShell reads what comes through a `|` in the code page of the terminal, and that is seldom UTF-8. So only the second way
/// shows an Arabic title for certain.
#[test]
fn powershell_shows_the_words_too() {
    let place = Place::new("letters");
    let screen = |line| {
        let shell = ["powershell", "-NoProfile", "-NonInteractive", "-Command"];
        place.screen_after(&[&shell[..], &[line]].concat())
    };
    let line = "nomangle check 'list (2).csv' | Out-Host";
    assert_says(&SAID, &screen(line), line);
    let line = "Start-Process nomangle 'check \"list (2).csv\"' -Wait -NoNewWindow";
    assert_says_everything(&screen(line), line);
}

#[test]
#[ignore = "started by the tests above, in a terminal of its own"]
fn the_other_half() {
    let place = std::mem::ManuallyDrop::new(Place(env::var_os("PLACE").unwrap().into())); // the other one tidies up
    let command = env::var("COMMAND").unwrap();
    let (program, words) = command.split_once('\n').unwrap();
    let terminal = || {
        OpenOptions::new()
            .read(true)
            .write(true)
            .open("CONOUT$")
            .unwrap()
    };
    let status = place
        .run(program, &words.split('\n').collect::<Vec<_>>())
        .stdin(Stdio::null())
        .stdout(terminal())
        .stderr(terminal())
        .status();
    assert!(status.unwrap().success());

    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end && !screen(&terminal()).contains(LAST) {
        thread::sleep(Duration::from_millis(100));
    }
    fs::write(place.0.join("screen.txt"), screen(&terminal())).unwrap();
}

/// All lines of the terminal one behind the other, so a line that was too long for it is whole here.
fn screen(terminal: &File) -> String {
    let (handle, mut size) = (
        HANDLE(terminal.as_raw_handle()),
        CONSOLE_SCREEN_BUFFER_INFO::default(),
    );
    // SAFETY: an open handle, and Windows writes no more letters than there is room for
    unsafe {
        GetConsoleScreenBufferInfo(handle, &mut size).unwrap();
        let lines = usize::try_from(size.dwCursorPosition.Y).unwrap() + 1;
        let mut letters = vec![0; lines * usize::try_from(size.dwSize.X).unwrap()];
        let mut count = 0;
        ReadConsoleOutputCharacterW(handle, &mut letters, COORD::default(), &mut count).unwrap();
        String::from_utf16_lossy(&letters[..count as usize])
    }
}
