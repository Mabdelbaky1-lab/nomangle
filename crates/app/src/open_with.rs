//! Our entry under "Open with" for CSV files: five places below `HKEY_CURRENT_USER`, for this person only. The program for a double click stays as it is.

use std::io;
use std::path::{Path, PathBuf};

use nomangle_flow::texts::{Words, unframed};
use nomangle_flow::world::{Lang, Stands};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};

use crate::registry;

/// Our name for CSV files that are opened with this program.
const KIND: &str = "NoMangle.csv";
const NAME: &str = "NoMangle";

/// The tests have a place of their own, so they never touch the entry of the person who runs them.
pub struct OpenWith {
    software: String,
}

impl OpenWith {
    pub fn of_this_person() -> OpenWith {
        OpenWith {
            software: "Software".into(),
        }
    }

    /// Is the entry there, and does it start this .exe?
    pub fn starts(&self, exe: &Path) -> bool {
        self.command()
            .is_some_and(|command| command.eq_ignore_ascii_case(&command_for(exe)))
    }

    pub fn turn_on(&self, exe: &Path, lang: Lang) -> io::Result<()> {
        if self.starts(exe) {
            return Ok(());
        }
        let made = self.write(exe, lang);
        if made.is_err() {
            let _ = self.remove(); // half an entry is worse than none, and the first mistake is the one to tell
        }
        tell_windows();
        made
    }

    pub fn turn_off(&self) -> io::Result<()> {
        let removed = self.remove();
        tell_windows();
        removed
    }

    /// The program was moved, or a newer one was put into another folder, and started there: the entry goes with it. One that the person did not
    /// want is not made.
    pub fn follow(&self, exe: &Path, stands: Stands, lang: Lang) -> io::Result<()> {
        let Some(command) = self.command() else {
            return Ok(());
        };
        let is_lost = program_in(&command).is_none_or(|old| !old.exists());
        match stands {
            Stands::Firm => self.turn_on(exe, lang),
            Stands::Downloads if is_lost => self.turn_on(exe, lang),
            Stands::Downloads | Stands::Temporary => Ok(()),
        }
    }

    fn command(&self) -> Option<String> {
        let list = self.key(r"Classes\.csv\OpenWithProgids");
        registry::text(HKEY_CURRENT_USER, &list, KIND)?;
        let command = self.key(&format!(r"Classes\{KIND}\shell\open\command"));
        registry::text(HKEY_CURRENT_USER, &command, "")
    }

    fn key(&self, below: &str) -> String {
        format!(r"{}\{below}", self.software)
    }

    fn write(&self, exe: &Path, lang: Lang) -> io::Result<()> {
        let words = Words(lang);
        let (command, sign) = (command_for(exe), format!("\"{}\",0", exe.display()));
        // the signs that keep a name in its place in a sentence would become a part of it here
        let shown = unframed(&words.t("shell.openwith", &[]));
        let about = words.t("app.line", &[]);
        let abilities = self.key(r"NoMangle\Capabilities");
        for (key, name, value) in [
            (r"Classes\NoMangle.csv\DefaultIcon", "", &*sign),
            (r"Classes\NoMangle.csv\shell\open\command", "", &command),
            (
                r"Classes\Applications\nomangle.exe",
                "FriendlyAppName",
                &shown,
            ),
            (
                r"Classes\Applications\nomangle.exe\SupportedTypes",
                ".csv",
                "",
            ),
            (
                r"Classes\Applications\nomangle.exe\shell\open\command",
                "",
                &command,
            ),
            (r"NoMangle\Capabilities", "ApplicationName", &shown),
            (r"NoMangle\Capabilities", "ApplicationDescription", &about),
            (r"NoMangle\Capabilities\FileAssociations", ".csv", KIND),
            ("RegisteredApplications", NAME, &abilities),
            (r"Classes\.csv\OpenWithProgids", KIND, ""), // the last one: only now Windows shows it
        ] {
            registry::set_text(&self.key(key), name, value)?;
        }
        Ok(())
    }

