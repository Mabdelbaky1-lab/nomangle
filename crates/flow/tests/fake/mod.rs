//! One PC in memory. Files are locked, vanish, and are changed by other programs at the worst moment. The power goes at any step. The clock is set by hand.
//!
//! The [`Pc`] is for the test: with it a test does what people, other programs and power cuts do. [`Pc::run`] starts a program of ours on it, and that one
//! gets a [`Program`] as its `World`. Several programs can run at the same time.
//!
//! Everything that a program does on the disk is a step with a name, like `swap products.csv`. A test says what happens at which of them:
//!
//! ```text
//! pc.at(3, Break::Half);                                       the power goes in the middle of the third step from now on
//! pc.before("swap products.csv", |pc| pc.write(CSV, "x"));     another program is a little faster than this step, the next time it comes
//! pc.breaks(|world| save(&world), |pc, case| look(pc, case));  the same work again and again, broken off at every step in every way
//! ```
//!
//! That this PC behaves like a real one is proven in `tests/fake_world.rs`.
#![allow(dead_code)] // every test file uses other parts of it

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::fmt;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use nomangle_core::{Alphabet, DayOrder, Disk, Region};
use nomangle_flow::world::{Held, Lang, Moment, Stamp, Stands, Trouble, World};

pub const HOME: &str = "C:/Users/Sara/NoMangle";
pub const DOCUMENTS: &str = "C:/Users/Sara/Documents";
pub const EXCEL: &str = "Microsoft Excel";

/// For an error that no sentence of ours names. Windows says 183 when a name is taken.
const ANY_NUMBER: i32 = 183;

/// What a program lets the others do while it has a file open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hold {
    /// They may read it, but neither write nor rename nor remove it. Excel holds its files so.
    Firm,
    /// Nothing at all.
    Shut,
}

/// How a step ends when it does not end well. The names are those of file 13 of the engine.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Break {
    /// The power is gone, or somebody has ended our program: right before the step, in the middle of it, or right behind it.
    Before,
    Half,
    After,
    /// Windows says no, and nothing has changed.
    Error(Trouble),
    /// Windows says no, and it is done all the same.
    Done(Trouble),
    /// Only for `swap`, and its worst end (error 1177): the CSV has got its second name, and no file has the first one.
    Lost,
    /// The same, and then the power is gone too.
    Gone,
    /// The same, and somebody has cleaned up the file with the second name.
    Vanished,
}

impl Break {
    pub const ALL: [Break; 8] = [
        Break::Before,
        Break::Half,
        Break::After,
        Break::Error(Trouble::InUse),
        Break::Done(Trouble::NoRight),
        Break::Lost,
        Break::Gone,
        Break::Vanished,
    ];

    pub fn is_possible_at(self, step: &str) -> bool {
        let is = |names: &[&str]| names.iter().any(|name| step.starts_with(name));
        match self {
            Break::Half => is(&["new ", "append ", "clear "]),
            Break::Done(_) => !is(&["read ", "names ", "stamp "]),
            Break::Lost | Break::Gone | Break::Vanished => is(&["swap "]),
            Break::Before | Break::After | Break::Error(_) => true,
        }
    }

    fn ends_the_program(self) -> bool {
        matches!(
            self,
            Break::Before | Break::Half | Break::After | Break::Gone
        )
    }
}

/// A file, and what Windows knows about it.
#[derive(Clone, Debug)]
pub struct File {
    /// With the letters that its maker has typed. Windows finds it with others too.
    pub path: PathBuf,
    pub data: Vec<u8>,
    /// Windows says so. For a file that is too big for a test; `None`: as many as there are in `data`.
    pub size: Option<u64>,
    pub changed: Moment,
    pub exact: u64,
    pub read_only: bool,
    pub from_the_internet: bool,
    /// Rights that only this file has, and not every file in its folder.
    pub own_rights: bool,
    /// A hard link: the same file stands somewhere else under another name.
    pub second_name: bool,
    pub only_in_the_cloud: bool,
    /// The program that has it open. `None` for its name: Windows does not tell, for example on a server.
    pub open_in: Option<(Option<String>, Hold)>,
}

