//! Windows knows which program belongs to which kind of files. Whether we ask it in the right way shows only with a program that is new on this PC: a name
//! that somebody has asked for before, Windows gives in every way.
#![cfg(windows)]

use std::path::PathBuf;
use std::{env, fs};

use nomangle_app::registry;
use nomangle_app::shell::program_for;
use nomangle_flow::texts::Words;
use nomangle_flow::world::Lang;

/// A kind of files that nobody else on this PC has, with its program.
struct Kind {
    extension: String,
    name: String,
    folder: PathBuf,
}

impl Kind {
    fn new() -> Kind {
        let id = std::process::id();
        let folder = env::temp_dir().join(format!("nomangle known program {id}"));
        fs::create_dir_all(&folder).unwrap();
        Kind {
            extension: format!(".nomangle-test-{id}"),
            name: format!("NoMangle.test.{id}"),
            folder,
        }
    }

    fn opens_with_a_copy_of(&self, exe: &str) {
        let program = self.folder.join("ledger.exe");
        fs::copy(exe, &program).unwrap();
        let command = format!("\"{}\" \"%1\"", program.display());
        for (key, value) in [
            (self.extension.clone(), &self.name),
            (format!(r"{}\shell\open\command", self.name), &command),
        ] {
            registry::set_text(&format!(r"Software\Classes\{key}"), "", value).unwrap();
        }
    }
}

impl Drop for Kind {
    fn drop(&mut self) {
        for key in [&self.extension, &self.name] {
            let _ = registry::remove_key(&format!(r"Software\Classes\{key}"));
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_program_that_is_new_on_this_pc_is_known_by_its_name() {
    let kind = Kind::new();
    kind.opens_with_a_copy_of(env!("CARGO_BIN_EXE_nomangle"));
    let name = Words(Lang::En).t("app.name", &[]);
    assert_eq!(program_for(&kind.extension), Some(name));
    assert_eq!(program_for(".nobody-opens-this"), None);
}
