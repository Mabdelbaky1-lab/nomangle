//! File 13: writing breaks off at every step on the disk. The CSV is always the complete old file,
//! the complete new one, or what another program wrote, and that one is never lost.

mod common;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use nomangle_core::{Desk, Disk, State, Stop};
use serde_json::{Value, json};

type Files = BTreeMap<PathBuf, Vec<u8>>;
/// A step, and for the how many-th time.
type Moment = (String, usize);

const CSV: &str = "orders.csv";
const NEW: &str = "orders.csv.nomangle.tmp";
const OLD: &str = "orders.csv.nomangle-old.tmp";
const FOLDER: &str = "desk";
const STATE: &str = "desk/state.json";
const BEFORE: &[u8] = b"no,price\r\n1,2.50\r\n";
const AFTER: &[u8] = b"no,price\r\n1,3.00\r\n";
const OTHER: &[u8] = b"other";

/// How a step can end. `Before`, `Half` and `After`: the power is gone, or somebody ended the program.
#[derive(Clone, Copy, PartialEq, Debug)]
enum How {
    Before,
    Half,
    After,
    Error,
    /// The worst end of a swap (error 1177 of `ReplaceFileW`): the CSV has got its second name, and
    /// no file has the first one.
    Lost,
    /// The same, and then the power is gone too.
    Gone,
    /// The same, and somebody has removed the file with the second name.
    Vanished,
    /// Another program writes right behind us.
    Other,
    /// It is done, but we hear of an error. Not in file 13.
    DoneAnyway,
}

use How::*;

const AT_ANY_STEP: [How; 4] = [Before, Half, After, Error];
const ALL: [How; 8] = [Before, Half, After, Error, Lost, Gone, Vanished, Other];

/// Files in memory. One step ends as it should not. Once the power is gone, nothing happens any more.
struct TestDisk {
    files: RefCell<Files>,
    at: usize,
    how: How,
    /// From this moment on, this step fails every time.
    stuck: Option<Moment>,
    /// Another program writes the CSV right before this moment.
    comes: RefCell<Option<Moment>>,
    steps: RefCell<Vec<String>>,
    dead: Cell<bool>,
}

fn failed<T>(kind: io::ErrorKind) -> io::Result<T> {
    Err(kind.into())
}

impl TestDisk {
    fn broken(files: Files, at: usize, how: How) -> TestDisk {
        TestDisk {
            files: RefCell::new(files),
            at,
            how,
            stuck: None,
            comes: RefCell::default(),
            steps: RefCell::default(),
            dead: Cell::new(false),
        }
    }
    fn good(files: Files) -> TestDisk {
        TestDisk::broken(files, 0, Before)
    }
    fn stuck(self, step: &str, from: usize) -> TestDisk {
        let stuck = Some((step.into(), from));
        TestDisk { stuck, ..self }
    }
    fn files(&self) -> Files {
        self.files.borrow().clone()
    }
    fn csv(&self) -> &'static str {
        word(self.files.borrow().get(Path::new(CSV)))
    }

    /// One step. `half` and `lost`: what is left when it breaks off in the middle.
    fn step<T>(
        &self,
        name: &str,
        path: &Path,
        half: impl FnOnce(&mut Files),
        lost: impl FnOnce(&mut Files),
        work: impl FnOnce(&mut Files) -> io::Result<T>,
    ) -> io::Result<T> {
        if self.dead.get() {
            return failed(io::ErrorKind::NotConnected);
        }
        let step = format!("{name} {}", path.file_name().unwrap().display());
        let mut steps = self.steps.borrow_mut();
        steps.push(step.clone());
        let times = steps.iter().filter(|one| **one == step).count();
        let mut files = self.files.borrow_mut();
        let now = (step, times);
        if self.comes.borrow().as_ref() == Some(&now) {
            files.insert(CSV.into(), OTHER.into());
            self.comes.take();
        }
        if (self.stuck.as_ref()).is_some_and(|(step, from)| *step == now.0 && times >= *from) {
            return failed(io::ErrorKind::PermissionDenied);
        }
        if steps.len() != self.at {
            return work(&mut files);
        }
        self.dead
            .set(matches!(self.how, Before | Half | After | Gone));
        match self.how {
            Before | Error => {}
            Half => half(&mut files),
            Lost | Gone | Vanished => lost(&mut files),
            After | DoneAnyway => drop(work(&mut files)),
            Other => {
                let done = work(&mut files);
                files.insert(path.into(), OTHER.into());
                return done;
            }
        }
        failed(io::ErrorKind::PermissionDenied)
    }
}

