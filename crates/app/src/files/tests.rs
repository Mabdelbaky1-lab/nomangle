//! What a real Windows does, with real files in folders of their own. Two tests need an administrator, because they make a network folder.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use std::os::windows::fs::MetadataExt;

use super::*;
use crate::testing::Folder;
use crate::trouble::{SHARING_VIOLATION, loss_in};

/// The three files of a swap, with the names that the program gives them.
struct Three {
    csv: PathBuf,
    new: PathBuf,
    old: PathBuf,
}

impl Three {
    fn in_folder(folder: &Path) -> Three {
        let name = |name: &str| folder.join(name);
        let files = Three {
            csv: name("list.csv"),
            new: name("list.csv.nomangle.tmp"),
            old: name("list.csv.nomangle-old.tmp"),
        };
        fs::write(&files.csv, "old").unwrap();
        fs::write(&files.new, "new").unwrap();
        files
    }

    fn swap(&self) -> io::Result<()> {
        swap(&self.new, &self.csv, &self.old)
    }

    #[track_caller]
    fn are_swapped(&self) {
        assert_eq!(fs::read(&self.csv).unwrap(), b"new");
        assert_eq!(fs::read(&self.old).unwrap(), b"old");
        assert!(!there(&self.new));
    }

    #[track_caller]
    fn are_untouched(&self) {
        assert_eq!(fs::read(&self.csv).unwrap(), b"old");
        assert_eq!(fs::read(&self.new).unwrap(), b"new");
        assert!(!there(&self.old));
    }
}

const FROM_THE_INTERNET: &str = "[ZoneTransfer]\r\nZoneId=3\r\n";

/// Gives a file what no new file has: the mark of a download, a right of its own, and the attribute "hidden".
fn make_special(csv: &Path) {
    fs::write(mark_of(csv), FROM_THE_INTERNET).unwrap();
    give_a_right_of_its_own(csv);
    run("attrib", &["+h"], csv);
}

fn give_a_right_of_its_own(csv: &Path) {
    let users_may_read = "*S-1-5-32-545:(RX)"; // a number, because the group has another name in every language
    run("icacls", &["/grant", users_may_read], csv);
}

fn run(program: &str, words: &[&str], file: &Path) {
    let mut call = Command::new(program);
    match program {
        "attrib" => call.args(words).arg(file),
        _ => call.arg(file).args(words),
    };
    let answer = call.output().unwrap();
    assert!(answer.status.success(), "{program}: {answer:?}");
}

#[track_caller]
fn number<T: std::fmt::Debug>(answer: io::Result<T>) -> Option<i32> {
    answer.expect_err("Windows allowed it").raw_os_error()
}

#[test]
fn a_swap_keeps_what_the_old_file_had() {
    let folder = Folder::new("swap");
    let files = Three::in_folder(&folder.0);
    make_special(&files.csv);
    let (before, rights) = (
        fs::metadata(&files.csv).unwrap(),
        rights_of(&files.csv).unwrap(),
    );
    files.swap().unwrap();
    files.are_swapped();
    let after = fs::metadata(&files.csv).unwrap();
    assert_eq!(after.created().unwrap(), before.created().unwrap());
    assert_ne!(after.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0, 0);
    assert_eq!(
        fs::read(mark_of(&files.csv)).unwrap(),
        FROM_THE_INTERNET.as_bytes()
    );
    let now = rights_of(&files.csv).unwrap();
    assert!(rights::are_the_same(&rights, &now), "{rights}\n{now}");
}

#[test]
fn a_write_protected_csv_stays_and_the_answer_comes_at_once() {
    let folder = Folder::new("protected");
    let files = Three::in_folder(&folder.0);
    run("attrib", &["+r"], &files.csv);
    let start = Instant::now();
    assert_eq!(number(files.swap()), Some(ACCESS_DENIED));
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "nobody has to wait for this"
    );
    files.are_untouched();
    assert!(is_write_protected(&files.csv));
    run("attrib", &["-r"], &files.csv);
    assert!(!is_write_protected(&files.csv));
}

