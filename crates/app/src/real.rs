//! The PC as it is. The flow asks, and Windows answers.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use nomangle_core::{Alphabet, Disk, Region};
use nomangle_flow::home::Home;
use nomangle_flow::world::{Held, Lang, Moment, Stamp, Stands, Trouble, World};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;

use crate::claim::Claims;
use crate::files::{self, resolved};
use crate::menu_entry::MenuEntry;
use crate::store::Wishes;
use crate::trouble::{INTERNAL_ERROR, Loss, is_in_the_way, loss_in, patiently, trouble_of};
use crate::watch::{Content, owner_files};
use crate::{region, registry, shell};

pub struct Real {
    home: PathBuf,
    pub claims: Claims,
    /// What the session has read or written last, for each workbook.
    known: RefCell<HashMap<PathBuf, Content>>,
}

impl Real {
    /// `window`: the one that a second start for the same CSV looks for. `None` in a terminal.
    pub fn new(home: PathBuf, window: Option<HWND>) -> Real {
        Real {
            claims: Claims::new(&home, window),
            home,
            known: RefCell::default(),
        }
    }

    /// For what stays in Windows. `--lang` is not asked, because it counts for one start only.
    pub fn chosen_language(&self) -> Lang {
        let chosen = Home(self).settings().language;
        chosen.unwrap_or_else(|| self.language())
    }

    /// What the session knows of this workbook. When the person saves while the session still compares, the file is another one already.
    pub fn known(&self, workbook: &Path) -> Option<Content> {
        self.known.borrow().get(workbook).copied()
    }

    fn remember(&self, path: &Path, data: &[u8]) {
        if path.to_string_lossy().contains(".xlsx") {
            let content = Content::of(data);
            self.known.borrow_mut().insert(path.into(), content);
        }
    }

    fn renamed(&self, from: &Path, to: &Path) {
        let mut known = self.known.borrow_mut();
        match known.remove(from) {
            Some(content) => known.insert(to.into(), content),
            None => known.remove(to),
        };
    }
}

/// `NOMANGLE_HOME`, else a folder that the person sees beside "Documents". `None`: Windows knows no folder for this person.
pub fn home() -> Option<PathBuf> {
    let wish = std::env::var_os("NOMANGLE_HOME").filter(|path| !path.is_empty());
    let home = match wish {
        Some(path) => path.into(),
        None => std::env::home_dir()?.join("NoMangle"),
    };
    std::path::absolute(home).ok()
}

impl Disk for Real {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let data = files::read(path)?;
        self.remember(path, &data);
        Ok(data)
    }

    fn new_file(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        files::new_file(path, data)?;
        if is_beside_a_csv(path) && self.stands() == Stands::Store && files::is_kept_private(path) {
            // everybody else would still see the old CSV, and we would say that it is written
            files::remove(path)?;
            return Err(Loss::Private.into());
        }
        self.remember(path, data);
        Ok(())
    }

    fn swap(&self, new: &Path, csv: &Path, old: &Path) -> io::Result<()> {
        files::swap(new, csv, old)
    }

    fn place(&self, temp: &Path, path: &Path) -> io::Result<()> {
        files::place(temp, path)?;
        self.renamed(temp, path);
        Ok(())
    }

    fn over(&self, temp: &Path, path: &Path) -> io::Result<()> {
        files::over(temp, path)?;
        self.renamed(temp, path);
        Ok(())
    }

    /// While Excel saves, its workbook is gone for a moment. The owner file beside it says that somebody has it.
    fn there(&self, path: &Path) -> bool {
        const MOMENTS: u32 = 10;
        let comes_back = |_| {
            sleep(Duration::from_millis(100));
            files::there(path)
        };
        files::there(path) || (has_owner_file(path) && (0..MOMENTS).any(comes_back))
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        files::remove(path)?;
        self.known.borrow_mut().remove(path);
        Ok(())
    }
}