fn nothing(_: &mut Files) {}

fn is_free(files: &Files, path: &Path) -> io::Result<()> {
    match files.contains_key(path) {
        true => failed(io::ErrorKind::AlreadyExists),
        false => Ok(()),
    }
}

fn rename(files: &mut Files, from: &Path, to: &Path) -> io::Result<()> {
    let data = files.remove(from).ok_or(io::ErrorKind::NotFound)?;
    files.insert(to.into(), data);
    Ok(())
}

impl Disk for TestDisk {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        if !self.there(path) {
            return failed(io::ErrorKind::NotFound);
        }
        self.step("read", path, nothing, nothing, |files| {
            Ok(files[path].clone())
        })
    }
    fn new_file(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        let write = |files: &mut Files, data: &[u8]| {
            is_free(files, path)?;
            files.insert(path.into(), data.into());
            Ok(())
        };
        let half = |files: &mut Files| write(files, &data[..data.len() / 2]).unwrap();
        self.step("new", path, half, nothing, |files| write(files, data))
    }
    fn swap(&self, new: &Path, csv: &Path, old: &Path) -> io::Result<()> {
        let lost = |files: &mut Files| {
            rename(files, csv, old).unwrap();
            if self.how == Vanished {
                files.remove(old);
            }
        };
        self.step("swap", csv, nothing, lost, |files| {
            is_free(files, old)?;
            rename(files, csv, old)?;
            rename(files, new, csv)
        })
    }
    fn place(&self, temp: &Path, path: &Path) -> io::Result<()> {
        self.step("place", path, nothing, nothing, |files| {
            is_free(files, path)?;
            rename(files, temp, path)
        })
    }
    fn over(&self, temp: &Path, path: &Path) -> io::Result<()> {
        self.step("over", path, nothing, nothing, |files| {
            rename(files, temp, path)
        })
    }
    fn there(&self, path: &Path) -> bool {
        !self.dead.get() && self.files.borrow().contains_key(path)
    }
    fn remove(&self, path: &Path) -> io::Result<()> {
        if !self.there(path) {
            return failed(io::ErrorKind::NotFound);
        }
        self.step("remove", path, nothing, nothing, |files| {
            files.remove(path);
            Ok(())
        })
    }
}

fn word(data: Option<&Vec<u8>>) -> &'static str {
    match data.map(Vec::as_slice) {
        None => "gone",
        Some(BEFORE) => "old",
        Some(AFTER) => "new",
        Some(OTHER) => "something else",
        Some(_) => "half",
    }
}

fn load(disk: &TestDisk) -> Result<Option<Desk<&TestDisk>>, Stop> {
    Desk::load(disk, Path::new(FOLDER), Path::new(CSV))
}

fn loaded(disk: &TestDisk) -> Desk<&TestDisk> {
    load(disk).unwrap().expect("state.json is there")
}

fn open<'a>(disk: &'a TestDisk, csv: &[u8]) -> Result<Desk<&'a TestDisk>, Stop> {
    Desk::open(disk, Path::new(FOLDER), Path::new(CSV), csv)
}

/// The window is still open, and what it knows is still there.
fn same_window(disk: &TestDisk, state: State) -> Desk<&TestDisk> {
    Desk {
        disk,
        folder: FOLDER.into(),
        csv: CSV.into(),
        state,
    }
}

