//! What NoMangle does after what, and every word it says. Nothing in here knows Windows: everything the PC does stands behind [`World`].
#![forbid(unsafe_code)]
#![allow(unused)] // START: goes away with the last todo!()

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
pub mod order;
pub mod own;
pub mod page;
pub mod pages;
pub mod reasons;
pub mod samples;
pub mod session;
pub mod shape;
pub mod shared;
pub mod start;
pub mod terminal;
pub mod texts;
pub mod world;
