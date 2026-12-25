//! `CORE.md`, chapter 5. Writing the workbook

use crate::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Out<'a> {
    pub row: usize,
    pub column: usize,
    pub value: &'a Put,
    pub form: CellForm,
    pub bold: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CellForm {
    General,
    Text,
    Decimals(usize),
}

pub fn cells_of(table: &Table) -> impl Iterator<Item = Out<'_>> {
    std::iter::empty()
} // the vectors compare these, not the bytes of the .xlsx
pub fn sheet_name(file_name: &str) -> String {
    todo!()
}
pub fn right_to_left(table: &Table) -> bool {
    todo!()
}
pub fn write_workbook<W: std::io::Write + std::io::Seek>(
    table: &Table,
    sheet: &str,
    layout: &Layout,
    out: W,
) -> std::io::Result<()> {
    todo!()
}