/// The files right after a person has opened the CSV.
fn opened() -> Files {
    let disk = TestDisk::good([(CSV.into(), BEFORE.to_vec())].into());
    open(&disk, BEFORE).unwrap();
    disk.files()
}

/// The same, and with something else beside the CSV.
fn opened_with(name: &str, data: &[u8]) -> Files {
    let mut files = opened();
    files.insert(name.into(), data.into());
    files
}

fn state(files: &Files) -> State {
    serde_json::from_slice(&files[Path::new(STATE)]).unwrap()
}

/// Is this in one of the backups that the state knows? Each of them has to be there.
fn is_kept(files: &Files, data: &[u8]) -> bool {
    copies(files, data) > 0
}

fn copies(files: &Files, data: &[u8]) -> usize {
    let backups = state(files).backups.into_iter();
    let backups = backups.map(|backup| &files[&Path::new(FOLDER).join(backup.file)]);
    backups.filter(|backup| *backup == data).count()
}

/// Nothing of ours lies beside the CSV, and nothing half anywhere.
fn is_tidy(files: &Files) -> bool {
    let mut names = files.keys().map(|name| name.to_str().unwrap());
    !names.any(|name| name.ends_with(".tmp"))
}

fn is_possible(step: &str, how: How) -> bool {
    match how {
        Half => step.starts_with("new "),
        Lost | Gone | Vanished | Other => step == "swap orders.csv",
        _ => true,
    }
}

/// The next start breaks off too, at every step and in every way. The one after that finds a
/// complete file. `came`: another program wrote.
fn next_start(files: &Files, came: bool, case: &Value) {
    for at in 1.. {
        for how in AT_ANY_STEP {
            let case = format!("{case} {at} {how:?}");
            let disk = TestDisk::broken(files.clone(), at, how);
            let _ = load(&disk);
            if disk.steps.borrow().len() < at {
                return;
            }
            assert_ne!(disk.csv(), "half", "{case}");
            let disk = TestDisk::good(disk.files());
            let mut desk = loaded(&disk);
            let (csv, files) = (disk.csv(), disk.files());
            assert!(["old", "new", "something else"].contains(&csv), "{case}");
            let is_safe = csv == "something else" || is_kept(&files, OTHER);
            assert!(!came || is_safe, "{case}");
            let mut names = files.keys().map(|name| name.to_str().unwrap());
            assert!(!names.any(|name| name.contains(".nomangle")), "{case}");
            if csv != "something else" {
                desk.write(AFTER, None).unwrap();
                assert_eq!(disk.csv(), "new", "{case}");
            }
        }
    }
}

/// The steps of one writing, and one case for every step and every way to break off there.
fn breaks(late: bool) -> (Vec<String>, Vec<Value>) {
    let files = opened();
    let known = state(&files);
    let write = |at, how| {
        let disk = TestDisk::broken(files.clone(), at, how);
        disk.comes
            .replace(late.then(|| ("swap orders.csv".into(), 1)));
        let mut desk = same_window(&disk, known.clone());
        let result = desk.write(AFTER, None);
        let state = desk.state;
        (disk, result, state)
    };
    let steps = write(0, Before).0.steps.take();
    let mut cases = Vec::new();
    for (step, at) in steps.iter().zip(1..) {
        let ways = ALL.into_iter().filter(|how| !late || *how != Other);
        for how in ways.filter(|how| is_possible(step, *how)) {
            let (disk, result, state) = write(at, how);
            let end = match result {
                _ if disk.dead.get() => "cut",
                Ok(true) => "written",
                Ok(false) => "same",
                Err(stop) => stop.code(),
            };
            let name = format!("{how:?}").to_lowercase();
            let mut case =
                json!({"step": at, "at": step, "break": name, "end": end, "csv": disk.csv()});
            if ["cannot-write", "csv-changed", "csv-in-use"].contains(&end) {
                // what cannot be removed now goes at the next start
                let is_left = step.starts_with("remove ") || step.contains("state.json");
                assert!(is_left || is_tidy(&disk.files()), "{case}");
            }
            if ["no-backup", "cannot-write", "csv-in-use", "csv-changed"].contains(&end) {
                case["moved away, after the next start"] = moved_away(disk.files()).into();
            }
            if late {
                check_late(&disk, how, &mut case);
            } else {
                check(&disk, how, state, &mut case);
            }
            cases.push(case);
        }
    }
    (steps, cases)
}

