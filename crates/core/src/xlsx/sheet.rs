//! Reading the cells of one sheet, while they come out of the packed file. Chapter 6 of `docs/core.md`.
//!
//! A million rows are 650 MB of XML, so the sheet is never in the memory as one text.

use std::sync::Arc;

use crate::layout::is_width;
use crate::xlsx::elements::{Element, Elements};
use crate::xlsx::read::read_rich_text;
use crate::xlsx::{Area, MAX_COLUMNS, MAX_ROWS, area_of, place_of, row_number, whole_number};
use crate::*;

/// Only these may stand around a value.
const BLANK: [char; 4] = [' ', '\t', '\r', '\n'];

pub(crate) fn read_sheet(
    xml: &mut Elements<'_>,
    book: &Workbook<'_>,
    limits: &Limits,
) -> Result<Sheet, Refused> {
    let mut reader = SheetReader {
        book,
        limits,
        sheet: Sheet::default(),
        wide: Vec::new(),
        cells: 0,
        text_bytes: 0,
    };
    let mut has_cells = false;
    while let Some(element) = xml.child()? {
        match element.name {
            "sheetData" if has_cells => return Err(broken("two tables of cells")),
            "sheetData" => {
                has_cells = true;
                reader.read_rows(xml)?;
            }
            "cols" => reader.read_columns(xml)?,
            "sheetViews" => reader.read_views(xml)?,
            "mergeCells" => reader.read_merged(xml)?,
            "tableParts" => reader.read_tables(xml)?,
            _ => xml.skip()?,
        }
    }
    reader.spread_formulas()?;
    Ok(reader.sheet)
}

struct SheetReader<'a> {
    book: &'a Workbook<'a>,
    limits: &'a Limits,
    sheet: Sheet,
    /// The formulas that fill more than their own cell.
    wide: Vec<(Area, Arc<Formula>)>,
    cells: usize,
    /// Of the texts in all cells. A long one can stand in the file once and in a million cells.
    text_bytes: u64,
}

/// `t` of a cell.
#[derive(Clone, Copy, PartialEq)]
enum CellKind {
    Number,
    /// `s`: a number in the list of texts.
    Listed,
    /// `inlineStr`: the text stands in the cell.
    Inline,
    /// `str`: a text that a formula made.
    Made,
    Bool,
    Error,
    Date,
}

/// What the start of a cell says.
struct Start {
    row: usize,
    column: usize,
    kind: CellKind,
    /// The number of its form. `None`: this is no number.
    form: Option<usize>,
}

enum Content {
    Nothing,
    /// Looks like an empty cell, also when a formula made it.
    EmptyText,
    Value(Value),
}

