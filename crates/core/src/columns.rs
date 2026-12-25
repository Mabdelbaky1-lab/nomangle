//! `CORE.md`, chapter 7. Which column is which

use crate::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Allowed {
    pub deleted: bool,
    pub moved: bool,
} // both false in version 1
pub struct Places {
    pub sheet: usize,
    pub now: Vec<Option<usize>>,
} // now[old column]: its column now, None: deleted
pub fn find_places(book: &Workbook, table: &Table, allowed: Allowed) -> Result<Places, Refused> {
    todo!()
}