/// What stands in the settings of this PC.
#[derive(Clone)]
pub struct Settings {
    pub language: Lang,
    pub region: Rc<dyn Fn() -> Region>,
    pub system_alphabet: Option<Alphabet>,
    /// Opens .xlsx files.
    pub program: Option<String>,
    /// Windows can say who has a workbook open.
    pub knows_who_holds: bool,
    pub exe: PathBuf,
    pub stands: Stands,
    pub menu_entry: bool,
    /// The one of the .exe from GitHub, beside the program from the Store.
    pub another_entry: bool,
}

/// Which step is meant: the one with this number from now on, or the next one with this name.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Which {
    Number(usize),
    Name(String),
}

impl From<usize> for Which {
    fn from(number: usize) -> Which {
        Which::Number(number)
    }
}

impl From<&str> for Which {
    fn from(name: &str) -> Which {
        Which::Name(name.into())
    }
}

#[derive(Clone)]
enum Plan {
    Break(Break),
    Before(Rc<dyn Fn(&Pc)>),
    After(Rc<dyn Fn(&Pc)>),
}

#[derive(Clone)]
struct State {
    files: BTreeMap<String, File>,
    folders: BTreeMap<String, PathBuf>,
    /// A second way to the same folder: a drive letter for a network folder.
    ways: Vec<(String, String)>,
    unplugged: Vec<String>,
    /// A folder in which `List.csv` and `list.csv` are two files, as Linux makes them on a PC with Windows.
    exact: Option<String>,
    /// Windows shows new files in this folder to our program alone, because it comes from the Store.
    private: Option<String>,
    waits: Cell<usize>,
    /// Folders in which our program may change nothing, and why.
    guarded: Vec<(String, Trouble)>,
    /// So many bytes still fit on the disk.
    room: Option<usize>,
    now: Moment,
    changes: u64,
    settings: Settings,
    claims: BTreeMap<String, u32>,
    programs: u32,
    steps: Vec<String>,
    plans: Vec<(Which, Plan)>,
}

/// An error of this PC. The real one has a number instead.
#[derive(Debug)]
struct Said(Trouble);

impl fmt::Display for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

impl std::error::Error for Said {}

fn no<T>(trouble: Trouble) -> io::Result<T> {
    let kind = match trouble {
        Trouble::Gone => io::ErrorKind::NotFound,
        _ => io::ErrorKind::PermissionDenied,
    };
    Err(io::Error::new(kind, Said(trouble)))
}

/// A program of ours flies out of its work with this when the power goes, and nothing of it runs any more.
struct Cut;

/// Windows gives the root of a network folder a sign at its end, and other systems do not.
fn letters(path: &Path) -> String {
    let letters = path.to_string_lossy().replace('\\', "/").to_lowercase();
    letters.trim_end_matches('/').into()
}

