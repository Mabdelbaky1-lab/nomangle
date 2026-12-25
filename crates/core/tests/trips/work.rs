//! Random work in Excel, and what may come out of every cell that was touched.

use std::collections::BTreeMap;

use nomangle_core::{Put, Table};
use serde_json::{Value, json};

use crate::common::Dice;
use crate::file::{File, Kind, chance, one_of};

/// What must stand in the CSV when the person was not asked about a cell.
#[derive(Clone, PartialEq, Debug)]
pub enum Want {
    /// The old text with every sign. The person did not touch the cell, or only Excel did.
    Old,
    Text(String),
    /// This number. Only its column can say how many decimals it gets.
    Number(f64),
    /// Nobody can know what was meant: there must be a question.
    Ask,
}

#[derive(Clone, Debug)]
pub struct Typed {
    /// In the short form of `vectors/README.md`. `null`: emptied.
    pub cell: Value,
    pub want: Want,
}

#[derive(Clone, Debug)]
pub struct Row {
    /// The row of the CSV that the person sees here. `None`: a new one.
    pub old: Option<usize>,
    /// By their place in the sheet.
    pub typed: BTreeMap<usize, Typed>,
}

pub struct Work {
    /// The columns of the sheet from left to right, each with its number in the CSV. `None`: a new one.
    pub columns: Vec<Option<usize>>,
    pub rows: Vec<Row>,
    pub is_moved: bool,
}

/// What a person sees of a column in Excel.
struct Column {
    kind: Kind,
    has_texts: bool,
    /// We have put its values into the workbook as numbers.
    is_number: bool,
    /// All its numbers have this many decimals.
    decimals: Option<usize>,
}

impl Column {
    fn new(file: &File, table: &Table, column: usize) -> Column {
        let below = file.texts.iter().skip(table.first());
        let texts = below.filter_map(|row| row.get(column).filter(|text| !text.is_empty()));
        let mut decimals = texts.clone().map(|text| {
            text.parse::<f64>().ok()?;
            Some(text.split_once('.').map_or(0, |(_, part)| part.len()))
        });
        let first = decimals.next().flatten();
        Column {
            kind: file.kinds.get(column).copied().unwrap_or(Kind::Name),
            has_texts: texts.count() > 0,
            is_number: table.forms[column].number,
            decimals: first.filter(|_| decimals.all(|other| other == first)),
        }
    }

    /// Something that a person types, pastes, or gets out of a formula.
    fn typed(&self, dice: &mut Dice) -> Typed {
        match dice.below(9) {
            0 => Typed {
                cell: Value::Null,
                want: Want::Text(String::new()),
            },
            1 => self.day(dice),
            2 => {
                let error = one_of(dice, &[Some("#DIV/0!"), Some("#VALUE!"), None]);
                Typed {
                    cell: json!(["e", error, "", null, "A1/0"]),
                    want: Want::Ask,
                }
            }
            3 => {
                // Excel has already lost the last digits of such a number
                let number = 10_u64.pow(15) + dice.next() % 10_u64.pow(17);
                Typed {
                    cell: json!(["n", number.to_string()]),
                    want: Want::Ask,
                }
            }
            4 | 5 => self.number(dice),
            _ => self.text(dice),
        }
    }