    /// All five, also when one of them cannot be removed.
    fn remove(&self) -> io::Result<()> {
        [
            registry::remove_value(&self.key(r"Classes\.csv\OpenWithProgids"), KIND),
            registry::remove_value(&self.key("RegisteredApplications"), NAME),
            registry::remove_key(&self.key(r"Classes\NoMangle.csv")),
            registry::remove_key(&self.key(r"Classes\Applications\nomangle.exe")),
            registry::remove_key(&self.key("NoMangle")),
        ]
        .into_iter()
        .collect()
    }
}

/// Both paths in quotation marks, or a space in one of them breaks it in two.
fn command_for(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

fn program_in(command: &str) -> Option<PathBuf> {
    let (exe, _) = command.strip_prefix('"')?.split_once('"')?;
    Some(exe.into())
}

/// Else the Explorer shows the old list until the next start of Windows.
fn tell_windows() {
    // SAFETY: only two numbers
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Place(OpenWith);

    impl Place {
        fn new(name: &str) -> Place {
            let software = format!(r"Software\NoMangle tests\{name} {}", std::process::id());
            Place(OpenWith { software })
        }
        fn read(&self, key: &str, name: &str) -> Option<String> {
            registry::text(HKEY_CURRENT_USER, &self.0.key(key), name)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = registry::remove_key(&self.0.software);
        }
    }

    const EXE: &str = r"C:\Program Files\كشف حساب\nomangle.exe";

    #[test]
    fn the_entry_comes_and_goes_as_a_whole() {
        let place = Place::new("whole");
        let exe = Path::new(EXE);
        place.0.turn_off().unwrap(); // nothing to do is no mistake
        assert!(!place.0.starts(exe));
        place.0.turn_on(exe, Lang::En).unwrap();
        assert!(place.0.starts(exe) && !place.0.starts(Path::new(r"C:\nomangle.exe")));
        let command = format!("\"{EXE}\" \"%1\"");
        let read = |key, name| place.read(key, name);
        assert_eq!(
            read(r"Classes\NoMangle.csv\shell\open\command", ""),
            Some(command)
        );
        assert_eq!(
            read(r"Classes\.csv\OpenWithProgids", KIND).as_deref(),
            Some("")
        );
        assert_eq!(
            read(r"Classes\.csv", ""),
            None,
            "the program for a double click is not ours"
        );
        let abilities = read("RegisteredApplications", NAME).unwrap();
        let kind = registry::text(
            HKEY_CURRENT_USER,
            &format!(r"{abilities}\FileAssociations"),
            ".csv",
        );
        assert_eq!(kind.as_deref(), Some(KIND));

        place.0.turn_off().unwrap();
        for (key, name) in [
            (r"Classes\.csv\OpenWithProgids", KIND),
            ("RegisteredApplications", NAME),
            (r"Classes\NoMangle.csv\shell\open\command", ""),
            (r"Classes\Applications\nomangle.exe", "FriendlyAppName"),
            (r"NoMangle\Capabilities", "ApplicationName"),
        ] {
            assert_eq!(read(key, name), None, "{key} {name}");
        }
    }

    #[test]
    fn windows_gets_our_name_and_nothing_around_it() {
        for lang in Lang::ALL {
            let place = Place::new("name");
            place.0.turn_on(Path::new(EXE), lang).unwrap();
            for (key, name) in [
                (r"Classes\Applications\nomangle.exe", "FriendlyAppName"),
                (r"NoMangle\Capabilities", "ApplicationName"),
            ] {
                assert_eq!(place.read(key, name).as_deref(), Some(NAME), "{lang:?}");
            }
        }
    }

    #[test]
    fn the_entry_follows_a_program_that_was_moved() {
        let place = Place::new("moved");
        let (gone, here) = (Path::new(EXE), std::env::current_exe().unwrap());
        let follows = |exe: &Path, stands| {
            place.0.follow(exe, stands, Lang::En).unwrap();
            place.0.starts(exe)
        };
        assert!(
            !follows(&here, Stands::Firm),
            "nobody has asked for an entry"
        );
        place.0.turn_on(gone, Lang::En).unwrap();
        assert!(!follows(&here, Stands::Temporary));
        assert!(follows(&here, Stands::Downloads), "the old one is gone");
        let newer = Path::new(r"C:\another folder\nomangle.exe");
        assert!(
            !follows(newer, Stands::Downloads),
            "the old one stands in a better place"
        );
        assert!(follows(newer, Stands::Firm));
    }
}