fn is_below(key: &str, folder: &str) -> bool {
    key.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

impl State {
    /// One key for each file, whatever letters and whatever way somebody takes.
    fn key(&self, path: &Path) -> String {
        let letters = letters(path);
        if let Some(folder) = self
            .exact
            .as_ref()
            .filter(|exact| is_below(&letters, exact))
        {
            let written = path.to_string_lossy().replace('\\', "/");
            return written.replacen(&written[..folder.len()], folder, 1);
        }
        let way = self.ways.iter().find(|(from, _)| is_below(&letters, from));
        way.map_or(letters.clone(), |(from, to)| {
            letters.replacen(from.as_str(), to, 1)
        })
    }

    fn is_private(&self, folder: &Path) -> bool {
        let folder = letters(folder);
        let private = self.private.as_ref();
        private.is_some_and(|private| folder == *private || is_below(&folder, private))
    }

    fn claimed(&self, csv: &Path) -> String {
        match &self.exact {
            Some(folder) if is_below(&letters(csv), folder) => self.key(csv),
            _ => letters(csv),
        }
    }

    fn reach(&self, path: &Path) -> io::Result<String> {
        let key = self.key(path);
        if self.unplugged.iter().any(|drive| is_below(&key, drive)) {
            self.waits.update(|waits| waits + 1);
            return no(Trouble::Network);
        }
        Ok(key)
    }

    fn file(&self, path: &Path) -> io::Result<&File> {
        let key = self.reach(path)?;
        match self.files.get(&key) {
            Some(file) => Ok(file),
            // Windows does not open a folder as if it was a file, and does not delete it like one
            None if self.folders.contains_key(&key) => no(Trouble::NoRight),
            None => no(Trouble::Gone),
        }
    }

    /// As Windows says it: a folder is there too.
    fn is_there(&self, path: &Path) -> bool {
        let is_folder = |key| self.folders.contains_key(&key);
        self.file(path).is_ok() || self.reach(path).is_ok_and(is_folder)
    }

    /// Nobody else has it, and nothing keeps us from changing something in its folder.
    fn may_change(&self, path: &Path) -> io::Result<String> {
        let key = self.reach(path)?;
        if let Some((_, why)) = self
            .guarded
            .iter()
            .find(|(folder, _)| is_below(&key, folder))
        {
            return no(*why);
        }
        match self.files.get(&key) {
            Some(File {
                open_in: Some(_), ..
            }) => no(Trouble::InUse),
            Some(File {
                read_only: true, ..
            }) => no(Trouble::ReadOnly),
            _ => Ok(key),
        }
    }

    fn may_make(&self, path: &Path) -> io::Result<String> {
        let key = self.may_change(path)?;
        let folder = key.rsplit_once('/').map_or("", |(folder, _)| folder);
        if !self.folders.contains_key(folder) {
            return no(Trouble::Gone);
        }
        match self.files.contains_key(&key) || self.folders.contains_key(&key) {
            true => Err(io::ErrorKind::AlreadyExists.into()),
            false => Ok(key),
        }
    }

    /// The disk can be full. Then the part that fits stands there, as on a real one.
    fn take_room(&mut self, bytes: usize) -> usize {
        let fits = self.room.map_or(bytes, |room| room.min(bytes));
        self.room = self.room.map(|room| room - fits);
        fits
    }

    fn put(&mut self, path: &Path, data: &[u8]) {
        self.changes += 1;
        let (key, changed, exact) = (self.key(path), self.now, self.changes);
        let new = || File {
            path: path.into(),
            data: vec![],
            size: None,
            changed,
            exact,
            read_only: false,
            from_the_internet: false,
            own_rights: false,
            second_name: false,
            only_in_the_cloud: false,
            open_in: None,
        };
        let file = self.files.entry(key).or_insert_with(new);
        file.data = data.into();
        (file.changed, file.exact) = (changed, exact);
    }

    fn put_new(&mut self, path: &Path, data: &[u8]) -> io::Result<()> {
        self.may_make(path)?;
        let fits = self.take_room(data.len());
        self.put(path, &data[..fits]);
        if fits < data.len() {
            no(Trouble::Full)
        } else {
            Ok(())
        }
    }

    fn take(&mut self, path: &Path) -> Option<File> {
        let file = self.files.remove(&self.key(path))?;
        self.room = self.room.map(|room| room + file.data.len());
        Some(file)
    }

    fn rename(&mut self, from: &Path, to: &Path) {
        if let Some(file) = self.files.remove(&self.key(from)) {
            let file = File {
                path: to.into(),
                ..file
            };
            self.files.insert(self.key(to), file);
        }
    }

    fn make_folders(&mut self, folder: &Path) {
        for folder in folder
            .ancestors()
            .filter(|folder| !folder.as_os_str().is_empty())
        {
            let key = self.key(folder);
            self.folders.entry(key).or_insert_with(|| folder.into());
        }
    }

    fn all_below<'a, T>(all: &'a BTreeMap<String, T>, folder: &str) -> Vec<&'a String> {
        all.keys().filter(|key| is_below(key, folder)).collect()
    }
}

/// The PC in the hand of a test. A clone is the same PC once more; [`Pc::copy`] is another one with the same files.
#[derive(Clone)]
pub struct Pc(Rc<RefCell<State>>);

impl Pc {
    /// Christmas Day 2026, Windows in English, with Excel.
    pub fn new() -> Pc {
        let settings = Settings {
            language: Lang::En,
            region: Rc::new(|| Region {
                decimal: '.',
                list: ',',
                order: DayOrder::MonthDay,
                sign: '/',
                letters: Alphabet::Windows(1252),
            }),
            system_alphabet: Some(Alphabet::Windows(1252)),
            program: Some(EXCEL.into()),
            knows_who_holds: true,
            exe: "C:/Users/Sara/Tools/nomangle.exe".into(),
            stands: Stands::Firm,
            menu_entry: false,
            another_entry: false,
        };
        let mut state = State {
            files: BTreeMap::new(),
            folders: BTreeMap::new(),
            ways: vec![],
            unplugged: vec![],
            exact: None,
            private: None,
            waits: Cell::new(0),
            guarded: vec![],
            room: None,
            now: "2026-12-25T14:30:00".parse().unwrap(),
            changes: 0,
            settings,
            claims: BTreeMap::new(),
            programs: 0,
            steps: vec![],
            plans: vec![],
        };
        state.make_folders(Path::new(DOCUMENTS));
        Pc(Rc::new(RefCell::new(state)))
    }