impl World for Real {
    fn home(&self) -> PathBuf {
        self.home.clone()
    }
    fn now(&self) -> Moment {
        region::now()
    }
    fn language(&self) -> Lang {
        region::language()
    }
    fn region(&self) -> Region {
        region::region()
    }
    fn system_alphabet(&self) -> Option<Alphabet> {
        region::system_alphabet()
    }

    fn trouble(&self, error: &io::Error, path: &Path) -> Trouble {
        match loss_in(error) {
            Some(Loss::OwnRights) => return Trouble::OwnRights,
            Some(Loss::SecondName) => return Trouble::SecondName,
            Some(Loss::Private) => return Trouble::Private,
            None => {}
        }
        match trouble_of(error.raw_os_error().unwrap_or(INTERNAL_ERROR)) {
            Trouble::Gone if !is_drive_there(path) => Trouble::Network,
            // Windows says "not found" for a new file that it did not allow
            Trouble::Gone if is_only_for_a_moment(path) && is_guarded(path) => Trouble::Protected,
            Trouble::NoRight if files::is_write_protected(path) => Trouble::ReadOnly,
            Trouble::NoRight if is_guarded(path) => Trouble::Protected,
            trouble => trouble,
        }
    }

    fn same_file(&self, one: &Path, other: &Path) -> bool {
        files::are_the_same(one, other)
    }

    fn stamp(&self, file: &Path) -> io::Result<Stamp> {
        let facts = fs::metadata(file)?;
        Ok(Stamp {
            size: facts.len(),
            changed: region::moment(facts.last_write_time()),
            exact: facts.last_write_time(),
            read_only: facts.permissions().readonly(),
        })
    }

    fn holder(&self, file: &Path) -> Option<String> {
        let mut holders = files::holders(file).ok()?.into_iter();
        let other = holders.find(|holder| holder.process != std::process::id())?;
        Some(other.name)
    }

    fn pass_mark(&self, from: &Path, to: &Path) -> bool {
        files::pass_mark(from, to)
    }

    fn program(&self) -> Option<String> {
        shell::program_for(".xlsx")
    }

    fn held(&self, workbook: &Path) -> Held {
        held(workbook)
    }

    fn claim(&self, csv: &Path) -> bool {
        self.claims.take(csv)
    }
    fn release(&self, csv: &Path) {
        self.claims.give_back(csv);
    }

    /// Below `AppData`, and nowhere else: https://learn.microsoft.com/windows/msix/desktop/flexible-virtualization
    fn is_private(&self, folder: &Path) -> bool {
        self.stands() == Stands::Store && shell::is_below_app_data(folder)
    }

    fn make_folder(&self, folder: &Path) -> io::Result<()> {
        fs::create_dir_all(folder)
    }

    fn names(&self, folder: &Path) -> io::Result<Vec<String>> {
        let name = |entry: io::Result<fs::DirEntry>| {
            entry.map(|entry| entry.file_name().to_string_lossy().into_owned())
        };
        fs::read_dir(folder)?.map(name).collect()
    }

