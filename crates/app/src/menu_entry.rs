//! Our entry for CSV files: the command in the right-click menu, and our name among the other apps under "Open with". Both for this person only.
//!
//! Windows has more places for a program, and we stay out of them. As soon as one stands in the short list of "Open with", Windows asks at every double click
//! on a CSV which program shall open it, and a double click has to stay what it was. `tests/windows/first_start.py` tries it.

use std::io;
use std::path::{Path, PathBuf};

use nomangle_flow::texts::{Words, unframed};
use nomangle_flow::world::{Lang, Stands};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};

use crate::registry;

const COMMAND: &str = r"Classes\SystemFileAssociations\.csv\shell\NoMangle";
const APP: &str = r"Classes\Applications\nomangle.exe";
/// Windows and other programs use them too, so they go only when nothing is left in them.
const SHARED: [&str; 4] = [
    r"Classes\SystemFileAssociations\.csv\shell",
    r"Classes\SystemFileAssociations\.csv",
    r"Classes\SystemFileAssociations",
    r"Classes\Applications",
];

/// The tests have a place of their own, so they never touch the entry of the person who runs them.
pub struct MenuEntry {
    software: String,
}

impl MenuEntry {
    pub fn of_this_person() -> MenuEntry {
        MenuEntry {
            software: "Software".into(),
        }
    }

    /// Is the entry there, and does it start this .exe?
    pub fn starts(&self, exe: &Path) -> bool {
        self.command()
            .is_some_and(|command| command.eq_ignore_ascii_case(&command_for(exe)))
    }

    /// Is there one at all, whichever .exe it starts?
    pub fn is_there(&self) -> bool {
        self.command().is_some()
    }