#[test]
fn a_csv_with_a_second_name_stays() {
    let folder = Folder::new("second name");
    let files = Three::in_folder(&folder.0);
    let second = folder.0.join("the same list.csv");
    fs::hard_link(&files.csv, &second).unwrap();
    assert_eq!(loss_in(&files.swap().unwrap_err()), Some(Loss::SecondName));
    files.are_untouched();
    fs::remove_file(second).unwrap();
    files.swap().unwrap();
    files.are_swapped();
}

/// Opens a file as a program does that lets others read and write, but not rename.
fn hold(file: &Path) -> File {
    let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
    let open = OpenOptions::new().read(true).share_mode(share.0).open(file);
    open.unwrap()
}

#[test]
fn a_program_that_has_the_csv_for_a_moment_is_waited_for() {
    let folder = Folder::new("a moment");
    let files = Three::in_folder(&folder.0);
    let held = hold(&files.csv);
    let start = Instant::now();
    let other = thread::spawn(move || {
        thread::sleep(Duration::from_millis(800));
        drop(held);
    });
    files.swap().unwrap();
    assert!(start.elapsed() >= Duration::from_millis(800));
    files.are_swapped();
    other.join().unwrap();
}

#[test]
fn a_program_that_keeps_the_csv_is_waited_for_three_seconds_and_nothing_is_renamed() {
    let folder = Folder::new("held");
    let files = Three::in_folder(&folder.0);
    let _held = hold(&files.csv);
    let start = Instant::now();
    assert_eq!(number(files.swap()), Some(SHARING_VIOLATION));
    assert!((3..5).contains(&start.elapsed().as_secs()));
    files.are_untouched();
}

#[test]
fn a_program_that_only_reads_and_allows_everything_is_not_in_the_way() {
    let folder = Folder::new("read");
    let files = Three::in_folder(&folder.0);
    let reads = File::open(&files.csv).unwrap();
    files.swap().unwrap();
    files.are_swapped();
    assert_eq!(io::read_to_string(reads).unwrap(), "old");
}

#[test]
fn every_step_works_with_a_path_of_more_than_260_letters() {
    let folder = Folder::new("long");
    let deep = folder
        .0
        .join("قائمة ".repeat(15).trim())
        .join("b".repeat(120))
        .join("c".repeat(60));
    fs::create_dir_all(&deep).unwrap();
    let files = Three::in_folder(&deep);
    assert!(files.csv.as_os_str().len() > 300);
    files.swap().unwrap();
    files.are_swapped();
    remove(&files.old).unwrap();
    new_file(&files.new, b"newer").unwrap();
    over(&files.new, &files.csv).unwrap();
    assert_eq!(read(&files.csv).unwrap(), b"newer");
    place(&files.csv, &files.old).unwrap();
    assert_eq!((there(&files.csv), there(&files.old)), (false, true));
    assert_eq!(resolved(&files.old).unwrap(), files.old);
    let slashes = PathBuf::from(files.old.to_str().unwrap().replace('\\', "/"));
    place(&slashes, &files.csv).unwrap();
    assert!(there(&files.csv));
}

#[test]
fn nothing_is_written_over_except_where_it_is_wanted() {
    let folder = Folder::new("names");
    let files = Three::in_folder(&folder.0);
    let taken = [Some(80), Some(183)]; // "file exists" and "already exists"
    assert!(taken.contains(&number(new_file(&files.csv, b"other"))));
    assert!(taken.contains(&number(place(&files.new, &files.csv))));
    files.are_untouched();
    over(&files.new, &files.csv).unwrap();
    assert_eq!(read(&files.csv).unwrap(), b"new");
    assert_eq!(number(read(&files.new)), Some(FILE_NOT_FOUND));
    assert_eq!(number(remove(&files.new)), Some(FILE_NOT_FOUND));
    assert!(!there(&folder.0.join("nowhere").join("list.csv")));
}

/// The same folder, seen through the network with the right "Change", as offices give it to their people.
struct Share(String);