    /// Another PC with the same files, the same clock and the same settings. Nothing runs on it.
    pub fn copy(&self) -> Pc {
        let pc = self.copy_as_it_runs();
        pc.0.borrow_mut().claims.clear();
        pc
    }

    /// The same, and the CSVs that our programs have open are open there too. What was planned here does not happen there.
    pub fn copy_as_it_runs(&self) -> Pc {
        let state = State {
            plans: vec![],
            steps: vec![],
            waits: Cell::new(0),
            ..self.0.borrow().clone()
        };
        Pc(Rc::new(RefCell::new(state)))
    }

    // ---- what people and other programs do. None of this is a step, and none of it can fail

    /// Any program but ours writes a file. What Windows knows about it stays.
    pub fn write(&self, path: impl AsRef<Path>, data: impl AsRef<[u8]>) {
        let (mut state, path) = (self.0.borrow_mut(), path.as_ref());
        state.make_folders(path.parent().unwrap());
        state.put(path, data.as_ref());
    }

    pub fn delete(&self, path: impl AsRef<Path>) {
        self.0.borrow_mut().take(path.as_ref());
    }

    pub fn delete_folder(&self, folder: impl AsRef<Path>) {
        let mut state = self.0.borrow_mut();
        let key = state.key(folder.as_ref());
        state.files.retain(|file, _| !is_below(file, &key));
        state
            .folders
            .retain(|other, _| *other != key && !is_below(other, &key));
    }

    pub fn rename(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) {
        let (mut state, to) = (self.0.borrow_mut(), to.as_ref());
        state.make_folders(to.parent().unwrap());
        state.rename(from.as_ref(), to);
    }

    /// Changes what Windows knows about a file: write-protected, from the internet, only in the cloud …
    pub fn mark(&self, path: impl AsRef<Path>, change: impl FnOnce(&mut File)) {
        let mut state = self.0.borrow_mut();
        let key = state.key(path.as_ref());
        change(state.files.get_mut(&key).expect("a file with this name"));
    }

    pub fn open(&self, path: impl AsRef<Path>, program: &str, hold: Hold) {
        self.mark(path, |file| {
            file.open_in = Some((Some(program.into()), hold))
        });
    }

    pub fn close(&self, path: impl AsRef<Path>) {
        self.mark(path, |file| file.open_in = None);
    }

    /// The person works in Excel and saves: the file has other bytes, and Excel has it open as before.
    pub fn save_in_excel(&self, path: impl AsRef<Path>, data: impl AsRef<[u8]>) {
        self.write(&path, data);
        self.open(path, EXCEL, Hold::Firm);
    }

    pub fn clock(&self, now: &str) {
        self.0.borrow_mut().now = now.parse().unwrap();
    }