    fn remove_folder(&self, folder: &Path) -> io::Result<()> {
        if folder == self.home {
            // Whatever else the person has put there stays: Windows removes only an empty folder like this
            return patiently(is_in_the_way, || fs::remove_dir(folder));
        }
        let is_ours = folder.starts_with(&self.home)
            && !folder.components().any(|part| part == Component::ParentDir);
        if !is_ours {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        patiently(is_in_the_way, || fs::remove_dir_all(folder))
    }

    fn size_of(&self, folder: &Path) -> u64 {
        files::bytes_below(folder)
    }

    fn append(&self, file: &Path, text: &str) -> io::Result<()> {
        // One write: two windows never mix their lines
        let mut log = OpenOptions::new().append(true).create(true).open(file)?;
        log.write_all(text.as_bytes())
    }

    fn exe(&self) -> PathBuf {
        std::env::current_exe().unwrap_or_default()
    }
    fn stands(&self) -> Stands {
        shell::stands(&self.exe())
    }
    fn has_menu_entry(&self) -> bool {
        match self.stands() {
            Stands::Store => Wishes::of_this_person().show_the_entry(),
            _ => MenuEntry::of_this_person().starts(&self.exe()),
        }
    }
    fn has_another_entry(&self) -> bool {
        self.stands() == Stands::Store && MenuEntry::of_this_person().is_there()
    }
    fn set_menu_entry(&self, on: bool) -> io::Result<()> {
        if self.stands() == Stands::Store {
            return Wishes::of_this_person().change_the_entry(on);
        }
        let entry = MenuEntry::of_this_person();
        match on {
            true => entry.turn_on(&self.exe(), self.chosen_language()),
            false => entry.turn_off(),
        }
    }
}

/// Excel puts such a file beside its workbook as long as it has it open. After a crash it stays.
pub fn has_owner_file(workbook: &Path) -> bool {
    owner_files(workbook).iter().any(|file| files::there(file))
}

/// Does another program than this one work with the workbook? Then it has the file open, and its owner file lies beside it. For a moment only one of the two
/// can be true: nobody has the file in the middle of a save, and a virus scanner, the search of Windows or a cloud folder has it too, above all when it is
/// new. So that has to last before it counts, or we would miss that Excel is open, or wait for the end of a program that was never there.
pub fn held(workbook: &Path) -> Held {
    const MORE_LOOKS: u32 = 4;
    let look = || (is_open_elsewhere(workbook).ok(), has_owner_file(workbook));
    let (mut is_open, mut has_owner) = look();
    for _ in 0..MORE_LOOKS {
        if is_open == Some(has_owner) {
            break;
        }
        sleep(Duration::from_millis(200));
        (is_open, has_owner) = look();
    }
    match is_open {
        Some(true) => Held::Yes,
        // The program is gone and has left its owner file. Only for a file on a server this can be wrong: nobody tells us who has it there
        Some(false) if !has_owner || !files::is_on_a_server(workbook) => Held::No,
        _ => Held::Unknown,
    }
}

/// This program itself does not count, because the watcher reads the workbook too.
fn is_open_elsewhere(file: &Path) -> io::Result<bool> {
    let processes = files::processes_with(file)?;
    Ok(processes.iter().any(|one| *one != std::process::id()))
}

/// A file can be missing because everything around it is: the stick was pulled out, or the network is gone.
fn is_drive_there(path: &Path) -> bool {
    let full = resolved(path).unwrap_or_else(|_| path.into());
    let drive = full.ancestors().last().unwrap_or(&full);
    match fs::metadata(drive) {
        Ok(_) => true,
        Err(error) => {
            trouble_of(error.raw_os_error().unwrap_or(INTERNAL_ERROR)) == Trouble::NoRight
        }
    }
}

/// The name that a new CSV has until it takes its place: `desk.rs` of the engine and the second file of `home.rs`.
fn is_beside_a_csv(path: &Path) -> bool {
    path.to_string_lossy().ends_with(".nomangle.tmp")
}

/// The names beside a CSV and in our own folder that a file has until it is complete.
fn is_only_for_a_moment(path: &Path) -> bool {
    path.extension().is_some_and(|end| end == "tmp")
}

/// Did "Controlled folder access" of Windows say no? It is switched on, and what this person may do here would be enough.
fn is_guarded(path: &Path) -> bool {
    const PLACES: [&str; 2] = [
        r"SOFTWARE\Policies\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access",
        r"SOFTWARE\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access",
    ];
    const BLOCKS: u32 = 1; // 2 only writes a list of what it would have done
    let is_on = |key| {
        registry::number(HKEY_LOCAL_MACHINE, key, "EnableControlledFolderAccess") == Some(BLOCKS)
    };
    let may_read = || !files::there(path) || fs::File::open(path).is_ok();
    PLACES.into_iter().any(is_on)
        && may_read()
        && path.parent().is_some_and(files::may_make_files_in)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Editor, Folder};