impl Share {
    /// `None`: this person is no administrator. On the machines of GitHub everybody is one, so there it is a mistake.
    fn of(folder: &Path, name: &str) -> Option<Share> {
        let share = Share(format!("nomangle-{name}-{}", std::process::id()));
        let everybody = "(New-Object Security.Principal.SecurityIdentifier 'S-1-1-0').Translate([Security.Principal.NTAccount]).Value";
        let (name, path) = (&share.0, folder.display());
        let answer = powershell(&format!(
            "New-SmbShare -Name '{name}' -Path '{path}' -ChangeAccess {everybody} -Temporary"
        ));
        if answer.is_err() && std::env::var_os("GITHUB_ACTIONS").is_none() {
            println!("NOT TESTED: a network folder needs an administrator");
            return None;
        }
        answer.unwrap();
        Some(share)
    }

    fn folder(&self) -> PathBuf {
        format!(r"\\localhost\{}", self.0).into()
    }
}

impl Drop for Share {
    fn drop(&mut self) {
        let _ = powershell(&format!("Remove-SmbShare -Name '{}' -Force", self.0));
    }
}

fn powershell(line: &str) -> Result<(), String> {
    let line = format!("$ErrorActionPreference = 'Stop'; {line}");
    let call = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &line])
        .output()
        .unwrap();
    let told = String::from_utf8_lossy(&call.stderr).into_owned();
    call.status.success().then_some(()).ok_or(told)
}

#[test]
fn in_a_network_folder_a_csv_with_the_rights_of_its_folder_is_swapped() {
    let folder = Folder::new("network");
    let Some(share) = Share::of(&folder.0, "equal") else {
        return;
    };
    let files = Three::in_folder(&share.folder());
    assert!(is_on_a_server(&files.csv));
    assert!(!is_on_a_server(&folder.0.join("list.csv")));
    fs::write(mark_of(&files.csv), FROM_THE_INTERNET).unwrap();
    run("attrib", &["+h"], &files.csv);
    let first_try = replace(&files.new, &files.csv, &files.old, REPLACE_FILE_FLAGS(0));
    assert_eq!(
        number(first_try),
        Some(ACCESS_DENIED),
        "else this test proves nothing"
    );
    let start = Instant::now();
    files.swap().unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(2),
        "the way around must not wait first"
    );
    files.are_swapped();
    assert_eq!(
        fs::read(mark_of(&files.csv)).unwrap(),
        FROM_THE_INTERNET.as_bytes()
    );
    let after = fs::metadata(&files.csv).unwrap();
    assert_ne!(after.file_attributes() & FILE_ATTRIBUTE_HIDDEN.0, 0);
}

#[test]
fn in_a_network_folder_a_csv_with_rights_of_its_own_stays() {
    let folder = Folder::new("network own");
    let Some(share) = Share::of(&folder.0, "own") else {
        return;
    };
    let files = Three::in_folder(&share.folder());
    give_a_right_of_its_own(&folder.0.join("list.csv"));
    assert_eq!(loss_in(&files.swap().unwrap_err()), Some(Loss::OwnRights));
    files.are_untouched();
}

#[test]
fn a_file_is_the_same_under_every_path_that_leads_to_it() {
    let folder = Folder::new("paths");
    let csv = folder.0.join("Orders.csv");
    fs::write(&csv, "a").unwrap();
    let other = folder.0.join("other.csv");
    fs::write(&other, "a").unwrap();
    let link = folder.0.join("link");
    junction(&link, &folder.0);
    let shouted = PathBuf::from(csv.to_str().unwrap().to_uppercase());
    let detour = folder.0.join("nowhere").join("..").join("orders.csv");
    for same in [&shouted, &link.join("orders.CSV"), &detour] {
        assert!(are_the_same(&csv, same), "{}", same.display());
        assert_eq!(resolved(same).unwrap(), csv);
    }
    assert!(!are_the_same(&csv, &other));
    fs::remove_file(&csv).unwrap();
    assert!(
        are_the_same(&csv, &shouted),
        "not there: the letters decide"
    );
    assert_eq!(
        resolved(&link.join("Orders.csv")).unwrap(),
        csv,
        "its folder is there"
    );
    assert!(!are_the_same(&csv, &other));
}

/// A second way to a folder, as OneDrive and many offices have it.
fn junction(link: &Path, folder: &Path) {
    let call = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(link)
        .arg(folder)
        .output();
    assert!(call.unwrap().status.success());
}