impl SheetReader<'_> {
    fn read_rows(&mut self, xml: &mut Elements<'_>) -> Result<(), Refused> {
        let mut next = 0;
        while let Some(element) = xml.child_of(&["row"])? {
            let row = element.get("r").map_or(Some(next), row_number);
            let row = row.filter(|row| (next..MAX_ROWS).contains(row));
            let row = row.ok_or_else(|| broken(format!("the row behind row {next}")))?;
            if element.is_true("hidden") {
                self.sheet.hidden.insert(row);
            }
            next = row + 1;
            let cells = self.read_cells(xml, row)?;
            if !cells.is_empty() {
                self.sheet.rows.push(SheetRow { row, cells });
            }
        }
        Ok(())
    }

    fn read_cells(
        &mut self,
        xml: &mut Elements<'_>,
        row: usize,
    ) -> Result<Vec<(usize, Cell)>, Refused> {
        let (mut cells, mut next) = (Vec::new(), 0);
        while let Some(element) = xml.child_of(&["c", "extLst"])? {
            if element.name != "c" {
                xml.skip()?;
                continue;
            }
            let start = Start::of(&element, row, next)?;
            next = start.column + 1;
            if let Some(cell) = self.read_cell(xml, &start)? {
                cells.push((start.column, cell));
                self.cells += 1;
            }
            if self.cells > self.limits.cells {
                return Err(Refused::TooLarge(format!(
                    "over {} cells",
                    self.limits.cells
                )));
            }
        }
        // shrinking would leave them in the large block that they have grown into, and there can be a million rows
        let mut exact = Vec::with_capacity(cells.len());
        exact.append(&mut cells);
        Ok(exact)
    }

    fn read_cell(
        &mut self,
        xml: &mut Elements<'_>,
        start: &Start,
    ) -> Result<Option<Cell>, Refused> {
        const CHILDREN: [&str; 4] = ["f", "v", "is", "extLst"];
        let (mut formula, mut is_read) = (None, [false; CHILDREN.len()]);
        let mut content = match start.kind {
            CellKind::Inline => Content::EmptyText,
            _ => Content::Nothing,
        };
        while let Some(element) = xml.child_of(&CHILDREN)? {
            for (child, is_read) in CHILDREN.iter().zip(&mut is_read) {
                if element.name == *child && std::mem::replace(is_read, true) {
                    return Err(start.broken());
                }
            }
            match element.name {
                "f" => {
                    let area = start.area_of_formula(&element)?;
                    let text = xml.text()?.to_owned();
                    formula = Some(self.formula(text, start, area));
                }
                "is" if start.kind == CellKind::Inline => {
                    content = self.text(read_rich_text(xml)?.into())?;
                }
                "v" if start.kind == CellKind::Inline => drop(xml.text()?),
                "v" => content = self.content(xml.text()?, start)?,
                _ => xml.skip()?,
            }
        }
        let value = match content {
            Content::Value(value) => value,
            Content::Nothing if formula.is_some() => Value::Error(None),
            _ => return Ok(None),
        };
        let (look, places) = self.look(start, &value).ok_or_else(|| start.broken())?;
        Ok(Some(Cell {
            value,
            look,
            places,
            formula,
        }))
    }

    fn formula(&mut self, text: String, start: &Start, area: Option<Area>) -> Arc<Formula> {
        let formula = Arc::new(Formula {
            text,
            row: start.row,
        });
        if let Some(area) = area {
            self.wide.push((area, formula.clone()));
        }
        formula
    }

    /// The text of `<v>`.
    fn content(&mut self, text: &str, start: &Start) -> Result<Content, Refused> {
        if start.kind == CellKind::Made {
            return self.text(plain_text(text).into());
        }
        if text.is_empty() {
            return Ok(Content::Nothing);
        }
        if start.kind == CellKind::Listed {
            let listed = whole_number(text).and_then(|number| self.book.texts.get(number));
            return match listed.ok_or_else(|| start.broken())? {
                Some(text) => self.text(text.clone()),
                None => Ok(Content::EmptyText),
            };
        }
        let text = text.trim_matches(BLANK);
        let value = match (start.kind, text) {
            (CellKind::Bool, "0" | "false") => Some(Value::Bool(false)),
            (CellKind::Bool, "1" | "true") => Some(Value::Bool(true)),
            (CellKind::Error, _) => is_error(text).then(|| Value::Error(Some(text.into()))),
            (CellKind::Date, _) => is_date(text).then(|| Value::Date(text.into())),
            (CellKind::Number, _) => decimal_number(text).map(Value::Number),
            _ => None,
        };
        value.map(Content::Value).ok_or_else(|| start.broken())
    }

    fn text(&mut self, text: Arc<str>) -> Result<Content, Refused> {
        if text.is_empty() {
            return Ok(Content::EmptyText);
        }
        self.text_bytes += text.len() as u64;
        // a letter has one byte or more in a CSV, and at most four here
        if self.text_bytes > 4 * self.limits.csv_bytes {
            return Err(Refused::TooLarge("the texts in the cells".into()));
        }
        Ok(Content::Value(Value::Text(text)))
    }

    /// `None`: a number with a form that the file does not have.
    fn look(&self, start: &Start, value: &Value) -> Option<(Look, Option<u8>)> {
        let form = start.form.and_then(|form| self.book.looks.get(form));
        let has_mark = start.kind != CellKind::Made && form.is_some_and(|form| form.has_mark);
        match value {
            Value::Number(_) => form.map(|form| (form.look, form.places)),
            Value::Date(_) => Some((Look::Date, None)),
            Value::Text(_) if has_mark => Some((Look::Mark, None)),
            _ => Some((Look::Plain, None)),
        }
    }

    /// One formula can fill many cells (`=SORT(...)`, a what-if table), and only its first cell names it. The others look
    /// like typed values, but they are results too.
    fn spread_formulas(&mut self) -> Result<(), Refused> {
        let mut work = 0;
        for (area, formula) in &self.wide {
            let formula = match formula.row == area.top {
                true => formula.clone(),
                false => Arc::new(Formula {
                    text: formula.text.clone(),
                    row: area.top,
                }),
            };
            let first = self.sheet.rows.partition_point(|row| row.row < area.top);
            let rows = self.sheet.rows.iter_mut().skip(first);
            for row in rows.take_while(|row| row.row <= area.bottom) {
                work += 1 + row.cells.len();
                if work > self.limits.cells {
                    return Err(Refused::TooLarge("formulas that fill many cells".into()));
                }
                for (column, cell) in &mut row.cells {
                    if (area.left..=area.right).contains(column) && cell.formula.is_none() {
                        cell.formula = Some(formula.clone());
                    }
                }
            }
        }
        Ok(())
    }

    fn read_columns(&mut self, xml: &mut Elements<'_>) -> Result<(), Refused> {
        let mut count = 0;
        while let Some(element) = xml.child()? {
            if element.name == "col" {
                let end = |name| element.get(name).and_then(whole_number);
                let columns = match (end("min"), end("max")) {
                    (Some(min), Some(max)) if max <= MAX_COLUMNS => min.saturating_sub(1)..max,
                    _ => 0..0,
                };
                count += columns.len();
                if count > MAX_COLUMNS {
                    return Err(broken("columns that are named twice"));
                }
                let width = element.get("width").and_then(decimal_number);
                if element.is_true("hidden") {
                    self.sheet.hidden_columns.extend(columns);
                } else if element.is_true("customWidth")
                    && let Some(width) = width.filter(|width| is_width(*width))
                {
                    self.sheet
                        .widths
                        .extend(columns.map(|column| (column, width)));
                }
            }
            xml.skip()?;
        }
        Ok(())
    }

    /// Only the first pane counts: what stays in place in the window that was used last.
    fn read_views(&mut self, xml: &mut Elements<'_>) -> Result<(), Refused> {
        let mut has_pane = false;
        while xml.child()?.is_some() {
            while let Some(element) = xml.child()? {
                if element.name == "pane" && !has_pane {
                    has_pane = true;
                    let split = |name| match element.get(name) {
                        Some(text) => whole_number(text).filter(|_| text.len() <= 5),
                        None => Some(0),
                    };
                    let is_frozen = matches!(element.get("state"), Some("frozen" | "frozenSplit"));
                    if let (true, Some(columns), Some(rows)) =
                        (is_frozen, split("xSplit"), split("ySplit"))
                    {
                        self.sheet.frozen = (columns, rows);
                    }
                }
                xml.skip()?;
            }
        }
        Ok(())
    }

    fn read_merged(&mut self, xml: &mut Elements<'_>) -> Result<(), Refused> {
        while let Some(element) = xml.child()? {
            if element.name == "mergeCell" {
                self.sheet
                    .merged
                    .extend(element.get("ref").and_then(area_of));
            }
            // every merged area has two cells or more
            if self.sheet.merged.len() > self.limits.cells / 2 {
                return Err(Refused::TooLarge("the merged cells".into()));
            }
            xml.skip()?;
        }
        Ok(())
    }

    fn read_tables(&mut self, xml: &mut Elements<'_>) -> Result<(), Refused> {
        while let Some(element) = xml.child()? {
            self.sheet.table |= element.name == "tablePart";
            xml.skip()?;
        }
        Ok(())
    }
}