/// Nothing was written, and later somebody moves the CSV into another folder, or deletes it. What stands in its place after the next start?
fn moved_away(mut files: Files) -> &'static str {
    files.remove(Path::new(CSV));
    let disk = TestDisk::good(files);
    let _ = load(&disk);
    disk.csv()
}

fn check(disk: &TestDisk, how: How, state: State, case: &mut Value) {
    let (end, csv) = (case["end"].clone(), disk.csv());
    assert!(csv != "half" && (csv != "gone" || how == Gone), "{case}");
    if end != "written" && end != "cut" && how != Other {
        // the same window can try again at once, and that makes no second copy
        let again = TestDisk::good(disk.files());
        let mut desk = same_window(&again, state);
        desk.write(AFTER, None).unwrap();
        assert_eq!(again.csv(), "new", "{case}");
        assert!(is_tidy(&again.files()), "{case}");
        assert_eq!(desk.state.backups.len(), 1, "{case}");
    }

    next_start(&disk.files(), how == Other, case);
    let disk = TestDisk::good(disk.files());
    let mut desk = loaded(&disk);
    let after = disk.csv();
    case["csv after the next start"] = after.into();
    case["backups after the next start"] = desk.state.backups.len().into();
    assert!(csv == after || how == Gone, "{case}");
    if how == Other {
        assert!(after == "something else" && end == "check-after", "{case}");
        desk.put_back(None).unwrap();
        assert!(
            disk.csv() == "old" && is_kept(&disk.files(), OTHER),
            "{case}"
        );
    }
    assert!(
        disk.csv() == "old" || is_kept(&disk.files(), BEFORE),
        "{case}"
    );

    // the same work once more, then undo, then undo of undo
    desk.write(AFTER, None).unwrap();
    assert_eq!(disk.csv(), "new", "{case}");
    desk.undo(None, None).unwrap();
    assert_eq!(disk.csv(), "old", "{case}");
    desk.undo(None, None).unwrap();
    assert_eq!(disk.csv(), "new", "{case}");
}

/// What the other program wrote is never lost, and we never say "written".
fn check_late(disk: &TestDisk, how: How, case: &mut Value) {
    let came = disk.comes.borrow().is_none();
    assert!(
        disk.csv() != "half" && (!came || case["end"] != "written"),
        "{case}"
    );
    let files = disk.files();
    let is_there = |name| files.get(Path::new(name)).is_some_and(|data| data == OTHER);
    let is_safe = [CSV, NEW, OLD].into_iter().any(is_there) || is_kept(&files, OTHER);
    assert!(!came || how == Vanished || is_safe, "{case}");
    if how != Vanished {
        next_start(&files, came, case);
        let disk = TestDisk::good(files);
        loaded(&disk);
        case["csv after the next start"] = disk.csv().into();
        let is_safe = disk.csv() == "something else" || is_kept(&disk.files(), OTHER);
        assert!(!came || is_safe, "{case}");
    }
}

#[test]
fn file_13_breaks_at_every_step() {
    let file = common::json("13-commit.json");
    let parts = [("steps", "cases", 59), ("late_steps", "late", 64)];
    for (late, (steps, cases, count)) in [false, true].into_iter().zip(parts) {
        let (got_steps, got) = breaks(late);
        assert_eq!(json!(got_steps), file[steps]);
        let want = file[cases].as_array().unwrap();
        for (got, want) in got.iter().zip(want) {
            assert_eq!(got, want);
        }
        println!("file 13, {cases}: {} breaks", got.len());
        assert!(got.len() == want.len() && got.len() >= count);
    }
}

