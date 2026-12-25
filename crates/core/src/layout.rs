//! How the columns look: what a person changed about it is there again next time. Chapter 5 of `docs/core.md`.
//!
//! A layout never holds or changes a value.

use serde::{Deserialize, Serialize};

use crate::table::fingerprint;
use crate::*;

/// Only what is not as we made it.
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct Layout {
    pub widths: Vec<(usize, f64)>,
    pub hidden: Vec<usize>,
    /// Columns and rows that stay in place.
    pub frozen: Option<(usize, usize)>,
}

/// The next export has the same titles, but another name and other rows.
pub fn layout_key(table: &Table) -> Option<String> {
    let titles: Vec<_> = table.texts(table.head.filter(|_| table.titles)?).collect();
    Some(fingerprint(titles.join("\u{1f}").as_bytes()))
}

pub fn layout_of(sheet: &Sheet, now: &[Option<usize>], table: &Table) -> Layout {
    let own = own_widths(table);
    let columns = now.iter().enumerate();
    let columns = columns.filter_map(|(column, place)| Some((column, (*place)?)));
    let widths = columns.clone().filter_map(|(column, place)| {
        let width = *sheet.widths.get(&place)?;
        (own.get(column) != Some(&width)).then_some((column, width))
    });
    let hidden = columns
        .clone()
        .filter(|(_, place)| sheet.hidden_columns.contains(place));
    // the sheet counts its places, and a new column may stand between them
    let (places, rows) = sheet.frozen;
    let frozen = (
        columns.clone().filter(|(_, place)| *place < places).count(),
        rows,
    );
    let ours = (0, if table.titles { table.first() } else { 0 });
    Layout {
        widths: widths.collect(),
        hidden: hidden.map(|(column, _)| column).collect(),
        frozen: (frozen != ours).then_some(frozen),
    }
}

/// A column can be as wide as this in Excel.
pub(crate) fn is_width(width: f64) -> bool {
    width > 0.0 && width <= 255.0
}

/// 8 to 45 signs: the longest line in the first 200 rows, and 2 more.
pub(crate) fn own_widths(table: &Table) -> Vec<f64> {
    const LINE_ENDS: [char; 10] = [
        '\n', '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
        '\u{2029}',
    ];
    let mut widths = vec![8; table.width];
    for row in 0..table.rows.len().min(200) {
        for (width, text) in widths.iter_mut().zip(table.texts(row)) {
            let longest = text
                .split(LINE_ENDS)
                .map(|line| line.chars().take(43).count())
                .max()
                .unwrap_or(0);
            *width = longest.saturating_add(2).max(*width);
        }
    }
    widths.into_iter().map(|width| width as f64).collect()
}