    pub fn set(&self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.0.borrow_mut().settings);
    }

    /// From now on `List.csv` and `list.csv` are two files in this folder.
    pub fn tells_capitals_apart(&self, folder: &str) {
        self.0.borrow_mut().exact = Some(letters(Path::new(folder)));
    }

    /// The program comes from the Store, and this folder lies below `AppData`.
    pub fn keep_private(&self, folder: &str) {
        self.0.borrow_mut().private = Some(letters(Path::new(folder)));
    }

    /// `letter` is a second way to `folder`, as Windows does it for a network folder.
    pub fn connect(&self, letter: &str, folder: &str) {
        let way = (letters(Path::new(letter)), letters(Path::new(folder)));
        self.0.borrow_mut().ways.push(way);
    }

    /// The drive or the network folder is gone. `plug_in` brings it back, with everything on it.
    pub fn unplug(&self, drive: &str) {
        self.0
            .borrow_mut()
            .unplugged
            .push(letters(Path::new(drive)));
    }

    pub fn plug_in(&self) {
        self.0.borrow_mut().unplugged.clear();
    }

    /// Our program may change nothing in this folder, and Windows gives this reason. `unguard` ends it.
    pub fn guard(&self, folder: &str, why: Trouble) {
        let folder = letters(Path::new(folder));
        self.0.borrow_mut().guarded.push((folder, why));
    }

    pub fn unguard(&self) {
        self.0.borrow_mut().guarded.clear();
    }

    /// Only so many bytes still fit on the disk. `None`: enough.
    pub fn leave_room(&self, bytes: Option<usize>) {
        self.0.borrow_mut().room = bytes;
    }

    /// After a power cut: no program has a file open any more.
    pub fn switch_on(&self) {
        let mut state = self.0.borrow_mut();
        state
            .files
            .values_mut()
            .for_each(|file| file.open_in = None);
    }

    // ---- what a test looks at

    pub fn read(&self, path: impl AsRef<Path>) -> Option<Vec<u8>> {
        self.about(path).map(|file| file.data)
    }

    pub fn about(&self, path: impl AsRef<Path>) -> Option<File> {
        let state = self.0.borrow();
        state.files.get(&state.key(path.as_ref())).cloned()
    }

    /// Every file below this folder, with its path from there, in the order of the names. Folders without a file are not in it.
    pub fn list(&self, folder: impl AsRef<Path>) -> Vec<String> {
        let state = self.0.borrow();
        let folder = state.key(folder.as_ref());
        let start = folder.chars().count() + 1;
        let files = State::all_below(&state.files, &folder).into_iter();
        let paths = files.map(|key| state.files[key].path.to_string_lossy().replace('\\', "/"));
        paths
            .map(|path| path.chars().skip(start).collect())
            .collect()
    }

    pub fn has_folder(&self, folder: impl AsRef<Path>) -> bool {
        let state = self.0.borrow();
        state.folders.contains_key(&state.key(folder.as_ref()))
    }

    pub fn has_entry(&self) -> bool {
        self.0.borrow().settings.menu_entry
    }

    /// The names of all steps so far.
    pub fn steps(&self) -> Vec<String> {
        self.0.borrow().steps.clone()
    }

    /// How often one of our programs has looked for something on a drive that is unplugged. Each time a person waits for many seconds.
    pub fn waits(&self) -> usize {
        self.0.borrow().waits.get()
    }

    // ---- what happens at which step

    fn plan(&self, which: Which, plan: Plan) {
        let mut state = self.0.borrow_mut();
        let which = match which {
            Which::Number(number) => Which::Number(state.steps.len() + number),
            name => name,
        };
        state.plans.push((which, plan));
    }

    /// This step ends in this way. The next step has the number 1.
    pub fn at(&self, which: impl Into<Which>, way: Break) {
        self.plan(which.into(), Plan::Break(way));
    }

    pub fn before(&self, which: impl Into<Which>, act: impl Fn(&Pc) + 'static) {
        self.plan(which.into(), Plan::Before(Rc::new(act)));
    }

    pub fn after(&self, which: impl Into<Which>, act: impl Fn(&Pc) + 'static) {
        self.plan(which.into(), Plan::After(Rc::new(act)));
    }

    // ---- our programs

    /// A program of ours that runs beside the test. Its claims end when it is dropped, as the real ones do.
    pub fn start(&self) -> Program {
        let mut state = self.0.borrow_mut();
        state.programs += 1;
        Program {
            pc: self.clone(),
            number: state.programs,
        }
    }

    /// A program of ours from its start to its end. `None`: it was cut off in the middle. What was planned for one of its steps and has not come is
    /// forgotten then.
    pub fn run<T>(&self, work: impl FnOnce(Program) -> T) -> Option<T> {
        let program = self.start();
        let end = panic::catch_unwind(AssertUnwindSafe(|| work(program)));
        self.0.borrow_mut().plans.clear();
        match end {
            Ok(result) => Some(result),
            Err(why) if why.is::<Cut>() => None,
            Err(why) => panic::resume_unwind(why),
        }
    }

    /// The steps of this work when nothing goes wrong. This PC does not change.
    pub fn steps_of<T>(&self, work: impl FnOnce(Program) -> T) -> Vec<String> {
        let pc = self.copy();
        pc.run(work);
        pc.steps()
    }

    /// The same work again and again, each time on a fresh copy of this PC, and each time it ends badly at another step or in another way. `look` gets the
    /// PC as it is left, and what has happened. -> how many times
    pub fn breaks<T>(&self, work: impl Fn(Program) -> T, look: impl Fn(&Pc, &str)) -> usize {
        let mut count = 0;
        for (step, number) in self.steps_of(&work).iter().zip(1..) {
            for way in Break::ALL
                .into_iter()
                .filter(|way| way.is_possible_at(step))
            {
                let pc = self.copy();
                pc.at(number, way);
                pc.run(&work);
                look(&pc, &format!("step {number}, {step}: {way:?}"));
                count += 1;
            }
        }
        count
    }

    /// The same work again and again, and each time somebody else is a little faster than another one of its steps.
    pub fn visits<T>(
        &self,
        visitor: impl Fn(&Pc) + Clone + 'static,
        work: impl Fn(Program) -> T,
        look: impl Fn(&Pc, &str),
    ) -> usize {
        let steps = self.steps_of(&work);
        for (step, number) in steps.iter().zip(1..) {
            let pc = self.copy();
            pc.before(number, visitor.clone());
            pc.run(&work);
            look(&pc, &format!("somebody before step {number}, {step}"));
        }
        steps.len()
    }
}

