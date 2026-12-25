//! How much a writing changes: for the headline, the button, the list of versions and the log. Never a value, never a name.

use nomangle_core::Since;
use serde::{Deserialize, Serialize};

use crate::texts::Words;
use crate::world::Moment;

/// Between two states of one CSV.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Numbers {
    pub cells: usize,
    pub added: usize,
    pub removed: usize,
    pub columns_in: usize,
    pub columns_out: usize,
}

impl Numbers {
    pub fn of(since: &Since) -> Numbers {
        Numbers {
            cells: since.changed.len(),
            added: since.added.len(),
            removed: since.removed.len(),
            columns_in: since.columns_in.len(),
            columns_out: since.columns_out.len(),
        }
    }

    /// What the main button counts. A column is one change, not one for each of its cells.
    pub fn all(self) -> usize {
        self.cells + self.added + self.removed + self.columns_in + self.columns_out
    }

    /// `3 cells changed`, `1 row added`: only what is there, in the order of a headline.
    pub fn parts(self, w: Words) -> Vec<String> {
        [
            ("part.cells", self.cells),
            ("part.added", self.added),
            ("part.removed", self.removed),
            ("part.columns", self.columns_in),
            ("part.columns-out", self.columns_out),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(key, n)| w.n(key, n))
        .collect()
    }
}

/// What one writing has done.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Did {
    Changes(Numbers),
    /// Nothing but the order of the rows was new.
    Order,
    /// It brought an earlier version back.
    Back,
}

/// Stands beside every backup, as one line of JSON in `Backup::about`: which writing has taken the place of this version.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct About {
    pub at: Moment,
    pub did: Did,
    /// When the CSV was opened for the workbook from which this writing came. The very first version is known by it.
    pub opened: Moment,
}

impl About {
    /// `None`: a version that another program wrote, or a line that nobody can read. The version is good all the same.
    pub fn read(line: Option<&str>) -> Option<About> {
        serde_json::from_str(line?).ok()
    }

    pub fn line(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Lang;

    #[test]
    fn only_what_is_there_is_said() {
        let some = Numbers {
            cells: 2,
            columns_out: 1,
            ..Numbers::default()
        };
        assert_eq!(some.all(), 3);
        assert_eq!(
            some.parts(Words(Lang::En)),
            ["2 cells changed", "1 column removed"]
        );
        assert!(Numbers::default().parts(Words(Lang::Ar)).is_empty());
    }

    #[test]
    fn a_version_keeps_what_took_its_place() {
        let at: Moment = "2026-12-25T07:14:05".parse().unwrap();
        for did in [
            Did::Order,
            Did::Back,
            Did::Changes(Numbers {
                cells: 3,
                added: 1,
                ..Numbers::default()
            }),
        ] {
            let about = About {
                at,
                did,
                opened: at,
            };
            let line = about.line().unwrap();
            assert_eq!(About::read(Some(&line)), Some(about), "{line}");
        }
        assert_eq!(About::read(Some("3 changes, 14:32")), None);
        assert_eq!(About::read(None), None);
    }
}