#[test]
fn file_13_names_every_stop() {
    let stops = [
        Stop::CsvChanged,
        Stop::CsvGone,
        Stop::NoBackup,
        Stop::CannotWrite,
        Stop::CsvInUse,
        Stop::CsvLost,
        Stop::CheckAfter,
        Stop::NotReadAgain,
        Stop::NothingToUndo,
        Stop::BackupChanged,
    ];
    let messages = &common::json("13-commit.json")["messages"];
    let mut codes: Vec<&String> = messages.as_object().unwrap().keys().collect();
    let mut named = stops.map(Stop::code);
    codes.sort();
    named.sort();
    assert_eq!(named.to_vec(), codes);
}

/// Between any two of our steps. Its file stays, and "written" means that we have seen our file
/// in its place.
#[test]
fn another_program_writes_at_any_moment() {
    let (steps, _) = breaks(false);
    for (step, number) in steps.iter().zip(1..) {
        let times = steps[..number].iter().filter(|one| *one == step).count();
        let disk = TestDisk::good(opened());
        let mut desk = loaded(&disk);
        disk.steps.take();
        disk.comes.replace(Some((step.clone(), times)));
        let end = match number {
            ..=11 => Err(Stop::CsvChanged),
            12 => Err(Stop::CheckAfter),
            _ => Ok(true),
        };
        assert_eq!(desk.write(AFTER, None), end, "{number} {step}");
        assert!(disk.comes.borrow().is_none());
        assert_eq!(disk.csv(), "something else", "{number} {step}");
        // seen in time, so its file never even had another name
        let is_swapped = disk
            .steps
            .borrow()
            .iter()
            .any(|step| step.starts_with("swap "));
        assert_eq!(is_swapped, number > 10);
        assert!(end == Err(Stop::CheckAfter) || is_tidy(&disk.files()));
        // nothing that a person asks for touches it, but for `put_back`
        assert_eq!(desk.write(b"3", None), Err(Stop::CsvChanged));
        let undo = desk.undo(None, None).unwrap_err();
        assert!([Stop::CsvChanged, Stop::NothingToUndo].contains(&undo));
        assert_eq!(disk.csv(), "something else");
    }
}

/// Writes these files one after the other.
fn written(disk: &TestDisk, texts: &[&str]) -> State {
    let mut desk = loaded(disk);
    for text in texts {
        let about = Some(format!("made {text}"));
        assert_eq!(desk.write(text.as_bytes(), about), Ok(true));
    }
    desk.state
}

/// So many different files after the first one.
fn written_often(disk: &TestDisk, count: usize) -> State {
    let texts: Vec<String> = (1..=count).map(|number| number.to_string()).collect();
    written(disk, &texts.iter().map(String::as_str).collect::<Vec<_>>())
}

#[test]
fn old_backups_go_and_the_first_one_stays() {
    let disk = TestDisk::good(opened());
    let mut desk = same_window(&disk, written_often(&disk, 40));

    let numbers = [1].into_iter().chain(21..=40);
    let names: Vec<String> = numbers.map(|n| format!("backup-{n:04}.csv")).collect();
    let known: Vec<&String> = desk.state.backups.iter().map(|one| &one.file).collect();
    assert_eq!(known, names.iter().collect::<Vec<_>>());
    let files = disk.files();
    let there = files
        .keys()
        .filter_map(|path| path.strip_prefix(FOLDER).ok());
    let there: Vec<_> = there
        .filter(|path| *path != Path::new("state.json"))
        .collect();
    assert_eq!(there, names.iter().map(Path::new).collect::<Vec<_>>());

    assert_eq!(desk.versions(), (0..=20).rev().collect::<Vec<_>>());
    assert_eq!(desk.undo(Some(0), None), Ok(true));
    assert_eq!(disk.csv(), "old");
}

