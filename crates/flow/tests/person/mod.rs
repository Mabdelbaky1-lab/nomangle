//! A person at her sheet: what she types, and what must stand in the CSV for it. All of it is so simple that it can be known without the engine.

use std::collections::BTreeMap;
use std::fmt;
use std::rc::Rc;

use nomangle_flow::page::{Cell, List, Row, RowKind};
use nomangle_flow::texts::Words;
use nomangle_flow::world::Lang;
use serde_json::{Map, Value, json};

use crate::real::common::{self, Dice};
use crate::real::excel;

/// One row of the shop: number, name, price and stock.
pub type Texts = [String; 4];

const TITLES: [&str; 4] = ["no", "name", "price", "stock"];
const NUMBER: usize = 0;
const NAME: usize = 1;
const PRICE: usize = 2;
const STOCK: usize = 3;

/// What Excel makes of 14-5, and what the program writes when she says that this is right.
const DAY: &str = "46156";
const DAY_AS_TEXT: &str = "2026-05-14";

pub fn shop(rows: usize) -> String {
    let row = |row: usize| format!("{:04},Item {row},{}.00,{row}\r\n", 100 + row, 3 + row % 5);
    let titles = TITLES.join(",") + "\r\n";
    (1..=rows).fold(titles, |csv, at| csv + &row(at))
}

/// The rows below the titles. `None`: this file is not one of the shop.
fn rows_of(csv: &[u8]) -> Option<Vec<Texts>> {
    let mut lines = std::str::from_utf8(csv).ok()?.lines();
    let is_shop = lines.next()? == TITLES.join(",");
    let texts = |line: &str| -> Option<Texts> {
        let texts: Vec<String> = line.split(',').map(str::to_owned).collect();
        texts.try_into().ok()
    };
    lines.map(texts).collect::<Option<_>>().filter(|_| is_shop)
}

#[derive(Clone, Debug)]
struct Line {
    /// Its row in the CSV that was opened, as Excel counts it. `None`: a new one.
    opened: Option<usize>,
    /// What must stand in the CSV.
    texts: Texts,
    typed: BTreeMap<usize, Value>,
    /// Excel has made a date of the price. Only she knows what is right.
    is_unclear: bool,
    /// It was deleted for a while. When such a row waits for an answer, others wait too, and what stands in the file is no longer simple.
    was_gone: bool,
}

impl Line {
    fn opened(row: usize, texts: &Texts) -> Line {
        Line {
            opened: Some(row),
            texts: texts.clone(),
            typed: BTreeMap::new(),
            is_unclear: false,
            was_gone: false,
        }
    }

    fn types(&mut self, column: usize, text: String, cell: Value) {
        self.texts[column] = text;
        self.typed.insert(column, cell);
        self.is_unclear &= column != PRICE;
    }

    fn short(&self) -> Value {
        let cells = self.typed.iter();
        let cells = cells.map(|(column, cell)| ((column + 1).to_string(), cell.clone()));
        json!([self.opened, cells.collect::<Map<_, _>>()])
    }
}

/// The workbook as it stands in Excel.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// The CSV that it was made of, and its rows without the titles.
    csv: Rc<Vec<u8>>,
    opened: Rc<Vec<Texts>>,
    lines: Vec<Line>,
}

impl Sheet {
    /// A new workbook for this CSV.
    pub fn of(csv: &[u8]) -> Option<Sheet> {
        let opened = rows_of(csv)?;
        let lines = opened.iter().zip(2..);
        Some(Sheet {
            lines: lines.map(|(texts, row)| Line::opened(row, texts)).collect(),
            csv: Rc::new(csv.to_vec()),
            opened: Rc::new(opened),
        })
    }

    /// The file that Excel makes of it.
    pub fn workbook(&self) -> Vec<u8> {
        let table = common::table(&self.csv).map_err(|why| why.code()).unwrap();
        let rows = self.lines.iter().map(Line::short);
        let sheet: Vec<Value> = [json!(1)].into_iter().chain(rows).collect();
        excel::after_work(&table, &sheet, &excel::unmoved(&table))
    }

