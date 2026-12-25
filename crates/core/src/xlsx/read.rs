//! `CORE.md`, chapter 6. Reading the workbook

use std::sync::Arc;

use crate::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    Number(f64),
    Text(Arc<str>),
    Bool(bool),
    /// `None`: a formula without a result.
    Error(Option<Arc<str>>),
    /// A day as text: `2026-12-24T00:00:00`.
    Date(Arc<str>),
}

/// A filled cell of the workbook.
#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    pub value: Value,
    pub look: Look,
    /// Decimals of a plain form, digits of a pad. `None`: the form does not say.
    pub places: Option<u8>,
    pub formula: Option<Arc<str>>,
}

impl Cell {
    /// A cell in which a person typed this text.
    pub(crate) fn typed(text: &str, look: Look) -> Cell {
        Cell {
            value: Value::Text(text.into()),
            look,
            places: None,
            formula: None,
        }
    }

    /// How many decimals a number shows.
    pub(crate) fn shown_places(&self) -> Option<usize> {
        let is_plain = matches!(self.value, Value::Number(_)) && self.look == Look::Plain;
        self.places.filter(|_| is_plain).map(usize::from)
    }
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

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            csv_bytes: 256 << 20,
            parts: 10_000,
            unpacked: 2 << 30,
            string: 1 << 20,
            cells: 30_000_000,
        }
    }
}

impl Workbook {
    pub fn open(data: &[u8], limits: &Limits) -> Result<Workbook, Refused> {
        todo!()
    }
    pub fn sheet(&self, number: usize) -> Result<Sheet, Refused> {
        todo!()
    }
}
