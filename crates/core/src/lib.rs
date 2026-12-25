//! The rules of NoMangle: from a CSV to a workbook, and only the changes back.
//!
//! Nothing in here knows Windows, a window or a word that a person reads.
#![forbid(unsafe_code)]
#![allow(unused)] // START: goes away with the last todo!()

pub mod again;
mod amounts;
pub mod answers;
pub mod changes;
pub mod columns;
pub mod damage;
pub mod days;
pub mod decide;
pub mod desk;
pub mod facts;
pub mod fields;
pub mod forms;
pub mod layout;
pub mod letters;
pub mod number;
pub mod refused;
pub mod review;
pub mod rows;
mod signs;
pub mod table;
pub mod xlsx;

pub use again::*;
pub use answers::*;
pub use changes::*;
pub use columns::*;
pub use damage::*;
pub use days::*;
pub use decide::*;
pub use desk::*;
pub use facts::*;
pub use fields::*;
pub use forms::*;
pub use layout::*;
pub use letters::*;
pub use number::*;
pub use refused::*;
pub use review::*;
pub use rows::*;
pub use table::*;
pub use xlsx::column_letters;
pub use xlsx::looks::*;
pub use xlsx::read::*;
pub use xlsx::write::*;
pub use xlsx::xml::*;