    /// She types 3.5, and the column shows 3.50.
    pub fn costs(&mut self, at: usize, number: &str) {
        let price = json!(["n", number, "", 2]);
        self.lines[at].types(PRICE, format!("{number}0"), price);
    }

    /// One thing that people do. `count`: no two new names and numbers are the same.
    pub fn works(&mut self, dice: &mut Dice, count: &mut usize) {
        *count += 1;
        let at = dice.below(self.lines.len());
        match dice.below(12) {
            0..=3 => self.costs(at, &format!("{}.{}", 1 + dice.below(9), 1 + dice.below(9))),
            4 => {
                let number = dice.below(500).to_string();
                self.lines[at].types(STOCK, number.clone(), json!(["n", number]));
            }
            5 => {
                let name = format!("Thing {count}");
                self.lines[at].types(NAME, name.clone(), json!(["s", name]));
            }
            6 if !self.lines[at].was_gone && self.lines[at].opened.is_some() => {
                let line = &mut self.lines[at];
                line.typed.insert(PRICE, json!(["n", DAY, "date"]));
                line.is_unclear = true;
            }
            7 if self.lines.len() > 4 => {
                self.lines.remove(at);
            }
            8 => self.lines.insert(at, new_line(*count)),
            9 => {
                let line = self.lines.remove(at);
                let to = dice.below(self.lines.len());
                self.lines.insert(to, line);
            }
            10 => self.lines.sort_by(|one, other| {
                let price = |line: &Line| line.texts[PRICE].parse::<f64>();
                let price = |line| price(line).unwrap_or_default(); // a day, or nothing
                price(other).total_cmp(&price(one))
            }),
            _ => self.brings_one_back(at),
        }
    }

    /// A row that she has deleted, or one that she has changed.
    fn brings_one_back(&mut self, at: usize) {
        let is_there = |row: &usize| self.lines.iter().any(|line| line.opened == Some(*row));
        let gone = (2..self.opened.len() + 2).find(|row| !is_there(row));
        if let Some(row) = gone {
            let line = Line::opened(row, &self.opened[row - 2]);
            self.lines.insert(
                at,
                Line {
                    was_gone: true,
                    ..line
                },
            );
        } else if let Some(row) = self.lines[at].opened {
            let was_gone = self.lines[at].was_gone;
            let line = Line::opened(row, &self.opened[row - 2]);
            self.lines[at] = Line { was_gone, ..line };
        }
    }

    /// Only the number of a row is still the same, so nobody can be sure that it is the old one. It is asked, and until then no row comes or goes.
    fn is_in_doubt(&self) -> bool {
        let is_new = |line: &Line| line.opened.is_some() && line.typed.len() > 2;
        self.lines.iter().any(is_new)
    }

    /// A new row with the price of one that is gone looks like that one with another number and name. When the column has a day too, nobody knows how a
    /// price is written there. Then this is asked, and the rest of the row waits with it.
    fn looks_typed_over(&self, before: &[Texts]) -> bool {
        let has_a_day = before.iter().any(|row| row[PRICE] == DAY_AS_TEXT);
        let is_gone = |row: &&Texts| {
            let mut lines = self.lines.iter();
            lines.all(|line| line.texts[NUMBER] != row[NUMBER])
        };
        let mut gone = before.iter().filter(is_gone);
        let is_new = |price: &String| {
            let mut new = self.lines.iter().filter(|line| line.opened.is_none());
            new.any(|line| line.texts[PRICE] == *price)
        };
        has_a_day && gone.any(|row| is_new(&row[PRICE]))
    }