    fn real(home: &Path) -> Real {
        Real::new(home.into(), None)
    }

    #[track_caller]
    fn why<T: std::fmt::Debug>(real: &Real, answer: io::Result<T>, path: &Path) -> Trouble {
        real.trouble(&answer.expect_err("Windows allowed it"), path)
    }

    #[test]
    fn every_mistake_has_its_reason() {
        let folder = Folder::new("reasons");
        let real = real(&folder.0);
        let csv = folder.0.join("list.csv");
        assert_eq!(why(&real, real.read(&csv), &csv), Trouble::Gone);
        assert_eq!(why(&real, real.stamp(&csv), &csv), Trouble::Gone);
        let nowhere = folder.0.join("nowhere");
        assert_eq!(why(&real, real.names(&nowhere), &nowhere), Trouble::Gone);
        assert_eq!(
            why(&real, real.remove_folder(&nowhere), &nowhere),
            Trouble::Gone
        );
        let letter = ('E'..='Z').find(|letter| !Path::new(&format!(r"{letter}:\")).exists());
        let unplugged = PathBuf::from(format!(r"{}:\lists\list.csv", letter.unwrap()));
        assert_eq!(
            why(&real, real.read(&unplugged), &unplugged),
            Trouble::Network
        );

        fs::write(&csv, "a").unwrap();
        let (new, old) = (folder.0.join("new.tmp"), folder.0.join("old.tmp"));
        fs::write(&new, "b").unwrap();
        let mut rights = fs::metadata(&csv).unwrap().permissions();
        rights.set_readonly(true);
        fs::set_permissions(&csv, rights).unwrap();
        assert!(real.stamp(&csv).unwrap().read_only);
        assert_eq!(
            why(&real, real.swap(&new, &csv, &old), &csv),
            Trouble::ReadOnly
        );

        let elsewhere = folder.0.join("second name.csv");
        fs::hard_link(&new, &elsewhere).unwrap();
        assert_eq!(
            why(&real, real.swap(&csv, &new, &old), &new),
            Trouble::SecondName
        );
        let editor = Editor::open(&elsewhere);
        assert_eq!(
            why(&real, real.over(&csv, &elsewhere), &elsewhere),
            Trouble::InUse
        );
        let name = real.holder(&elsewhere).unwrap();
        assert!(name.contains("PowerShell"), "{name}");
        drop(editor);
        assert_eq!(real.holder(&elsewhere), None);
    }

    #[test]
    fn a_stamp_says_when_and_how_long() {
        let folder = Folder::new("stamp");
        let real = real(&folder.0);
        let file = folder.0.join("log.txt");
        let before = real.now();
        real.append(&file, "one\r\n").unwrap();
        real.append(&file, "two\r\n").unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"one\r\ntwo\r\n");
        let stamp = real.stamp(&file).unwrap();
        assert_eq!((stamp.size, stamp.read_only), (10, false));
        let texts = [before, stamp.changed, real.now()].map(|moment| moment.to_string());
        assert!(texts.is_sorted(), "{texts:?}");
        real.append(&file, "three\r\n").unwrap();
        assert_ne!(real.stamp(&file).unwrap(), stamp);
    }

    #[test]
    fn only_what_is_ours_is_ever_removed() {
        let folder = Folder::new("remove");
        let home = folder.0.join("NoMangle");
        let real = real(&home);
        let (ours, inner) = (
            home.join("list.csv"),
            home.join("list.csv").join("versions"),
        );
        real.make_folder(&inner).unwrap();
        real.make_folder(&inner).unwrap();
        fs::write(inner.join("one"), "1").unwrap();
        fs::write(folder.0.join("foreign.txt"), "2").unwrap();
        assert_eq!(real.size_of(&home), 1);
        for wrong in [
            folder.0.clone(),
            home.join("..").join("foreign.txt"),
            home.clone(),
        ] {
            assert!(real.remove_folder(&wrong).is_err(), "{}", wrong.display());
        }
        assert_eq!(real.size_of(&folder.0), 2);
        assert_eq!(real.names(&home).unwrap(), ["list.csv"]);
        real.remove_folder(&ours).unwrap();
        real.remove_folder(&home).unwrap();
        assert!(!files::there(&home));
    }

    #[test]
    fn the_session_knows_what_it_has_read_or_written_last() {
        let folder = Folder::new("known");
        let real = real(&folder.0);
        let (temp, workbook) = (
            folder.0.join("list.csv.xlsx.tmp"),
            folder.0.join("list.csv.xlsx"),
        );
        let is = |text: &str| Some(Content::of(text.as_bytes()));
        assert_eq!(real.known(&workbook), None);
        real.new_file(&temp, b"one").unwrap();
        real.place(&temp, &workbook).unwrap();
        assert_eq!(
            (real.known(&temp), real.known(&workbook)),
            (None, is("one"))
        );
        fs::write(&workbook, "two").unwrap();
        assert_eq!(real.known(&workbook), is("one"), "nobody has read it yet");
        real.read(&workbook).unwrap();
        assert_eq!(real.known(&workbook), is("two"));
        fs::write(&temp, "three").unwrap();
        real.over(&temp, &workbook).unwrap();
        assert_eq!(
            real.known(&workbook),
            None,
            "this one came from somewhere else"
        );
        real.read(&workbook).unwrap();
        assert_eq!(real.known(&workbook), is("three"));
        real.remove(&workbook).unwrap();
        assert_eq!(real.known(&workbook), None);
    }

    #[test]
    fn a_workbook_is_there_also_while_excel_gives_its_name_to_the_new_one() {
        let folder = Folder::new("being saved");
        let real = real(&folder.0);
        let workbook = folder.0.join("list.csv.xlsx");
        let new = folder.0.join("94F7AF00");
        fs::write(&new, "x").unwrap();
        assert!(!real.there(&workbook));
        fs::write(folder.0.join("~$list.csv.xlsx"), "owner").unwrap();
        assert!(!real.there(&workbook), "a crash leaves the owner file");
        std::thread::scope(|scope| {
            scope.spawn(|| {
                sleep(Duration::from_millis(300));
                fs::rename(&new, &workbook).unwrap();
            });
            assert!(real.there(&workbook));
        });
    }

    #[test]
    fn a_workbook_is_held_as_long_as_a_program_has_it() {
        let folder = Folder::new("held");
        let real = real(&folder.0);
        let workbook = folder.0.join("list.csv.xlsx");
        assert_eq!(real.held(&workbook), Held::No);
        fs::write(&workbook, "x").unwrap();
        assert_eq!(real.held(&workbook), Held::No);
        let editor = Editor::open(&workbook);
        assert_eq!(real.held(&workbook), Held::Yes);
        fs::write(folder.0.join("~$list.csv.xlsx"), "owner").unwrap();
        assert_eq!(real.held(&workbook), Held::Yes);
        drop(editor);
        assert_eq!(
            real.held(&workbook),
            Held::No,
            "a crash leaves the owner file"
        );
    }

    #[test]
    fn who_has_a_workbook_only_for_a_moment_does_not_work_with_it() {
        let folder = Folder::new("scanned");
        let workbook = folder.0.join("list.csv.xlsx");
        fs::write(&workbook, "x").unwrap();
        let scanner = Editor::open(&workbook);
        assert!(is_open_elsewhere(&workbook).unwrap());
        std::thread::scope(|scope| {
            scope.spawn(|| {
                sleep(Duration::from_millis(300));
                drop(scanner);
            });
            assert_eq!(held(&workbook), Held::No);
        });
    }
}
