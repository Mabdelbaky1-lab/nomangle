//! What NoMangle does after what, and every word it says. Nothing in here knows Windows: everything the PC does stands behind [`World`](world::World), and the
//! tests have a PC in memory in its place.
//!
//! The program for Windows needs these: a [`Session`](session::Session) is one window with one CSV. It gets an [`Event`](session::Event) and answers with
//! [`Act`](session::Act)s, and what the window shows is one [`Page`](page::Page), complete, as data. [`terminal`] does the same for the commands that need no
//! window, [`samples`] has every kind of page with invented data for the pictures, and [`texts`] is the only door to the words in `texts.csv`.
//!
//! All the others are public because the tests look at them one by one. From the PC to the window:
//!
//! - [`own`], [`folder`], [`shared`], [`home`]: what we keep on the PC. The earlier versions of a CSV, its workbook, and what is the same for all files.
//! - [`csv`], [`shape`], [`excerpt`], [`harm`]: a CSV as it lies on the disk. How it is written, with which alphabet, and what Excel alone would do to it.
//! - [`compared`], [`facts`], [`names`], [`order`], [`numbers`]: how the CSV on the disk and the workbook differ, as the engine says it.
//! - [`save`], [`asking`], [`lines`], [`listing`]: one save of the workbook. The questions, and the list of changes.
//! - [`pages`], [`reasons`]: all other windows, and the sentences for everything that can go wrong.
//! - [`start`], [`copies`]: what a person can do before a CSV is open.
//! - [`opening`], [`work`]: from its path to the workbook in Excel, and then the window beside Excel until both are closed.
#![forbid(unsafe_code)]

pub mod asking;
pub mod compared;
pub mod copies;
pub mod csv;
pub mod excerpt;
pub mod facts;
pub mod folder;
pub mod harm;
pub mod home;
pub mod lines;
pub mod listing;
pub mod names;
pub mod numbers;
pub mod opening;
pub mod order;
pub mod own;
pub mod page;
pub mod pages;
pub mod reasons;
pub mod samples;
pub mod save;
pub mod session;
pub mod shape;
pub mod shared;
pub mod start;
pub mod terminal;
pub mod texts;
pub mod work;
pub mod world;
