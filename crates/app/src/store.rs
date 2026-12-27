//! The program from the Microsoft Store. Windows installs it, keeps its place, and shows its entry in the right-click menu: it asks the library in
//! `crates/menu` what stands there.
//!
//! What such a program writes below `HKEY_CURRENT_USER` is seen only by the programs of the same package, and Windows deletes it together with the package.
//! So the wishes for the entry stand there: the program writes them, the library reads them, and nothing stays behind on the PC.

use std::io;

use nomangle_flow::texts::{Words, unframed};
use nomangle_flow::world::Lang;
use windows::Win32::Foundation::APPMODEL_ERROR_NO_PACKAGE;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

use crate::{region, registry};

/// Has Windows installed this program as a package? Only from the Store it is one.
pub fn is_installed_from_there() -> bool {
    let mut letters = 0;
    // SAFETY: without room for the name Windows only says how long it is
    unsafe { GetCurrentPackageFullName(&mut letters, None) != APPMODEL_ERROR_NO_PACKAGE }
}

/// What the person wants to see in the right-click menu. Nothing is written as long as nobody has said anything: then the entry is there, in the language of
/// Windows.
pub struct Wishes {
    key: String,
}

const ENTRY: &str = "Entry";
const HIDDEN: &str = "hidden";
const SHOWN: &str = "shown";
const STARTED: &str = "Started";
const LANGUAGE: &str = "Language";
const ARABIC: &str = "ar";
const ENGLISH: &str = "en";

impl Wishes {
    pub fn of_this_person() -> Wishes {
        Wishes {
            key: r"Software\NoMangle".into(),
        }
    }

    /// True only once after the installation: the Explorer knows its menus from before and has to look again.
    pub fn is_first_start(&self) -> bool {
        let is_first = self.read(STARTED).is_none();
        is_first && registry::set_text(&self.key, STARTED, "yes").is_ok()
    }

    pub fn show_the_entry(&self) -> bool {
        self.read(ENTRY).is_none_or(|wish| wish != HIDDEN)
    }

    pub fn change_the_entry(&self, on: bool) -> io::Result<()> {
        let wish = if on { SHOWN } else { HIDDEN };
        registry::set_text(&self.key, ENTRY, wish)
    }

    /// The person can have chosen another language than the one of Windows. The entry speaks the same.
    pub fn keep_language(&self, lang: Lang) -> io::Result<()> {
        if self.language() == lang {
            return Ok(());
        }
        let name = match lang {
            Lang::Ar => ARABIC,
            Lang::En => ENGLISH,
        };
        registry::set_text(&self.key, LANGUAGE, name)
    }

    /// "Edit with NoMangle"
    pub fn command(&self) -> String {
        unframed(&Words(self.language()).t("shell.command", &[]))
    }

    fn language(&self) -> Lang {
        match self.read(LANGUAGE).as_deref() {
            Some(ARABIC) => Lang::Ar,
            Some(ENGLISH) => Lang::En,
            _ => region::language(),
        }
    }

    fn read(&self, name: &str) -> Option<String> {
        registry::text(HKEY_CURRENT_USER, &self.key, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A place of its own, so that the test never touches the wishes of the person who runs it.
    struct Place(Wishes);

    impl Place {
        fn new(name: &str) -> Place {
            let key = format!(r"Software\NoMangle test {name} {}", std::process::id());
            Place(Wishes { key })
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = registry::remove_key(&self.0.key);
        }
    }

    #[test]
    fn this_test_is_no_package() {
        assert!(!is_installed_from_there());
    }

    #[test]
    fn the_entry_is_there_until_somebody_does_not_want_it() {
        let place = Place::new("entry");
        assert!(place.0.show_the_entry());
        place.0.change_the_entry(false).unwrap();
        assert!(!place.0.show_the_entry());
        place.0.change_the_entry(true).unwrap();
        assert!(place.0.show_the_entry());
    }

    #[test]
    fn only_the_first_start_is_the_first_one() {
        let place = Place::new("first");
        assert!(place.0.is_first_start());
        assert!(!place.0.is_first_start());
    }

    #[test]
    fn the_entry_speaks_the_language_of_the_person() {
        let place = Place::new("language");
        for (lang, command) in [
            (Lang::Ar, "تعديل باستخدام NoMangle"),
            (Lang::En, "Edit with NoMangle"),
        ] {
            place.0.keep_language(lang).unwrap();
            assert_eq!(place.0.command(), command);
        }
    }
}