    /// `5-5` becomes a day in Excel.
    fn day(&self, dice: &mut Dice) -> Typed {
        const FIRST_OF_2026: usize = 46_023;
        const BEFORE: [usize; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
        let (month, day) = (dice.below(12), dice.below(28));
        let number = FIRST_OF_2026 + BEFORE[month] + day;
        let is_right_here = self.kind == Kind::Day && self.has_texts;
        Typed {
            cell: json!(["n", number.to_string(), "date"]),
            want: if is_right_here {
                Want::Text(format!("2026-{:02}-{:02}", month + 1, day + 1))
            } else {
                Want::Ask
            },
        }
    }

    fn number(&self, dice: &mut Dice) -> Typed {
        let decimals = self.decimals.filter(|_| self.is_number);
        let places = decimals.unwrap_or(dice.below(3));
        let digits = 1 + dice.below(10_000);
        let one = 10_usize.pow(places as u32);
        let text = match places {
            0 => digits.to_string(),
            _ => format!("{}.{:0places$}", digits / one, digits % one),
        };
        let number: f64 = text.parse().unwrap();
        let formula = chance(dice, 20).then_some("A1*2");
        let is_other = matches!(
            self.kind,
            Kind::Phone | Kind::Day | Kind::Comma | Kind::Plus | Kind::Long
        );
        Typed {
            cell: json!(["n", number.to_string(), "", decimals, formula]),
            want: match decimals {
                Some(_) => Want::Text(text),
                None if is_other && self.has_texts => Want::Ask,
                None => Want::Number(number),
            },
        }
    }

    fn text(&self, dice: &mut Dice) -> Typed {
        let text = match dice.below(8) {
            0 => format!("new {}", dice.below(99)),
            place => [
                "new",
                "Example \"Two\", new",
                "0501",
                "1-3",
                "x\ny",
                "مثال",
                " new ",
            ][place - 1]
                .into(),
        };
        let look = if chance(dice, 15) { "mark" } else { "" };
        let is_other = self.is_number || self.kind == Kind::Day && self.has_texts;
        Typed {
            cell: json!(["s", text, look]),
            want: if is_other {
                Want::Ask
            } else {
                Want::Text(text)
            },
        }
    }
}

impl Work {
    pub fn random(dice: &mut Dice, file: &File, table: &Table) -> Work {
        let is_filled =
            |row: &usize| (0..table.width).any(|column| table.put(*row, column) != Put::Empty);
        let count = (0..table.rows.len())
            .rfind(is_filled)
            .map_or(0, |last| last + 1);
        let row = |row| Row {
            old: Some(row),
            typed: BTreeMap::new(),
        };
        let mut work = Work {
            columns: (0..table.width).map(Some).collect(),
            rows: (0..count).map(row).collect(),
            is_moved: false,
        };
        let first = table.first().min(count);
        if chance(dice, 30) {
            work.move_rows(dice, file, first);
        }
        if chance(dice, 25) {
            work.change_columns(dice, first);
        }
        for _ in 0..one_of(dice, &[0, 0, 0, 1, 2]) {
            if work.rows.len() > first + 1 {
                work.rows
                    .remove(first + dice.below(work.rows.len() - first));
            }
        }
        if chance(dice, 7) {
            work.turn_a_column(dice, table, first);
        }
        work.type_into_cells(
            dice,
            &(0..table.width)
                .map(|column| Column::new(file, table, column))
                .collect::<Vec<_>>(),
            file,
            first,
        );
        work
    }

    /// Sorted by a column as Excel does it, or by hand.
    fn move_rows(&mut self, dice: &mut Dice, file: &File, first: usize) {
        let body = &mut self.rows[first..];
        if chance(dice, 50) {
            for place in (1..body.len()).rev() {
                body.swap(place, dice.below(place + 1));
            }
        } else {
            let column = dice.below(self.columns.len());
            body.sort_by_key(|row| row.old.and_then(|old| file.texts[old].get(column)));
        }
        self.is_moved = !body.is_sorted_by_key(|row| row.old);
    }