    /// Does this CSV hold what stands in the sheet, and nothing else? `before`: what the file was. A row with a question in it may still be as it was there.
    pub fn is_in(&self, csv: &[u8], before: &[u8]) -> bool {
        let Some(mut rows) = rows_of(csv) else {
            return false;
        };
        let before = rows_of(before).unwrap_or_default();
        if self.is_in_doubt() || self.looks_typed_over(&before) {
            let old = |row: &Texts| before.contains(row) || self.opened.contains(row);
            let hers = |row| {
                self.lines
                    .iter()
                    .any(|line| self.is_right(line, row, &before))
            };
            return rows.iter().all(|row| old(row) || hers(row));
        }
        let is_there = |line: &Line| {
            let place = rows
                .iter()
                .position(|row| self.is_right(line, row, &before));
            place.map(|place| rows.remove(place)).is_some()
        };
        self.lines.iter().all(is_there) && rows.is_empty()
    }

    fn is_right(&self, line: &Line, row: &Texts, before: &[Texts]) -> bool {
        let number = &line.texts[NUMBER];
        let others = before.iter().chain(&*self.opened);
        let others: Vec<&Texts> = others.filter(|row| row[NUMBER] == *number).collect();
        let may_be = |column: usize, text: &String| {
            let is_old = others.iter().any(|row| row[column] == *text);
            is_old || (column == PRICE && [DAY_AS_TEXT, ""].contains(&&**text))
        };
        let mut cells = row.iter().enumerate();
        cells.all(|(column, text)| {
            *text == line.texts[column] || (line.is_unclear && may_be(column, text))
        })
    }
}

impl Sheet {
    /// Is `new` the old CSV with every change of this list, and nothing else? `may_move`: she has asked for the order of the sheet.
    pub fn is_as_listed(
        &self,
        old: &[u8],
        new: &[u8],
        list: &List,
        may_move: bool,
    ) -> Result<(), String> {
        let (old, new) = rows_of(old).zip(rows_of(new)).ok_or("no shop")?;
        let must = sorted(self.with_the_list(old.clone(), list)?);
        let is = sorted(new.clone());
        if must != is {
            return Err(format!("the list says {must:?}, and the CSV has {is:?}"));
        }
        let mut sheet: Vec<Texts> = self.lines.iter().map(|line| line.texts.clone()).collect();
        for line in parts(list)
            .0
            .iter()
            .filter(|line| is_about_the_number(line))
        {
            // while this waits for an answer, the row has the old number in the CSV
            let at = self.at(&line.cells[0])?;
            sheet[at][NUMBER] = all(&line.cells[3]);
        }
        let order = self.order(&new, &old);
        let is_right = self.is_in_doubt() // then it can be an old one that goes and a new one that comes
            || order == self.order(&old, &new)
            || (may_move && order == self.order(&sheet, &old));
        is_right
            .then_some(())
            .ok_or(format!("the order is {order:?}"))
    }

    /// Which row stands where: only the ones that the opened CSV had and the others have too. One that was added goes below all of them as soon as
    /// another row is moved in Excel.
    fn order<'a>(&self, rows: &'a [Texts], others: &[Texts]) -> Vec<&'a str> {
        let is_there =
            |rows: &[Texts], row: &Texts| rows.iter().any(|other| other[NUMBER] == row[NUMBER]);
        rows.iter()
            .filter(|row| is_there(&self.opened, row) && is_there(others, row))
            .map(|row| &*row[NUMBER])
            .collect()
    }

    fn with_the_list(&self, mut rows: Vec<Texts>, list: &List) -> Result<Vec<Texts>, String> {
        let lines = parts(list).1.iter();
        let mut lines: Vec<&Row> = lines.filter(|line| line.kind != RowKind::Group).collect();
        // when a row gets another number, everything else that is said about it goes by the new one. A row that goes can have had that number
        lines.sort_by_key(|line| (!goes(line), !is_about_the_number(line)));
        for line in lines {
            self.with_a_line(&mut rows, &line.cells)?;
        }
        Ok(rows)
    }

    /// The list calls a row by the number that Excel shows for it.
    fn at(&self, row: &Cell) -> Result<usize, String> {
        let at = row.text.parse().ok();
        let at = at.and_then(|row: usize| row.checked_sub(2));
        let at = at.filter(|at| *at < self.lines.len());
        at.ok_or("no such row".into())
    }

    fn with_a_line(&self, rows: &mut Vec<Texts>, cells: &[Cell]) -> Result<(), String> {
        let [at, name, what, old, new] = &cells[..5] else {
            return Err("a short line".into());
        };
        let place = |rows: &[Texts], number: &str| {
            let place = rows.iter().position(|row| row[NUMBER] == number);
            place.ok_or(format!("{number} is not in the CSV"))
        };
        if !what.ours {
            let line = &self.lines[self.at(at)?];
            let column = TITLES.iter().position(|title| *title == what.text);
            let column = column.ok_or("no such column")?;
            let number = match column {
                NUMBER => all(old),
                _ => line.texts[NUMBER].clone(),
            };
            let row = place(rows, &number)?;
            let cell = &mut rows[row][column];
            if *cell != all(old) {
                return Err(format!("the CSV has {cell}, and the list {}", all(old)));
            }
            *cell = all(new);
        } else if old.ours {
            rows.push(row_of(name, new)?);
        } else {
            let gone = row_of(name, old)?;
            let row = rows.remove(place(rows, &gone[NUMBER])?);
            if row != gone {
                return Err(format!("{row:?} goes, and the list says {gone:?}"));
            }
        }
        Ok(())
    }
}