#[test]
fn the_state_never_names_a_backup_that_is_gone() {
    let disk = TestDisk::good(opened());
    written_often(&disk, 21);
    let files = disk.files();
    for at in 1.. {
        for how in AT_ANY_STEP {
            let disk = TestDisk::broken(files.clone(), at, how);
            let _ = same_window(&disk, state(&files)).write(AFTER, None);
            if disk.steps.borrow().len() < at {
                return assert!(at > 17);
            }
            let (files, disk) = (disk.files(), TestDisk::good(disk.files()));
            let desk = loaded(&disk);
            for one in state(&files).backups.iter().chain(&desk.state.backups) {
                let file = Path::new(FOLDER).join(&one.file);
                assert!(files.contains_key(&file), "{at} {how:?} {file:?}");
            }
        }
    }
}

#[test]
fn a_backup_that_somebody_touched_is_not_brought_back() {
    let disk = TestDisk::good(opened());
    let state = written(&disk, &["2", "3"]);
    let about: Vec<_> = state
        .backups
        .iter()
        .map(|one| one.about.as_deref())
        .collect();
    assert_eq!(about, [Some("made 2"), Some("made 3")]);

    let second = Path::new(FOLDER).join("backup-0002.csv");
    disk.files
        .borrow_mut()
        .insert(second, b"saved by Excel".to_vec());
    let mut desk = same_window(&disk, state);
    assert_eq!(desk.undo(None, None), Err(Stop::BackupChanged));
    assert_eq!(disk.files()[Path::new(CSV)], b"3");
    assert_eq!(desk.undo(Some(0), None), Ok(true));
    assert_eq!(disk.csv(), "old");
    // that is the CSV as it is now, and there is no eighth one
    assert_eq!(desk.undo(Some(0), None), Err(Stop::NothingToUndo));
    assert_eq!(desk.undo(Some(7), None), Err(Stop::NothingToUndo));
}

#[test]
fn backups_from_earlier_days_stay() {
    let disk = TestDisk::good(opened());
    written(&disk, &["2"]);
    let mut desk = open(&disk, b"2").unwrap();
    assert_eq!(desk.versions(), [0]);
    assert_eq!(desk.undo(None, None), Ok(true));
    assert_eq!(disk.csv(), "old");
}

#[test]
fn the_state_is_lost_and_no_backup_is_written_over() {
    let strange = br#"{"last":null,"next":null,"backups":[{"file":"../orders.csv","sha256":"","about":null}]}"#;
    let damaged: [Option<&[u8]>; 6] = [
        None,
        Some(b""),
        Some(b"{}"),
        Some(b"[]"),
        Some(&[0; 4]),
        Some(strange),
    ];
    for state in damaged {
        let disk = TestDisk::good(opened());
        written(&disk, &["2"]);
        let mut files = disk.files();
        files.remove(Path::new(STATE));
        files.extend(state.map(|state| (STATE.into(), state.to_vec())));
        let disk = TestDisk::good(files);
        assert!(load(&disk).unwrap().is_none());

        let mut desk = open(&disk, b"2").unwrap();
        assert!(desk.versions().is_empty());
        assert_eq!(desk.write(b"3", None), Ok(true));
        let backup = |name| disk.files()[&Path::new(FOLDER).join(name)].clone();
        assert_eq!(backup("backup-0001.csv"), BEFORE);
        assert_eq!(backup("backup-0002.csv"), b"2");
        assert_eq!(desk.undo(None, None), Ok(true));
        assert_eq!(disk.files()[Path::new(CSV)], b"2");
    }

    let disk = TestDisk::broken([(CSV.into(), b"2".to_vec())].into(), 1, Error);
    assert_eq!(open(&disk, b"2").err(), Some(Stop::NoBackup));
}