/// One running program of ours: what it sees of the PC.
pub struct Program {
    pc: Pc,
    number: u32,
}

impl Drop for Program {
    fn drop(&mut self) {
        self.pc
            .0
            .borrow_mut()
            .claims
            .retain(|_, program| *program != self.number);
    }
}

impl Program {
    /// `half`: what stands there when it breaks off in the middle.
    fn step<T>(
        &self,
        name: &str,
        path: &Path,
        half: impl FnOnce(&mut State, Break),
        work: impl FnOnce(&mut State) -> io::Result<T>,
    ) -> io::Result<T> {
        let plans = self.count(name, path);
        for plan in &plans {
            if let Plan::Before(act) = plan {
                act(&self.pc);
            }
        }
        let way = plans.iter().find_map(|plan| match plan {
            Plan::Break(way) => Some(*way),
            _ => None,
        });
        let result = self.end(way, half, work);
        for plan in &plans {
            if let Plan::After(act) = plan {
                act(&self.pc);
            }
        }
        if way.is_some_and(Break::ends_the_program) {
            // without a word on the screen: this is no mistake of the program
            panic::resume_unwind(Box::new(Cut));
        }
        result
    }

    fn count(&self, name: &str, path: &Path) -> Vec<Plan> {
        let mut state = self.pc.0.borrow_mut();
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let step = format!("{name} {file}");
        state.steps.push(step.clone());
        let now = [Which::Number(state.steps.len()), Which::Name(step)];
        let plans = state.plans.extract_if(.., |(which, _)| now.contains(which));
        plans.map(|(_, plan)| plan).collect()
    }

    fn end<T>(
        &self,
        way: Option<Break>,
        half: impl FnOnce(&mut State, Break),
        work: impl FnOnce(&mut State) -> io::Result<T>,
    ) -> io::Result<T> {
        let mut state = self.pc.0.borrow_mut();
        match way {
            None => work(&mut state),
            Some(Break::Error(trouble)) => no(trouble),
            Some(Break::Done(trouble)) => work(&mut state).and(no(trouble)),
            Some(Break::Before) => no(Trouble::Gone),
            Some(Break::After) => work(&mut state),
            Some(way) => {
                half(&mut state, way);
                no(Trouble::NoRight)
            }
        }
    }

    fn state<T>(&self, look: impl FnOnce(&State) -> T) -> T {
        look(&self.pc.0.borrow())
    }
}

fn nothing(_: &mut State, _: Break) {}

