//! What a person calls a row: by its name, and never only by its number, because that changes when she sorts.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::*;

/// The name of one row: `100002`, and `Example Two`.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Named {
    /// The text of the column in which every row is different.
    pub name: Option<String>,
    /// The text that a person knows, when it stands in another column.
    pub called: Option<String>,
}

/// The names of all rows: for the list, for the questions, and for the rows that wait.
pub struct Names<'a> {
    table: &'a Table,
    key: Option<NameColumn>,
    called: Option<NameColumn>,
    /// What stands in the rows of the sheet now, as the new CSV has it.
    rows: HashMap<usize, &'a [String]>,
}

#[derive(Clone, Copy)]
struct NameColumn {
    /// Its number in the opened CSV.
    old: usize,
    /// Its place in the rows of the new one. `None`: it was deleted.
    now: Option<usize>,
}

impl<'a> Names<'a> {
    pub fn new(review: &'a Review, outcome: &'a Outcome) -> Names<'a> {
        let columns = columns_of(review, outcome);
        let place = |old: usize| NameColumn {
            old,
            now: columns.iter().position(|column| *column == Col::Old(old)),
        };
        let written = outcome.lines.iter();
        let written = written.filter_map(|line| Some((line.row?, line.texts.as_slice())));
        let waiting = outcome.waiting.iter().filter_map(|waiting| match waiting {
            Waiting::Added(added) => Some((added.row, added.cells.as_slice())),
            _ => None,
        });
        let table = &review.table;
        Names {
            table,
            key: review.key.map(place),
            called: name_column(table, table.first()..review.old_count).map(place),
            rows: written.chain(waiting).collect(),
        }
    }

    /// `row`: its place in the sheet. `old_row`: its place in the opened CSV. `changed`: the column that is told about. A name
    /// that stands there already is not said twice.
    pub fn of(&self, row: Option<usize>, old_row: Option<usize>, changed: Option<Col>) -> Named {
        let is_titles = self.table.titles && old_row.is_some() && old_row == self.table.head;
        if is_titles {
            return Named::default();
        }
        let is_said = |called: &NameColumn| {
            self.key.is_some_and(|key| key.old == called.old)
                || changed == Some(Col::Old(called.old))
        };
        let text = |column| self.text(row, old_row, column);
        Named {
            name: self.key.and_then(text),
            called: self.called.filter(|called| !is_said(called)).and_then(text),
        }
    }

    pub fn of_waiting(&self, waiting: &Waiting) -> Named {
        match waiting {
            Waiting::Cell(change) => {
                self.of(Some(change.row), Some(change.old_row), Some(change.column))
            }
            Waiting::Added(added) => self.of(Some(added.row), None, None),
            Waiting::Removed { old_row, .. } => self.of(None, Some(*old_row), None),
        }
    }

    /// As the row is called now, or as it was called when nothing stands there any more.
    fn text(
        &self,
        row: Option<usize>,
        old_row: Option<usize>,
        column: NameColumn,
    ) -> Option<String> {
        let now = || Some(self.rows.get(&row?)?.get(column.now?)?.clone());
        let before = || Some(self.table.text_at(old_row?, column.old).into_owned());
        [now(), before()]
            .into_iter()
            .flatten()
            .find(|text| !text.is_empty())
    }

    /// The columns of the opened CSV that `name` and `called` come from.
    pub fn columns(&self) -> [Option<usize>; 2] {
        [self.key, self.called].map(|column| Some(column?.old))
    }
}

/// The column of the first field in every row of the new CSV, of the second, and so on.
fn columns_of(review: &Review, outcome: &Outcome) -> Vec<Col> {
    let old = review.places.now.iter().enumerate();
    let old = old.filter_map(|(column, place)| Some(((*place)?, Col::Old(column))));
    let new = outcome
        .columns_in
        .iter()
        .map(|place| (*place, Col::New(*place)));
    let mut columns: Vec<(usize, Col)> = old.chain(new).collect();
    columns.sort_unstable();
    columns.into_iter().map(|(_, column)| column).collect()
}

/// Which column says to a person what a row is? The key is exact (0104), but she knows "Example Pen, blue". So: the column of
/// words with the most letters, in which 8 of 10 values are different.
pub fn name_column(table: &Table, rows: Range<usize>) -> Option<usize> {
    let is_filled = |row: &usize| table.texts(*row).any(|text| !text.is_empty());
    let rows: Vec<usize> = rows.filter(is_filled).collect();
    let is_most = |count: usize| count * 10 >= rows.len() * 8;
    let mut names = vec![Lengths::default(); table.width];
    for row in &rows {
        for (names, text) in names.iter_mut().zip(table.texts(*row)) {
            if let Some(letters) = letters_of_name(&text) {
                names.count += 1;
                names.letters += letters.min(40);
            }
        }
    }
    let mut columns: Vec<(usize, Lengths)> = names.into_iter().enumerate().collect();
    columns.retain(|(_, names)| names.count > 0 && names.letters >= 3 * names.count);
    // sorting keeps the order of equals: the first one of the longest
    columns.sort_by(|(_, one), (_, other)| other.compare_average(one));
    let is_different = |column: &usize| {
        let texts = rows.iter().map(|row| table.text_at(*row, *column));
        let names: HashSet<_> = texts
            .filter(|text| letters_of_name(text).is_some())
            .collect();
        is_most(names.len())
    };
    columns
        .into_iter()
        .map(|(column, _)| column)
        .find(is_different)
}

