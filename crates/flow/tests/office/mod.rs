//! A person at work: she opens a CSV, types in Excel, saves, and presses what stands in our window. The engine is the real one, and only Excel is played.
#![allow(dead_code)] // every test file uses other parts of it

use std::path::{Path, PathBuf};

use nomangle_core::Table;
use nomangle_flow::page::id;
use nomangle_flow::session::{Act, Event};
use nomangle_flow::texts::unframed;
use nomangle_flow::world::Lang;
use serde_json::{Value, json};

use crate::fake::{EXCEL, HOME, Hold, Pc};
use crate::real::{common, excel};
use crate::window::Window;
use crate::work::{CSV, folder_of};

/// A shop with rows that can be known again.
pub const SHOP: &str =
    "no,name,price\r\n0417,Olive oil,3.00\r\n0418,Oat milk,4.00\r\n0419,Rye bread,5.00\r\n";

pub fn pc_with(csv: &str) -> Pc {
    let pc = Pc::new();
    pc.write(CSV, csv);
    pc
}

/// Two people know nothing of each other: the one at the PC, and the program. So both parts can be looked at alone.
pub struct Office {
    pub pc: Pc,
    pub window: Window,
    /// The CSV as it was opened for this workbook.
    pub opened: Vec<u8>,
    /// The file that Excel was asked to open.
    pub workbook: PathBuf,
}

impl Office {
    /// A double click on a CSV, and Excel shows it.
    pub fn open(pc: &Pc, csv: &str) -> Office {
        Office::open_in(pc, csv, None)
    }

    pub fn open_in(pc: &Pc, csv: &str, lang: Option<Lang>) -> Office {
        Office::of(pc, csv, Window::open(pc.start(), csv, lang))
    }

    /// The same for a window that has asked Excel to open this CSV a moment ago, or has found it there.
    pub fn of(pc: &Pc, csv: &str, window: Window) -> Office {
        let opened = pc.read(folder_of(csv).join("original.csv"));
        let mut office = Office {
            pc: pc.clone(),
            opened: opened.expect("an open CSV"),
            workbook: watched(&window.acts).expect("a workbook to look at"),
            window,
        };
        office.excel_opens();
        office
    }

    /// Excel has the file that we have named, and we look at it for the first time.
    pub fn excel_opens(&mut self) {
        if asked_for(&self.window.acts).is_some() {
            self.pc.open(&self.workbook, EXCEL, Hold::Firm);
        }
        self.window.on(Event::Look);
    }

    /// Our window goes, and Excel stays.
    pub fn closes_early(&mut self) {
        self.window.close();
        assert_eq!(self.name(), "close-early");
        self.window.press(id::ANSWER);
        assert!(self.window.end.is_some());
    }

    // ---- in Excel

    /// She types into these cells and saves: row and column from 1, as Excel counts them. All others stand there as we have put them.
    pub fn types(&mut self, cells: &[(usize, usize, Value)]) {
        let workbook = typed(&self.table(), cells);
        self.saves(workbook);
    }

    /// She has made this of the rows, in the short form of `excel::after_work`.
    pub fn makes(&mut self, sheet: &[Value]) {
        let table = self.table();
        self.saves(excel::after_work(&table, sheet, &excel::unmoved(&table)));
    }

    pub fn saves(&mut self, workbook: Vec<u8>) {
        self.pc.save_in_excel(&self.workbook, &workbook);
        self.window.on(Event::Saved(workbook));
    }

    pub fn closes_excel(&mut self) {
        self.pc.close(&self.workbook);
        self.window.on(Event::Closed);
    }

    /// The person saves, and our window has not heard of it yet.
    pub fn saves_unheard(&self, workbook: &[u8]) {
        self.pc.save_in_excel(&self.workbook, workbook);
    }

    /// The workbook begins with this CSV.
    pub fn table(&self) -> Table {
        let table = common::table(&self.opened).map_err(|why| why.code());
        table.unwrap()
    }

    // ---- in our window

    pub fn writes(&mut self) {
        self.window.press(id::MAIN);
    }

    pub fn name(&self) -> &'static str {
        self.window.page.name
    }

    /// The question of a window that closes, or that of the CSV: any sentence of the page that begins like this.
    pub fn says(&self, beginning: &str) -> bool {
        let lines = self.window.lines();
        lines.iter().any(|line| line.starts_with(beginning))
    }

    /// The list, line by line, as a person reads it.
    pub fn list(&self) -> Vec<String> {
        let rows = self.window.rows().into_iter();
        rows.map(|cells| unframed(&cells.join(" | "))).collect()
    }

    // ---- on the PC

    pub fn text(&self, path: impl AsRef<Path>) -> String {
        String::from_utf8(self.pc.read(path).unwrap()).unwrap()
    }

    /// What the log says, without the times.
    pub fn log(&self) -> Vec<String> {
        log_of(&self.pc)
    }
}

pub fn log_of(pc: &Pc) -> Vec<String> {
    let log = pc.read(Path::new(HOME).join("log.txt")).unwrap_or_default();
    let log = String::from_utf8(log).unwrap();
    let lines = log.lines();
    lines.map(|line| line[20..].to_owned()).collect()
}

/// The workbook that Excel was asked to open, when it was asked.
pub fn asked_for(acts: &[Act]) -> Option<PathBuf> {
    acts.iter().find_map(|act| match act {
        Act::OpenInExcel(path) => Some(path.clone()),
        _ => None,
    })
}

/// The workbook that we want to hear of.
fn watched(acts: &[Act]) -> Option<PathBuf> {
    acts.iter().find_map(|act| match act {
        Act::Watch(path) => Some(path.clone()),
        _ => None,
    })
}

/// Our workbook for this CSV with other values in some cells, as Excel saves it.
pub fn typed(table: &Table, cells: &[(usize, usize, Value)]) -> Vec<u8> {
    let row = |row: usize| {
        let own = cells.iter().filter(|(at, ..)| *at == row);
        let own = own.map(|(_, column, cell)| (column.to_string(), cell.clone()));
        json!([row, own.collect::<serde_json::Map<_, _>>()])
    };
    let sheet: Vec<Value> = (1..=table.rows.len()).map(row).collect();
    excel::after_work(table, &sheet, &excel::unmoved(table))
}

/// A number, as a person types it into a cell with two places.
pub fn price(number: &str) -> Value {
    json!(["n", number, "", 2])
}