impl Disk for Program {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.step("read", path, nothing, |state| match state.file(path)? {
            File {
                open_in: Some((_, Hold::Shut)),
                ..
            } => no(Trouble::InUse),
            File {
                only_in_the_cloud: true,
                ..
            } => no(Trouble::Cloud),
            file => Ok(file.data.clone()),
        })
    }

    fn new_file(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        let half = |state: &mut State, _| drop(state.put_new(path, &data[..data.len() / 2]));
        self.step("new", path, half, |state| {
            // the real one makes the file, looks where Windows has put it, and takes it away again
            let is_ours = path.to_string_lossy().ends_with(".nomangle.tmp");
            if is_ours && path.parent().is_some_and(|folder| state.is_private(folder)) {
                return no(Trouble::Private);
            }
            state.put_new(path, data)
        })
    }

    fn swap(&self, new: &Path, csv: &Path, old: &Path) -> io::Result<()> {
        let half = |state: &mut State, way| {
            if state.may_change(csv).is_err() {
                return; // Windows looks at this before it touches a name
            }
            state.take(old);
            state.rename(csv, old);
            if way == Break::Vanished {
                state.take(old);
            }
        };
        self.step("swap", csv, half, |state| {
            state.may_change(csv)?;
            state.may_change(new)?;
            let (before, after) = (state.file(csv)?.clone(), state.file(new)?.clone());
            if before.own_rights {
                return no(Trouble::OwnRights);
            }
            if before.second_name {
                return no(Trouble::SecondName);
            }
            // the name and everything that Windows knows about the CSV stay, only the bytes and the time are those of the new file
            let File {
                data,
                changed,
                exact,
                ..
            } = after;
            state.take(old);
            state.rename(csv, old);
            state.take(new);
            state.files.insert(
                state.key(csv),
                File {
                    data,
                    changed,
                    exact,
                    ..before
                },
            );
            Ok(())
        })
    }

    fn place(&self, temp: &Path, path: &Path) -> io::Result<()> {
        self.step("place", path, nothing, |state| {
            state.may_change(temp)?;
            state.file(temp)?;
            state.may_make(path)?;
            state.rename(temp, path);
            Ok(())
        })
    }

    fn over(&self, temp: &Path, path: &Path) -> io::Result<()> {
        self.step("over", path, nothing, |state| {
            state.may_change(temp)?;
            state.may_change(path)?;
            state.file(temp)?;
            state.take(path);
            state.rename(temp, path);
            Ok(())
        })
    }

    fn there(&self, path: &Path) -> bool {
        self.state(|state| state.is_there(path))
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.step("remove", path, nothing, |state| {
            state.file(path)?;
            state.may_change(path)?;
            state.take(path);
            Ok(())
        })
    }
}

impl World for Program {
    fn home(&self) -> PathBuf {
        HOME.into()
    }
    fn now(&self) -> Moment {
        self.state(|state| state.now)
    }
    fn language(&self) -> Lang {
        self.state(|state| state.settings.language)
    }
    fn region(&self) -> Region {
        self.state(|state| (state.settings.region)())
    }
    fn system_alphabet(&self) -> Option<Alphabet> {
        self.state(|state| state.settings.system_alphabet)
    }

    fn trouble(&self, error: &io::Error, _: &Path) -> Trouble {
        let said = error
            .get_ref()
            .and_then(|error| error.downcast_ref::<Said>());
        said.map_or(Trouble::Other(ANY_NUMBER), |said| said.0)
    }

    fn same_file(&self, one: &Path, other: &Path) -> bool {
        self.state(|state| {
            let both = [one, other].map(|path| state.file(path).is_ok());
            match both {
                [true, true] => state.key(one) == state.key(other),
                _ => letters(one) == letters(other),
            }
        })
    }

    fn stamp(&self, path: &Path) -> io::Result<Stamp> {
        self.step("stamp", path, nothing, |state| {
            let file = state.file(path)?;
            Ok(Stamp {
                size: file.size.unwrap_or(file.data.len() as u64),
                changed: file.changed,
                exact: file.exact,
                read_only: file.read_only,
            })
        })
    }

    fn holder(&self, path: &Path) -> Option<String> {
        self.state(|state| state.file(path).ok()?.open_in.clone()?.0)
    }

    fn pass_mark(&self, from: &Path, to: &Path) -> bool {
        let mut state = self.pc.0.borrow_mut();
        let is_marked = state.file(from).is_ok_and(|file| file.from_the_internet);
        let key = state.key(to);
        if let Some(file) = state.files.get_mut(&key).filter(|_| is_marked) {
            file.from_the_internet = true;
        }
        is_marked
    }

    fn program(&self) -> Option<String> {
        self.state(|state| state.settings.program.clone())
    }

    fn held(&self, workbook: &Path) -> Held {
        self.state(|state| match state.file(workbook) {
            _ if !state.settings.knows_who_holds => Held::Unknown,
            Ok(File {
                open_in: Some(_), ..
            }) => Held::Yes,
            _ => Held::No,
        })
    }

    /// By the letters alone: two paths to one file are two claims, as on a real PC.
    fn claim(&self, csv: &Path) -> bool {
        let state = &mut *self.pc.0.borrow_mut();
        let claimed = state.claimed(csv);
        *state.claims.entry(claimed).or_insert(self.number) == self.number
    }