/// What waits for an answer stands below the first heading and is not written. Then comes the rest.
fn parts(list: &List) -> (&[Row], &[Row]) {
    let has_questions = list.rows.iter().any(|row| row.kind == RowKind::Unclear);
    let waiting = list.rows.iter().skip(1);
    let waiting = waiting.take_while(|row| row.kind != RowKind::Group);
    let waiting = if has_questions {
        waiting.count() + 1
    } else {
        0
    };
    list.rows.split_at(waiting)
}

/// "Row removed"
fn goes(line: &Row) -> bool {
    line.cells[2].ours && !line.cells[3].ours
}

fn is_about_the_number(line: &Row) -> bool {
    let what = line.cells.get(2); // a heading has only one
    what.is_some_and(|what| !what.ours && what.text == TITLES[NUMBER])
}

/// A whole row in one line of the list: its name, and the other values behind each other. An empty one is left out there, and only a price can be empty.
fn row_of(name: &Cell, others: &Cell) -> Result<Texts, String> {
    let join = |lang| Words(lang).t("form.join", &[]);
    let one = |values: String, lang: &Lang| values.replace(&join(*lang), "\n");
    let values = Lang::ALL.iter().fold(all(others), one);
    let mut texts: Vec<String> = values.lines().map(str::to_owned).collect();
    texts.insert(NAME.min(texts.len()), all(name));
    if texts.len() == PRICE + 1 {
        texts.insert(PRICE, String::new());
    }
    texts
        .try_into()
        .map_err(|texts| format!("a row like {texts:?}"))
}

/// What stands in the file for this cell. The only words of ours that stand in the place of a value say that it is empty.
fn all(cell: &Cell) -> String {
    match cell.ours {
        true => String::new(),
        false => cell.whole.clone().unwrap_or(cell.text.clone()),
    }
}

fn sorted(mut rows: Vec<Texts>) -> Vec<Texts> {
    rows.sort();
    rows
}

impl fmt::Display for Sheet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for line in &self.lines {
            let mark = if line.is_unclear { "?" } else { "" };
            write!(f, "[{}{mark}]", line.texts.join(","))?;
        }
        Ok(())
    }
}

fn new_line(count: usize) -> Line {
    let texts = [
        format!("{}", 5000 + count),
        format!("Thing {count}"),
        "2.50".to_owned(),
        "7".to_owned(),
    ];
    let mut line = Line {
        opened: None,
        typed: BTreeMap::new(),
        is_unclear: false,
        was_gone: false,
        texts: texts.clone(),
    };
    line.typed.insert(NUMBER, json!(["s", texts[NUMBER]]));
    line.typed.insert(NAME, json!(["s", texts[NAME]]));
    line.typed.insert(PRICE, json!(["n", "2.5", "", 2]));
    line.typed.insert(STOCK, json!(["n", "7"]));
    line
}