/// A virus scanner or a backup program can hold it for a moment. A desk that went on with an empty
/// list would forget all earlier versions.
#[test]
fn a_state_that_cannot_be_read_just_now_is_not_a_lost_one() {
    let disk = TestDisk::good(opened());
    written(&disk, &["2"]);
    let files = disk.files();

    let disk = TestDisk::good(files.clone()).stuck("read state.json", 1);
    assert_eq!(load(&disk).err(), Some(Stop::NoBackup));
    assert_eq!(open(&disk, b"2").err(), Some(Stop::NoBackup));
    assert_eq!(disk.files(), files);
    assert_eq!(open(&TestDisk::good(files), b"2").unwrap().versions(), [0]);
}

#[test]
fn trying_again_makes_no_second_copy() {
    let disk = TestDisk::good(opened());
    let mut state = written(&disk, &["2"]);
    let mut files = disk.files();
    for time in 0..30 {
        let disk = TestDisk::good(files).stuck("swap orders.csv", 1);
        let mut desk = same_window(&disk, state);
        let about = Some(format!("try {time}"));
        assert_eq!(desk.write(b"3", about.clone()), Err(Stop::CsvInUse));
        assert_eq!(desk.state.backups.len(), 2);
        assert_eq!(desk.state.backups[1].about, about);
        (state, files) = (desk.state, disk.files());
        assert_eq!(files[Path::new(CSV)], b"2");
    }
    // not to the copy of 2: that is the CSV as it is now
    let disk = TestDisk::good(files);
    assert_eq!(same_window(&disk, state).undo(None, None), Ok(true));
    assert_eq!(disk.csv(), "old");
}

#[test]
fn an_error_after_the_swap_is_no_error() {
    let disk = TestDisk::broken(opened(), 11, DoneAnyway);
    let mut desk = same_window(&disk, state(&disk.files()));
    assert_eq!(desk.write(AFTER, None), Ok(true));
    assert_eq!(disk.steps.borrow()[10], "swap orders.csv");
    assert_eq!(disk.csv(), "new");
    assert!(is_tidy(&disk.files()));
}

/// It is in its place, so "it is not in its place" would be wrong.
#[test]
fn a_csv_that_nobody_can_read_is_in_use_and_not_lost() {
    for from in [1, 2] {
        let disk = TestDisk::good(opened()).stuck("read orders.csv", from);
        assert_eq!(loaded(&disk).write(AFTER, None), Err(Stop::CsvInUse));
        assert_eq!(disk.csv(), "old");
        assert!(is_tidy(&disk.files()));
    }
}

/// "Put the old file back" is the button after `CsvLost` too, and then no file has the name.
#[test]
fn the_old_file_comes_back_after_it_was_lost() {
    for how in [Lost, Vanished] {
        let disk = TestDisk::broken(opened(), 11, how).stuck("place orders.csv", 1);
        let mut desk = same_window(&disk, state(&disk.files()));
        assert_eq!(desk.write(AFTER, None), Err(Stop::CsvLost), "{how:?}");
        assert_eq!(disk.csv(), "gone");
        assert_eq!(desk.put_back(None), Err(Stop::CsvLost), "{how:?}");

        let disk = TestDisk::good(disk.files());
        let mut desk = same_window(&disk, desk.state);
        assert_eq!(desk.put_back(None), Ok(false));
        assert_eq!(disk.csv(), "old");
        assert!(is_tidy(&disk.files()));
    }
}