    fn release(&self, csv: &Path) {
        let state = &mut *self.pc.0.borrow_mut();
        let released = state.claimed(csv);
        let claims = &mut state.claims;
        claims.retain(|claimed, program| *claimed != released || *program != self.number);
    }

    fn make_folder(&self, folder: &Path) -> io::Result<()> {
        self.step("folder", folder, nothing, |state| {
            let key = state.may_change(folder)?;
            if state.files.contains_key(&key) {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            state.make_folders(folder);
            Ok(())
        })
    }

    fn names(&self, folder: &Path) -> io::Result<Vec<String>> {
        self.step("names", folder, nothing, |state| {
            let folder = state.reach(folder)?;
            if !state.folders.contains_key(&folder) {
                return no(Trouble::Gone);
            }
            let is_in_it = |key: &&String| {
                key.rsplit_once('/')
                    .is_some_and(|(above, _)| above == folder)
            };
            let files = state.files.iter().filter(|(key, _)| is_in_it(key));
            let folders = state.folders.iter().filter(|(key, _)| is_in_it(key));
            let paths = files
                .map(|(_, file)| &file.path)
                .chain(folders.map(|(_, path)| path));
            let names = paths.filter_map(|path| path.file_name());
            Ok(names
                .map(|name| name.to_string_lossy().into_owned())
                .collect())
        })
    }

    fn remove_folder(&self, folder: &Path) -> io::Result<()> {
        let is_ours = letters(folder) == letters(Path::new(HOME))
            || is_below(&letters(folder), &letters(Path::new(HOME)));
        assert!(
            is_ours,
            "{folder:?} is no folder of ours, and all of it would be gone"
        );
        let half = |state: &mut State, _| {
            let key = state.key(folder);
            let files: Vec<String> = State::all_below(&state.files, &key)
                .into_iter()
                .cloned()
                .collect();
            for file in files.iter().take(files.len().div_ceil(2)) {
                state.files.remove(file);
            }
        };
        self.step("clear", folder, half, |state| {
            let key = state.may_change(folder)?;
            if !state.folders.contains_key(&key) {
                return no(Trouble::Gone);
            }
            // what somebody holds stays, and the folder with it. Everything before it in the list is gone already
            let files: Vec<String> = State::all_below(&state.files, &key)
                .into_iter()
                .cloned()
                .collect();
            for file in &files {
                state.may_change(Path::new(file))?;
                state.files.remove(file);
            }
            state
                .folders
                .retain(|other, _| *other != key && !is_below(other, &key));
            Ok(())
        })
    }

    fn size_of(&self, folder: &Path) -> u64 {
        self.state(|state| {
            let files = State::all_below(&state.files, &state.key(folder)).into_iter();
            files.map(|key| state.files[key].data.len() as u64).sum()
        })
    }

    fn append(&self, path: &Path, text: &str) -> io::Result<()> {
        let add = |state: &mut State, text: &str| {
            let key = state.may_change(path)?;
            if !state.files.contains_key(&key) {
                return state.put_new(path, text.as_bytes());
            }
            let fits = state.take_room(text.len());
            let data = [state.files[&key].data.as_slice(), &text.as_bytes()[..fits]].concat();
            state.put(path, &data);
            if fits < text.len() {
                no(Trouble::Full)
            } else {
                Ok(())
            }
        };
        let half = |state: &mut State, _| {
            let middle = (0..=text.len() / 2)
                .rev()
                .find(|at| text.is_char_boundary(*at));
            drop(add(state, &text[..middle.unwrap_or(0)]));
        };
        self.step("append", path, half, |state| add(state, text))
    }

    fn exe(&self) -> PathBuf {
        self.state(|state| state.settings.exe.clone())
    }
    fn is_private(&self, folder: &Path) -> bool {
        self.state(|state| state.is_private(folder))
    }
    fn has_another_entry(&self) -> bool {
        self.state(|state| state.settings.another_entry)
    }
    fn stands(&self) -> Stands {
        self.state(|state| state.settings.stands)
    }
    fn has_menu_entry(&self) -> bool {
        self.state(|state| state.settings.menu_entry)
    }
    fn set_menu_entry(&self, on: bool) -> io::Result<()> {
        self.step(
            "entry",
            Path::new(if on { "on" } else { "off" }),
            nothing,
            |state| {
                state.settings.menu_entry = on;
                Ok(())
            },
        )
    }
}