impl Start {
    /// `next`: the column behind the cell before this one.
    fn of(element: &Element<'_>, row: usize, next: usize) -> Result<Start, Refused> {
        let place = element.get("r").map_or(Some((row, next)), place_of);
        let place =
            place.filter(|(found, column)| *found == row && (next..MAX_COLUMNS).contains(column));
        let (row, column) = place
            .ok_or_else(|| broken(format!("a cell in row {} behind column {next}", row + 1)))?;
        let kind = match element.get("t") {
            None | Some("n") => CellKind::Number,
            Some("s") => CellKind::Listed,
            Some("inlineStr") => CellKind::Inline,
            Some("str") => CellKind::Made,
            Some("b") => CellKind::Bool,
            Some("e") => CellKind::Error,
            Some("d") => CellKind::Date,
            Some(_) => return Err(broken_cell(row, column)),
        };
        Ok(Start {
            row,
            column,
            kind,
            form: whole_number(element.get("s").unwrap_or("0")),
        })
    }

    /// The cells that this formula fills, when it is more than its own one.
    fn area_of_formula(&self, element: &Element<'_>) -> Result<Option<Area>, Refused> {
        let fills_many = matches!(element.get("t"), Some("array" | "dataTable"));
        match element.get("ref").filter(|_| fills_many) {
            Some(area) if place_of(area) != Some((self.row, self.column)) => {
                Ok(Some(area_of(area).ok_or_else(|| self.broken())?))
            }
            _ => Ok(None),
        }
    }

    fn broken(&self) -> Refused {
        broken_cell(self.row, self.column)
    }
}

fn broken_cell(row: usize, column: usize) -> Refused {
    broken(format!("cell {}{}", column_letters(column), row + 1))
}

/// `-1.5E+3`. Rust knows `inf` and `nan` too, and `1e999` is none either.
fn decimal_number(text: &str) -> Option<f64> {
    let number: f64 = text.parse().ok()?;
    // + 0.0: there is only one zero in a sheet
    number.is_finite().then_some(number + 0.0)
}

/// `#DIV/0!`, `#N/A`, `#NAME?`
fn is_error(text: &str) -> bool {
    let is_sign = |sign: u8| {
        sign.is_ascii_uppercase()
            || sign.is_ascii_digit()
            || matches!(sign, b'/' | b'_' | b'!' | b'?')
    };
    let name = text.strip_prefix('#').unwrap_or_default();
    !name.is_empty() && name.bytes().all(is_sign)
}

/// `2026-12-24T00:00:00`
fn is_date(text: &str) -> bool {
    let is_sign =
        |sign: u8| sign.is_ascii_digit() || matches!(sign, b'T' | b':' | b'.' | b'Z' | b'+' | b'-');
    matches!(text.len(), 4..=40) && text.bytes().all(is_sign)
}