/// The names in one column, and how many letters they have together.
#[derive(Clone, Default)]
struct Lengths {
    count: usize,
    letters: usize,
}

impl Lengths {
    /// Which names are longer? Without a division, so equal is equal.
    fn compare_average(&self, other: &Lengths) -> Ordering {
        (self.letters * other.count).cmp(&(other.letters * self.count))
    }
}

/// How many letters a name has. `None`: more than half of it is something else, or it is the address of a mail or a page.
fn letters_of_name(text: &str) -> Option<usize> {
    let letters = text.chars().filter(|sign| sign.is_alphabetic()).count();
    let is_name =
        letters * 2 > text.chars().count() && !text.contains('@') && !text.contains("://");
    is_name.then_some(letters)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The column with the names, of a file without titles.
    fn names_in(rows: &[&str]) -> Option<usize> {
        let how = Open::First {
            system: None,
            letters: None,
            separator: Some(','),
        };
        let table = Table::open(rows.join("\n").into(), how, &Limits::default()).unwrap();
        assert_eq!(name_column(&table, 0..0), None, "no row, no name");
        name_column(&table, 0..rows.len())
    }

    #[test]
    fn a_row_is_called_by_the_words_that_a_person_knows() {
        let orders = [
            "100001,Example Pen,open,info@example.com",
            "100002,Example Cup,open,shop@example.com",
            "100003,Example Bag,sent,post@example.com",
        ];
        assert_eq!(names_in(&orders), Some(1));
        assert_eq!(names_in(&["1,قلم أزرق", "2,كوب أبيض"]), Some(1));
        assert_eq!(names_in(&["1,2.50", "2,0.99"]), None);
        assert_eq!(names_in(&["a@example.com", "b@example.com"]), None);
        assert_eq!(
            names_in(&["https://example.com/pen", "https://example.com/cup"]),
            None
        );
    }

    #[test]
    fn the_longest_names_count_and_the_first_of_equals() {
        assert_eq!(names_in(&["pen,Example Pen", "cup,Example Cup"]), Some(1));
        assert_eq!(names_in(&["Example Pen,pen", "Example Cup,cup"]), Some(0));
        assert_eq!(names_in(&["pen,cup", "bag,map"]), Some(0));
        assert_eq!(names_in(&["ab,1", "cd,2"]), None, "three letters at least");
        assert_eq!(names_in(&["abc,1", "def,2"]), Some(0));
        assert_eq!(
            names_in(&["abc 12,1", "def 34,2"]),
            None,
            "half of it is no letter"
        );
        assert_eq!(names_in(&["abcd 12,1", "defg 34,2"]), Some(0));
        let long = |one: usize, other: usize| format!("{},{}", "a".repeat(one), "b".repeat(other));
        assert_eq!(names_in(&[&long(39, 40)]), Some(1));
        assert_eq!(
            names_in(&[&long(40, 90)]),
            Some(0),
            "more than 40 letters say no more"
        );
    }

    #[test]
    fn eight_of_ten_rows_have_a_name_and_eight_names_are_different() {
        // one letter is one row, and a dot is a row without a name
        let find = |letters: &str| {
            let row = |(row, letter)| match letter {
                '.' => format!("{row},"),
                letter => format!("{row},Example {letter}"),
            };
            let rows: Vec<String> = letters.chars().enumerate().map(row).collect();
            names_in(&rows.iter().map(String::as_str).collect::<Vec<_>>())
        };
        assert_eq!(find("abcdefgh.."), Some(1));
        assert_eq!(find("abcdefg..."), None);
        assert_eq!(find("abcdefghhh"), Some(1));
        assert_eq!(find("abcdefgggg"), None);
    }

    #[test]
    fn the_average_length_counts_and_not_all_letters_together() {
        let rows = [
            "Examples ab,Example ab",
            "Examples cd,Example cd",
            "Examples ef,Example ef",
            "Examples gh,Example gh",
            ",Example ij",
        ];
        assert_eq!(names_in(&rows), Some(0));
    }

    #[test]
    fn an_empty_row_is_no_row_without_a_name() {
        let rows = ["1,Example Pen", ",", ",", "2,Example Cup"];
        assert_eq!(names_in(&rows), Some(1));
    }
}