    pub fn turn_on(&self, exe: &Path, lang: Lang) -> io::Result<()> {
        if self.starts(exe) && self.label() == Some(plain(lang, "shell.command")) {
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

    /// The program was moved, a newer one was started from another folder, or the person has chosen the other language: the entry goes with it. One that the
    /// person did not want is not made.
    pub fn follow(&self, exe: &Path, stands: Stands, lang: Lang) -> io::Result<()> {
        let Some(command) = self.command() else {
            return Ok(());
        };
        let is_lost = program_in(&command).is_none_or(|old| !old.exists());
        match stands {
            Stands::Firm => self.turn_on(exe, lang),
            Stands::Downloads if is_lost || self.starts(exe) => self.turn_on(exe, lang),
            // in a package this entry would be seen by nobody: there `store.rs` does it
            Stands::Downloads | Stands::Temporary | Stands::Store => Ok(()),
        }
    }

    fn command(&self) -> Option<String> {
        registry::text(
            HKEY_CURRENT_USER,
            &self.key(&format!(r"{COMMAND}\command")),
            "",
        )
    }

    fn label(&self) -> Option<String> {
        registry::text(HKEY_CURRENT_USER, &self.key(COMMAND), "MUIVerb")
    }

    fn key(&self, below: &str) -> String {
        format!(r"{}\{below}", self.software)
    }

    fn write(&self, exe: &Path, lang: Lang) -> io::Result<()> {
        let (command, sign) = (command_for(exe), format!("\"{}\",0", exe.display()));
        let name = plain(lang, "shell.openwith");
        let label = plain(lang, "shell.command");
        for (key, below, value, text) in [
            (APP, "", "FriendlyAppName", &*name),
            (APP, r"\SupportedTypes", ".csv", ""),
            (APP, r"\shell\open\command", "", &command),
            (COMMAND, "", "MUIVerb", &label),
            (COMMAND, "", "Icon", &sign),
            (COMMAND, "", "NeverDefault", ""), // else it could become the double click on a PC where no program opens CSV files
            (COMMAND, r"\command", "", &command), // the last one: only now Windows shows it
        ] {
            registry::set_text(&self.key(&format!("{key}{below}")), value, text)?;
        }
        Ok(())
    }

    /// Both, also when one of them cannot be removed.
    fn remove(&self) -> io::Result<()> {
        let removed = [COMMAND, APP].map(|key| registry::remove_key(&self.key(key)));
        for key in SHARED {
            registry::remove_empty_key(&self.key(key));
        }
        removed.into_iter().collect()
    }
}

/// The signs that keep a name in its place in a sentence would become a part of it here.
fn plain(lang: Lang, key: &str) -> String {
    unframed(&Words(lang).t(key, &[]))
}

/// Both paths in quotation marks, or a space in one of them breaks it in two.
fn command_for(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

fn program_in(command: &str) -> Option<PathBuf> {
    let (exe, _) = command.strip_prefix('"')?.split_once('"')?;
    Some(exe.into())
}

/// Else the Explorer shows the old menu until the next start of Windows.
pub fn tell_windows() {
    // SAFETY: only two numbers
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

#[cfg(test)]
mod tests {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY, KEY_READ, RegCloseKey, RegOpenKeyExW};
    use windows::core::HSTRING;

    use super::*;

    const TESTS: &str = r"Software\NoMangle tests";
    const EXE: &str = r"C:\Program Files\كشف حساب\nomangle.exe";

    struct Place(MenuEntry);

    impl Place {
        fn new(name: &str) -> Place {
            let software = format!(r"{TESTS}\{name} {}", std::process::id());
            Place(MenuEntry { software })
        }
        fn read(&self, key: &str, name: &str) -> Option<String> {
            registry::text(HKEY_CURRENT_USER, &self.0.key(key), name)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = registry::remove_key(&self.0.software);
            registry::remove_empty_key(TESTS);
        }
    }

    fn is_there(key: &str) -> bool {
        let mut opened = HKEY::default();
        // SAFETY: Windows writes one number, and closes a key that it has just opened, or none
        unsafe {
            let key = HSTRING::from(key);
            let answer = RegOpenKeyExW(HKEY_CURRENT_USER, &key, None, KEY_READ, &mut opened);
            let _ = RegCloseKey(opened);
            answer == ERROR_SUCCESS
        }
    }

    #[test]
    fn the_entry_comes_and_goes_as_a_whole() {
        let place = Place::new("whole");
        let exe = Path::new(EXE);
        place.0.turn_off().unwrap(); // nothing to do is no mistake
        assert!(!place.0.starts(exe));
        place.0.turn_on(exe, Lang::En).unwrap();
        assert!(
            place.0.is_there()
                && place.0.starts(exe)
                && !place.0.starts(Path::new(r"C:\nomangle.exe"))
        );
        let command = format!("\"{EXE}\" \"%1\"");
        for key in [
            r"Classes\SystemFileAssociations\.csv\shell\NoMangle\command",
            r"Classes\Applications\nomangle.exe\shell\open\command",
        ] {
            assert_eq!(place.read(key, "").as_ref(), Some(&command), "{key}");
        }
        assert!(place.read(COMMAND, "NeverDefault").is_some());
        for key in [r"Classes\.csv", "RegisteredApplications"] {
            let key = place.0.key(key);
            assert!(!is_there(&key), "{key} makes Windows ask at a double click");
        }

        place.0.turn_off().unwrap();
        assert!(!place.0.is_there() && !place.0.starts(exe));
        assert!(!is_there(&place.0.key(r"Classes\SystemFileAssociations")));
        assert!(!is_there(&place.0.key(r"Classes\Applications")));
    }

    #[test]
    fn what_others_have_put_beside_our_entry_stays() {
        let place = Place::new("others");
        let command = r"Classes\SystemFileAssociations\.csv\shell\Another\command";
        registry::set_text(&place.0.key(command), "", "another.exe").unwrap();
        registry::set_text(&place.0.key(r"Classes\Applications"), "note", "of them").unwrap();
        place.0.turn_on(Path::new(EXE), Lang::En).unwrap();
        place.0.turn_off().unwrap();
        assert_eq!(place.read(command, "").as_deref(), Some("another.exe"));
        let note = place.read(r"Classes\Applications", "note");
        assert_eq!(note.as_deref(), Some("of them"));
    }

    #[test]
    fn windows_gets_our_words_in_the_language_of_the_person_and_nothing_around_them() {
        let place = Place::new("words");
        for (lang, label) in [
            (Lang::En, "Edit with NoMangle"),
            (Lang::Ar, "تعديل باستخدام NoMangle"),
        ] {
            place.0.turn_on(Path::new(EXE), lang).unwrap();
            assert_eq!(place.read(COMMAND, "MUIVerb").as_deref(), Some(label));
            let name = place.read(APP, "FriendlyAppName");
            assert_eq!(name.as_deref(), Some("NoMangle"));
        }
    }

    #[test]
    fn the_entry_follows_a_program_that_was_moved_and_a_new_language() {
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
        place.0.follow(&here, Stands::Downloads, Lang::Ar).unwrap();
        assert_eq!(place.0.label(), Some(plain(Lang::Ar, "shell.command")));
        let newer = Path::new(r"C:\another folder\nomangle.exe");
        assert!(
            !follows(newer, Stands::Downloads),
            "the old one stands in a better place"
        );
        assert!(follows(newer, Stands::Firm));
    }
}
