//! What the session does with a CSV and its folder, without the engine: opening, saving in Excel, writing. A workbook is any text here.
#![allow(dead_code)] // every test file uses other parts of it

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use nomangle_core::{Alphabet, Disk, Limits, Note, Open, Stop, Table};
use nomangle_flow::folder::{Finished, Folder, Old, Rows, Stopped};
use nomangle_flow::home::{Fresh, Home, NoWorkbook};
use nomangle_flow::names;
use nomangle_flow::numbers::{Did, Numbers};
use nomangle_flow::own::NotKept;
use nomangle_flow::texts::Words;
use nomangle_flow::world::{Lang, World};

use crate::fake::{HOME, Pc, Program};

pub const EN: Words = Words(Lang::En);
pub const CSV: &str = "C:/Users/Sara/Documents/products.csv";
pub const WORKBOOK: &str = "C:/Users/Sara/NoMangle/products.csv.xlsx";

pub const ONE: &[u8] = b"no,price\r\n1,2.50\r\n";
pub const TWO: &[u8] = b"no,price\r\n1,3.00\r\n";
pub const THREE: &[u8] = b"no,price\r\n1,4.00\r\n";
/// What another program writes into the CSV.
pub const FOREIGN: &[u8] = b"no,price\r\n1,9.99\r\n2,1.00\r\n";
/// And what the window beside Excel says about it, as soon as it sees it.
pub const CHANGED_OUTSIDE: &str = "products.csv was changed in the meantime. You can go on in Excel: NoMangle overwrites nothing, and asks you when you save.";
/// What Excel writes into our workbook.
pub const SAVED: &[u8] = b"saved in Excel";

pub const PRICE: Did = Did::Changes(Numbers {
    cells: 1,
    added: 0,
    removed: 0,
    columns_in: 0,
    columns_out: 0,
});

// ---- what the session does, without the engine

pub fn note(data: &[u8]) -> Note {
    let how = Open::First {
        system: None,
        letters: None,
        separator: None,
    };
    let table = Table::open(data.to_vec(), how, &Limits::default());
    table.unwrap().note()
}

pub fn sha256(data: &[u8]) -> String {
    note(data).sha256
}

pub fn workbook_of(data: &[u8]) -> Vec<u8> {
    [b"the workbook of ", data].concat()
}

pub fn anew(world: &Program, folder: &mut Folder) -> Result<(PathBuf, bool), NoWorkbook> {
    let csv = folder.card.csv.clone();
    let data = world.read(&csv).map_err(|error| NotKept {
        trouble: world.trouble(&error, &csv),
        path: csv,
    })?;
    let fresh = Fresh {
        data: &data,
        note: &note(&data),
        workbook: &workbook_of(&data),
    };
    Home(world).open(folder, fresh)
}

/// Nobody else has it.
pub fn take(world: &Program, csv: &str) -> Result<Folder, NotKept> {
    Ok(Home(world).take(Path::new(csv))?.unwrap())
}

/// Somebody opens a CSV. When there is something new in the old workbook, she says "Go on with it".
pub fn start(world: &Program, csv: &str) -> Result<(Folder, PathBuf), NoWorkbook> {
    let mut folder = take(world, csv)?;
    folder.load(world)?;
    let path = match folder.old_workbook(world)? {
        Old::NothingNew => anew(world, &mut folder)?.0,
        Old::InExcel | Old::Perhaps(_) => folder.workbook(world).unwrap(),
    };
    Ok((folder, path))
}

/// The same, and she says "Start again from the CSV".
pub fn start_again(world: &Program, csv: &str) -> Result<(Folder, PathBuf), NoWorkbook> {
    let mut folder = take(world, csv)?;
    folder.load(world)?;
    let (path, _) = anew(world, &mut folder)?;
    Ok((folder, path))
}

pub fn rows_of(world: &Program, folder: &Folder, data: &[u8]) -> Result<Rows, NotKept> {
    let (_, opened) = folder.opened(world)?.unwrap();
    let lines = [Some(1), Some(2)];
    Ok(Rows::pack(&sha256(data), &opened.sha256, &lines, vec![]))
}

pub fn write(world: &Program, folder: &mut Folder, data: &[u8]) -> Result<bool, Stopped> {
    let rows = rows_of(world, folder, data).map_err(|why| Stopped {
        stop: Stop::NoBackup,
        why: Some(why.trouble),
    })?;
    let finished = Finished {
        data,
        rows: &rows,
        did: PRICE,
    };
    folder.write(world, &finished)
}

/// Somebody has opened this CSV in the window and has said with which alphabet it was written.
pub fn choose_the_alphabet(pc: &Pc, csv: &str, letters: Alphabet) {
    pc.run(|world| {
        let mut folder = take(&world, csv).unwrap();
        folder.card.letters = Some(letters);
        world.make_folder(&folder.path).unwrap();
        folder.save(&world).unwrap();
    });
}

// ---- PCs to begin with

pub fn pc_with_a_csv() -> Pc {
    let pc = Pc::new();
    pc.write(CSV, ONE);
    pc
}

/// Somebody has worked in the workbook and saved it, and both programs are closed now. Nothing is written into the CSV.
pub fn pc_with_saved_work() -> Pc {
    let pc = pc_with_a_csv();
    pc.run(|world| start(&world, CSV).unwrap());
    pc.clock("2026-12-25T15:00:00");
    pc.write(WORKBOOK, SAVED);
    pc.clock("2026-12-26T09:00:00");
    pc
}

/// Two writings: the CSV holds `THREE`, and there are two versions from before.
pub fn pc_with_versions() -> Pc {
    let pc = pc_with_saved_work();
    pc.run(|world| {
        let (mut folder, _) = start(&world, CSV).unwrap();
        folder.seen(&world, SAVED, true);
        for (clock, data) in [("2026-12-26T09:10:00", TWO), ("2026-12-26T09:20:00", THREE)] {
            pc.clock(clock);
            assert_eq!(write(&world, &mut folder, data), Ok(true));
        }
    });
    pc.clock("2026-12-26T10:00:00");
    pc
}

// ---- what a test looks at

pub fn folder_of(csv: &str) -> PathBuf {
    let files = Path::new(HOME).join("files");
    files.join(names::folder(Path::new(csv), 1))
}

/// The files in the folder of this CSV.
pub fn files_of(pc: &Pc, csv: &str) -> Vec<String> {
    pc.list(folder_of(csv))
}

/// Everything on this PC, with its bytes.
pub fn everything(pc: &Pc) -> BTreeMap<String, Vec<u8>> {
    let files = pc.list("C:/Users").into_iter();
    let with_data = files.map(|name| {
        let data = pc.read(Path::new("C:/Users").join(&name));
        (name, data.unwrap())
    });
    with_data.collect()
}

/// The files that lie in our folder itself, not in one below it.
pub fn on_top(pc: &Pc) -> Vec<String> {
    let mut files = pc.list(HOME);
    files.retain(|name| !name.contains('/'));
    files
}

pub fn is_somewhere(pc: &Pc, data: &[u8]) -> bool {
    everything(pc).values().any(|file| file == data)
}

/// The next morning. Somebody opens this CSV and goes on, or gets a new workbook.
pub fn next_start(pc: &Pc, csv: &str, case: &str) -> (Folder, PathBuf) {
    pc.switch_on();
    pc.clock("2026-12-27T08:00:00");
    let started = pc.run(|world| start(&world, csv)).unwrap();
    started.unwrap_or_else(|why| panic!("{case}: {why:?}"))
}
