//! `CORE.md`, chapter 5. How the columns look

use crate::*;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Layout {
    pub widths: Vec<(usize, f64)>,
    pub hidden: Vec<usize>,
    pub frozen: Option<(usize, usize)>,
} // frozen: columns, rows

pub fn layout_key(table: &Table) -> Option<String> {
    todo!()
}
pub fn layout_of(sheet: &Sheet, now: &[Option<usize>], table: &Table) -> Layout {
    todo!()
}
