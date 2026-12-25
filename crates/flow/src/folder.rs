//! The folder of one CSV below `World::home`: what stands in it, and what may be deleted when. `SPEC.md` 7.

use std::path::{Path, PathBuf};

use nomangle_core::{Note, Remembered, Since, Standing};
use serde::{Deserialize, Serialize};

/// Where the window stood last time, in points of the whole desktop. The window asks Windows whether this place still exists.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Place {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// `rows-<16 letters of sha256>.json`: which rows a CSV has that we wrote. Numbers, and the titles of new columns.
/// The CSV on the disk is found by its sha256, so this file can never belong to another version.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Rows {
    pub rules: u32,
    pub sha256: String,
    /// sha256 of the CSV that was opened when this one was written: the numbers in `lines` are its rows. When another one is open now
    /// (the person began anew, and Undo went back further than that), this file says nothing about it: `conflict`, `SPEC.md` 5, rule 7.
    pub opened: String,
    pub lines: Vec<(Option<usize>, usize)>, // first old row and how many follow, or null and how many new ones
    /// One name for each field of the longest row, in the order of the file (new ones from `ColName::new_ones`). Not only for the titles:
    /// a change in a field without a title must be in the list too.
    pub columns: Vec<nomangle_core::ColName>,
}

impl Rows {
    pub fn pack(
        sha256: &str,
        opened: &str,
        lines: &[Option<usize>],
        columns: Vec<nomangle_core::ColName>,
    ) -> Rows {
        let mut runs: Vec<(Option<usize>, usize)> = Vec::new();
        for line in lines {
            match (runs.last_mut(), line) {
                (Some((Some(first), count)), Some(row)) if *first + *count == *row => *count += 1,
                (Some((None, count)), None) => *count += 1,
                _ => runs.push((*line, 1)),
            }
        }
        Rows {
            rules: 1,
            sha256: sha256.into(),
            opened: opened.into(),
            lines: runs,
            columns,
        }
    }
    pub fn lines(&self) -> Vec<Option<usize>> {
        self.lines
            .iter()
            .flat_map(|(first, count)| (0..*count).map(move |n| first.map(|first| first + n)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Rows;

    #[test]
    fn rows_are_packed_and_come_back() {
        for lines in [
            vec![],
            vec![
                Some(0),
                Some(1),
                Some(2),
                None,
                None,
                Some(3),
                Some(5),
                Some(4),
            ],
            vec![None],
            (0..100_000).map(Some).collect(),
        ] {
            let rows = Rows::pack("x", "y", &lines, vec![]);
            assert_eq!(rows.lines(), lines);
            assert_eq!(
                serde_json::from_str::<Rows>(&serde_json::to_string(&rows).unwrap()).unwrap(),
                rows
            );
        }
        assert_eq!(
            Rows::pack(
                "x",
                "y",
                &(0..100_000).map(Some).collect::<Vec<_>>(),
                vec![]
            )
            .lines
            .len(),
            1
        );
    }
}
