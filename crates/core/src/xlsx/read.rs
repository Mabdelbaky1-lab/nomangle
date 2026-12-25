//! `CORE.md`, chapter 6. Reading the workbook

use crate::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    Number(f64),
    Text(String),
    Bool(bool),
    Error(Option<String>),
    Date(String),
} // Error(None): a formula without a result
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Plain,
    Date,
    Percent,
    Pad,
    Other,
    Mark,
}
#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    pub value: Value,
    pub look: Look,
    pub places: Option<usize>,
    pub formula: Option<String>,
}
pub struct Sheet {
    pub rows: std::collections::BTreeMap<usize, std::collections::BTreeMap<usize, Cell>>,
    pub merged: Vec<((usize, usize), (usize, usize))>,
    pub hidden: std::collections::BTreeSet<usize>,
    pub hidden_columns: std::collections::BTreeSet<usize>,
    pub widths: std::collections::BTreeMap<usize, f64>,
    pub frozen: (usize, usize),
    pub table: bool,
    pub spilled: std::collections::BTreeMap<(usize, usize), usize>, // (row, column) -> row of the formula that filled it
}
pub struct Mark {
    pub name: String,
    pub sheet: Option<usize>,
    pub text: String,
} // one defined name
pub struct Workbook {
    pub sheets: Vec<(String, String)>,
    pub tabs: Vec<Option<usize>>,
    pub marks: Vec<Mark>,
    pub shift: f64,
    pub by_hand: bool, /* and the unpacked parts */
} // tabs: all sheets, None: only a chart
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub csv_bytes: u64,
    pub parts: usize,
    pub unpacked: u64,
    pub string: usize,
    pub cells: usize,
} // tests make them small

impl Workbook {
    pub fn open(data: &[u8], limits: &Limits) -> Result<Workbook, Refused> {
        todo!()
    }
    pub fn sheet(&self, number: usize) -> Result<Sheet, Refused> {
        todo!()
    }
}
pub fn look_of(form: &str) -> (Look, Option<usize>) {
    todo!()
}
pub fn plain_text(text: &str) -> String {
    todo!()
}