#[test]
fn a_mark_is_passed_on_and_never_taken_away() {
    let folder = Folder::new("mark");
    let (csv, workbook) = (folder.0.join("list.csv"), folder.0.join("list.csv.xlsx"));
    for file in [&csv, &workbook] {
        fs::write(file, "x").unwrap();
    }
    assert!(!pass_mark(&csv, &workbook));
    assert!(!there(&mark_of(&workbook)));
    fs::write(mark_of(&csv), FROM_THE_INTERNET).unwrap();
    assert!(pass_mark(&csv, &workbook));
    assert_eq!(
        fs::read(mark_of(&workbook)).unwrap(),
        FROM_THE_INTERNET.as_bytes()
    );
    fs::remove_file(mark_of(&csv)).unwrap();
    assert!(!pass_mark(&csv, &workbook));
    assert!(there(&mark_of(&workbook)));
}

#[test]
fn windows_says_who_has_a_file_open() {
    let folder = Folder::new("holders");
    let csv = folder.0.join("list.csv");
    fs::write(&csv, "a").unwrap();
    assert_eq!(holders(&csv).unwrap(), []);
    let held = File::open(&csv).unwrap();
    let found = holders(&csv).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].process, std::process::id());
    assert!(!found[0].name.is_empty());
    drop(held);
    assert_eq!(holders(&csv).unwrap(), []);
}

#[test]
fn windows_says_which_processes_have_a_file_open() {
    let folder = Folder::new("processes");
    let long = folder
        .0
        .join("many letters ".repeat(9).trim())
        .join("and more ".repeat(12).trim());
    fs::create_dir_all(&long).unwrap();
    for folder in [&folder.0, &long] {
        let workbook = folder.join("list.csv.xlsx");
        let processes = || processes_with(&workbook).unwrap();
        assert!(processes().is_empty(), "there is no such file");
        fs::write(&workbook, "a").unwrap();
        assert!(processes().is_empty());
        let held = File::open(&workbook).unwrap();
        assert_eq!(processes(), [std::process::id()]);
        drop(held);
        assert!(processes().is_empty());
    }
}

/// An error at this moment is a message that frightens the person in the middle of a save.
#[test]
fn a_program_that_opens_its_workbook_does_not_notice_the_question() {
    let folder = Folder::new("unnoticed");
    let workbook = folder.0.join("list.csv.xlsx");
    fs::write(&workbook, "a").unwrap();
    let is_over = AtomicBool::new(false);
    let as_excel_does = || {
        OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ.0)
            .open(&workbook)
    };
    thread::scope(|scope| {
        scope.spawn(|| {
            while !is_over.load(Ordering::Relaxed) {
                processes_with(&workbook).unwrap();
            }
        });
        let errors = (0..50_000).filter(|_| as_excel_does().is_err()).count();
        is_over.store(true, Ordering::Relaxed);
        assert_eq!(errors, 0);
    });
}

#[test]
fn everything_below_a_folder_is_counted() {
    let folder = Folder::new("bytes");
    fs::create_dir_all(folder.0.join("a").join("b")).unwrap();
    fs::write(folder.0.join("one"), [0; 7]).unwrap();
    fs::write(folder.0.join("a").join("b").join("two"), [0; 30]).unwrap();
    assert_eq!(bytes_below(&folder.0), 37);
    assert_eq!(bytes_below(&folder.0.join("nowhere")), 0);
}

/// Only a package gets a place of its own below `AppData`, and this test is none. What a package sees is tried by `tests/windows/store.py`.
#[test]
fn an_ordinary_new_file_is_seen_by_everybody() {
    let folder = Folder::new("private");
    let csv = folder.0.join("list.csv.nomangle.tmp");
    fs::write(&csv, "a").unwrap();
    assert!(!is_kept_private(&csv));
    let moved =
        r"C:\Users\Sara\AppData\Local\Packages\NoMangle.Test_1a2b\LocalCache\Local\Shop\list.csv";
    assert!(is_the_place_of_a_package(Path::new(moved)));
    for path in [
        r"C:\Users\Sara\AppData\Local\Shop\list.csv",
        r"C:\Packages\list.csv",
    ] {
        assert!(!is_the_place_of_a_package(Path::new(path)), "{path}");
    }
}