    fn change_columns(&mut self, dice: &mut Dice, first: usize) {
        for _ in 0..one_of(dice, &[1, 1, 2, 2, 3, 4]) {
            let place = dice.below(self.columns.len());
            match dice.below(4) {
                0 => self.columns.insert(place, None),
                1 => self.columns.push(None),
                2 => {
                    let column = self.columns.remove(place);
                    self.columns
                        .insert(dice.below(self.columns.len() + 1), column);
                }
                _ if self.columns.iter().flatten().count() > 1 => drop(self.columns.remove(place)),
                _ => {}
            }
        }
        for place in 0..self.columns.len() {
            // an empty column between the others says nothing
            if self.columns[place].is_none() && chance(dice, 75) {
                for number in 0..self.rows.len() {
                    if chance(dice, if number + 1 == first { 90 } else { 60 }) {
                        let text = one_of(dice, &["yes", "M", "size 4", "a, \"b\"", "0501"]);
                        let cell = json!(["s", text]);
                        let typed = Typed {
                            cell,
                            want: Want::Text(text.into()),
                        };
                        self.rows[number].typed.insert(place, typed);
                    }
                }
            }
        }
    }

    /// "Convert to number", or the form Text for a whole column: Excel changes every cell, and the person no value.
    fn turn_a_column(&mut self, dice: &mut Dice, table: &Table, first: usize) {
        let place = dice.below(self.columns.len());
        let Some(column) = self.columns[place] else {
            return;
        };
        for row in &mut self.rows[first..] {
            let Some(old) = row.old else { continue };
            let cell = match table.put(old, column) {
                Put::Number(number) => json!(["s", number.to_string()]),
                Put::Text(text) => match text.replace(',', ".").parse::<f64>() {
                    Ok(number) if number.abs() < 1e15 => json!(["n", number.to_string()]),
                    _ => continue,
                },
                Put::Empty => continue,
            };
            row.typed.insert(
                place,
                Typed {
                    cell,
                    want: Want::Old,
                },
            );
        }
    }

    fn type_into_cells(&mut self, dice: &mut Dice, columns: &[Column], file: &File, first: usize) {
        let places: Vec<(usize, usize)> = (self.columns.iter().enumerate())
            .filter_map(|(place, column)| Some((place, (*column)?)))
            .collect();
        let count = self.rows.len() - first;
        for _ in 0..one_of(dice, &[0, 1, 1, 2, 3, 5]) {
            let (place, column) = one_of(dice, &places);
            if count > 0 {
                let row = &mut self.rows[first + dice.below(count)];
                let is_there = row.old.is_some_and(|old| column < file.texts[old].len());
                if is_there || chance(dice, 30) {
                    row.typed.insert(place, columns[column].typed(dice));
                }
            }
        }
        // another row is typed over this one
        if count > 0 && chance(dice, 15) {
            let row = first + dice.below(count);
            for (place, column) in &places {
                if chance(dice, 90) {
                    self.rows[row]
                        .typed
                        .insert(*place, columns[*column].typed(dice));
                }
            }
        }
        for _ in 0..one_of(dice, &[0, 0, 1, 2]) {
            let mut typed = BTreeMap::new();
            for (place, column) in &places {
                if chance(dice, 80) {
                    typed.insert(*place, columns[*column].typed(dice));
                }
            }
            typed.retain(|_, typed| !typed.cell.is_null());
            if !typed.is_empty() {
                let count = self.rows.len();
                let to = if chance(dice, 50) {
                    count
                } else {
                    first + dice.below(count - first + 1)
                };
                self.rows.insert(to, Row { old: None, typed });
            }
        }
    }

    /// The sheet in the short form of `vectors/README.md`.
    pub fn sheet(&self) -> Vec<Value> {
        let row = |row: &Row| {
            let typed = row
                .typed
                .iter()
                .map(|(place, typed)| ((place + 1).to_string(), typed.cell.clone()));
            json!([
                row.old.map(|old| old + 1),
                typed.collect::<serde_json::Map<_, _>>()
            ])
        };
        self.rows.iter().map(row).collect()
    }

    /// Where every column of the CSV stands now.
    pub fn places(&self, width: usize) -> Vec<Option<usize>> {
        let place = |column| self.columns.iter().position(|other| *other == Some(column));
        (0..width).map(place).collect()
    }
}