/// Putting it back is stopped too, for example because another program has the CSV open, and the
/// person presses again. She means the file from before, and not the one that stood there meanwhile.
#[test]
fn the_old_file_comes_back_at_the_second_try() {
    let wrong = TestDisk::broken(opened(), 11, Other);
    let mut desk = same_window(&wrong, state(&wrong.files()));
    assert_eq!(desk.write(AFTER, None), Err(Stop::CheckAfter));
    assert_eq!(wrong.csv(), "something else");
    let state = desk.state;

    let try_at = |at, how| {
        let disk = TestDisk::broken(wrong.files(), at, how);
        let mut desk = same_window(&disk, state.clone());
        let first = desk.put_back(None);
        let good = TestDisk::good(disk.files());
        let mut desk = same_window(&good, desk.state);
        if first.is_err() {
            desk.put_back(None).unwrap();
        }
        assert_eq!(good.csv(), "old", "{how:?} at {at}, first {first:?}");
        loaded(&good); // what could not be removed goes at the next start
        assert!(is_tidy(&good.files()), "{how:?} at {at}");
        assert_eq!(copies(&good.files(), OTHER), 1, "{how:?} at {at}");
        (first, disk.steps.take().len())
    };
    let (first, steps) = try_at(0, Error);
    assert_eq!(first, Ok(true));
    let ends = (1..=steps).flat_map(|at| [Error, Lost, Vanished, DoneAnyway].map(|how| (at, how)));
    let stopped = ends.filter(|&(at, how)| try_at(at, how).0.is_err());
    assert!(stopped.count() > steps, "it was hardly ever stopped");
}

/// What lies beside the CSV from an earlier break, and nobody knows it.
#[test]
fn a_file_with_the_second_name_is_never_lost() {
    let disk = TestDisk::good(opened_with(OLD, OTHER));
    let mut desk = same_window(&disk, state(&disk.files()));
    assert_eq!(desk.write(AFTER, None), Ok(true));
    assert_eq!(disk.csv(), "new");
    assert!(is_tidy(&disk.files()) && is_kept(&disk.files(), OTHER));

    // when it cannot be removed, nobody could say later which file is which
    let disk = TestDisk::good(opened_with(OLD, OTHER)).stuck(&format!("remove {OLD}"), 1);
    assert_eq!(loaded(&disk).write(AFTER, None), Err(Stop::CannotWrite));
    assert_eq!(disk.csv(), "old");
    assert_eq!(disk.files()[Path::new(OLD)], OTHER);
}

/// The only other copy is a backup that somebody has changed since.
#[test]
fn a_damaged_backup_is_no_copy() {
    let disk = TestDisk::good(opened());
    let state = written(&disk, &["2"]);
    let mut files = disk.files();
    let first = Path::new(FOLDER).join("backup-0001.csv");
    files.insert(first, b"saved by Excel".to_vec());
    files.insert(OLD.into(), BEFORE.to_vec());
    let disk = TestDisk::good(files);
    let desk = loaded(&disk);
    assert!(is_tidy(&disk.files()) && is_kept(&disk.files(), BEFORE));
    assert_eq!(desk.state.backups.len(), state.backups.len() + 1);
}

/// The person has moved the CSV away, long after a break. It does not come back by itself.
#[test]
fn a_break_is_repaired_only_once() {
    let disk = TestDisk::broken(opened(), 8, After);
    let _ = same_window(&disk, state(&disk.files())).write(AFTER, None);
    let disk = TestDisk::good(disk.files());
    assert!(state(&disk.files()).next.is_some());
    loaded(&disk);
    disk.files.borrow_mut().remove(Path::new(CSV));
    assert_eq!(loaded(&disk).write(AFTER, None), Err(Stop::CsvGone));
    assert_eq!(disk.csv(), "gone");
}

/// Another program had written something else for a moment, and then our file came back: folders
/// that are kept in step with a server do so.
#[test]
fn a_file_that_is_right_later_is_right() {
    let disk = TestDisk::broken(opened(), 11, Other);
    let mut desk = same_window(&disk, state(&disk.files()));
    assert_eq!(desk.write(AFTER, None), Err(Stop::CheckAfter));
    let known = desk.state;

    // for the window that is still open, and for one that is opened later
    let disk = TestDisk::good(disk.files());
    let mut later = loaded(&disk);
    disk.files.borrow_mut().insert(CSV.into(), AFTER.into());
    for desk in [&mut same_window(&disk, known), &mut later] {
        assert_eq!(desk.write(AFTER, None), Ok(false));
        assert_eq!(desk.versions(), [0]);
    }
}
