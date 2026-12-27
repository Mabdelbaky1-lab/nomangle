//! Reading a workbook. Chapter 6 of `docs/core.md`.
//!
//! A form that Excel does not write is refused and never guessed: a wrong guess is a wrong value in somebody's file.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use crate::xlsx::elements::{Elements, read_elements};
use crate::xlsx::parts::Parts;
use crate::xlsx::sheet::read_sheet;
use crate::xlsx::{Area, MAX_COLUMNS, whole_number};
use crate::*;

const CONTENTS: &str = "xl/workbook.xml";
const RELATIONS: &str = "xl/_rels/workbook.xml.rels";

/// The usual form and the strict one.
const SPREADSHEET: [&str; 2] = [
    "http://schemas.openxmlformats.org/spreadsheetml/2006/main",
    "http://purl.oclc.org/ooxml/spreadsheetml/main",
];
/// Excel stops at 65,490 forms of a cell.
const MOST_FORMS: usize = 1 << 17;
/// Days between 1 January 1900 and 1 January 1904: the two days from which Excel can count.
const SHIFT_OF_1904: f64 = 1462.0;

/// What is too much. Tests make it small.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub csv_bytes: u64,
    /// Of the packed file.
    pub parts: usize,
    /// Bytes of all parts together.
    pub unpacked: u64,
    /// Letters of one text.
    pub string: usize,
    /// Bytes of the texts in all cells of a sheet.
    pub texts: u64,
    pub cells: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            csv_bytes: 256 << 20,
            parts: 10_000,
            unpacked: 2 << 30,
            string: 1 << 20,
            texts: 1 << 30, // a letter has one byte or more in a CSV, and at most four here
            cells: 30_000_000,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Value {
    Number(f64),
    Text(Arc<str>),
    Bool(bool),
    /// `None`: a formula without a result.
    Error(Option<Arc<str>>),
    /// A day as text: `2026-12-24T00:00:00`.
    Date(Arc<str>),
}

#[derive(PartialEq, Debug)]
pub struct Formula {
    pub text: String,
    /// The row where it stands. One formula can fill many cells, and all of them have it.
    pub row: usize,
}

/// A filled cell of the workbook.
#[derive(Clone, PartialEq, Debug)]
pub struct Cell {
    pub value: Value,
    pub look: Look,
    /// Decimals of a plain form, digits of a pad. `None`: the form does not say.
    pub places: Option<u8>,
    pub formula: Option<Arc<Formula>>,
}

impl Cell {
    /// A cell in which a person typed this text.
    pub(crate) fn typed(text: &str, look: Look) -> Cell {
        Cell {
            value: Value::Text(text.into()),
            look,
            places: None,
            formula: None,
        }
    }

    /// How many decimals a number shows.
    pub(crate) fn shown_places(&self) -> Option<usize> {
        let is_plain = matches!(self.value, Value::Number(_)) && self.look == Look::Plain;
        self.places.filter(|_| is_plain).map(usize::from)
    }
}

/// A cell as something that can be compared with the value that we put there.
impl<'a> From<Option<&'a Cell>> for Key<'a> {
    fn from(cell: Option<&'a Cell>) -> Key<'a> {
        match cell.map(|cell| &cell.value) {
            None => Key::Empty,
            Some(Value::Number(number)) => Key::number(*number),
            Some(Value::Text(text)) => Key::Text((&**text).into()),
            Some(Value::Bool(value)) => Key::Bool(*value),
            // no error begins with a digit, so a day is never taken for one
            Some(Value::Error(text)) => Key::Error(text.as_deref().map(Into::into)),
            Some(Value::Date(day)) => Key::Error(Some((&**day).into())),
        }
    }
}

/// The filled cells of a row, from left to right.
#[derive(Clone, PartialEq, Debug)]
pub struct SheetRow {
    pub row: usize,
    /// With their columns.
    pub cells: Vec<(usize, Cell)>,
}

impl SheetRow {
    pub fn cell(&self, column: usize) -> Option<&Cell> {
        // most rows have no gap, and then the place is the column
        let place = match self.cells.get(column) {
            Some((found, _)) if *found == column => column,
            _ => self
                .cells
                .binary_search_by_key(&column, |(column, _)| *column)
                .ok()?,
        };
        self.cells.get(place).map(|(_, cell)| cell)
    }
}

/// One sheet. Rows and columns count from 0.
#[derive(Default)]
pub struct Sheet {
    /// Only those with a filled cell, from above to below.
    pub rows: Vec<SheetRow>,
    pub merged: Vec<Area>,
    pub hidden: BTreeSet<usize>,
    pub hidden_columns: BTreeSet<usize>,
    /// Set by hand, or by us.
    pub widths: HashMap<usize, f64>,
    /// Columns and rows that stay in place.
    pub frozen: (usize, usize),
    /// "Format as Table" was used.
    pub table: bool,
}

impl Sheet {
    pub fn row(&self, row: usize) -> Option<&SheetRow> {
        // most sheets have no gap
        let here = self.rows.get(row).filter(|found| found.row == row);
        here.or_else(|| {
            let place = self.rows.binary_search_by_key(&row, |found| found.row);
            self.rows.get(place.ok()?)
        })
    }
}

/// What the form of a cell says about its value.
#[derive(Clone, Copy)]
pub(crate) struct CellLook {
    pub(crate) look: Look,
    pub(crate) places: Option<u8>,
    /// A text in it was typed with an apostrophe in front.
    pub(crate) has_mark: bool,
}

const PLAIN: CellLook = CellLook {
    look: Look::Plain,
    places: None,
    has_mark: false,
};

/// A sheet with cells, and the part in which they stand.
pub struct SheetName {
    pub name: String,
    part: String,
}

/// One of our hidden names. Excel moves it with its column.
pub struct Mark {
    /// The first eight signs of the fingerprint of the CSV. Another program may have changed our name into one without it.
    pub file: Option<String>,
    pub column: usize,
    /// Where the column is now: `'orders'!$C:$C`, or `#REF!` when it was deleted.
    pub area: String,
}

/// What `xl/workbook.xml` says.
#[derive(Default)]
pub struct Contents {
    /// Without those that hold only a chart.
    pub sheets: Vec<SheetName>,
    /// The sheets to which our names came with a copy. Numbers in `sheets`.
    pub copies: Vec<usize>,
    pub marks: Vec<Mark>,
    /// To be added to a number that is a day.
    pub shift: f64,
    /// Excel calculates only when somebody tells it to: results can be old.
    pub by_hand: bool,
}

pub struct Workbook<'a> {
    pub contents: Contents,
    parts: Parts<'a>,
    limits: Limits,
    /// `None`: an empty text.
    pub(crate) texts: Vec<Option<Arc<str>>>,
    pub(crate) looks: Vec<CellLook>,
}

impl<'a> Workbook<'a> {
    pub fn open(data: &'a [u8], limits: &Limits) -> Result<Workbook<'a>, Refused> {
        let parts = Parts::open(data, limits)?;
        if !parts.has("[Content_Types].xml") || !parts.has(CONTENTS) {
            return Err(Refused::NotXlsx);
        }
        let targets = parts.read(RELATIONS, |part| {
            read_elements(part, None, limits, |xml| Targets::read(xml, limits))
        })?;
        let mut book = Workbook {
            contents: Contents::default(),
            parts,
            limits: *limits,
            texts: Vec::new(),
            looks: vec![PLAIN],
        };
        book.contents = book.read(CONTENTS, |xml| Contents::read(xml, &targets, limits))?;
        // when a part is missing, the first cell that needs it is refused
        if let Some(part) = targets
            .of_kind("sharedStrings")?
            .filter(|part| book.parts.has(part))
        {
            book.texts = book.read(part, |xml| read_texts(xml, limits))?;
        }
        if let Some(part) = targets
            .of_kind("styles")?
            .filter(|part| book.parts.has(part))
        {
            let looks = book.read(part, read_looks)?;
            if !looks.is_empty() {
                book.looks = looks;
            }
        }
        Ok(book)
    }

    /// `number`: in `contents.sheets`.
    pub fn sheet(&self, number: usize) -> Result<Sheet, Refused> {
        let sheet = self.contents.sheets.get(number).ok_or(Refused::SheetGone)?;
        self.read(&sheet.part, |xml| read_sheet(xml, self, &self.limits))
    }

    fn read<T>(
        &self,
        part: &str,
        work: impl FnOnce(&mut Elements<'_>) -> Result<T, Refused>,
    ) -> Result<T, Refused> {
        self.parts.read(part, |bytes| {
            read_elements(bytes, Some(&SPREADSHEET), &self.limits, work)
        })
    }
}

impl Mark {
    /// `_nm_5f2a9c01_c00003` is the third column. `None`: this name is none of ours.
    fn from_name(name: &str) -> Option<Mark> {
        let name = name.to_ascii_lowercase();
        let name = name.strip_prefix("_nm_")?;
        let (file, column) = match name.split_once('_') {
            Some((file, column)) => (Some(file), column),
            None => (None, name),
        };
        let is_file =
            |file: &str| file.len() == 8 && file.bytes().all(|sign| sign.is_ascii_hexdigit());
        let digits = column
            .strip_prefix('c')
            .filter(|digits| digits.len() == 5)?;
        Some(Mark {
            file: file.map(str::to_owned),
            column: whole_number(digits).filter(|_| file.is_none_or(is_file))?,
            area: String::new(),
        })
    }
}

/// Which part is what. Something outside of the file is no target: nothing is loaded from a network.
#[derive(Default)]
struct Targets {
    by_id: HashMap<String, Target>,
}

struct Target {
    /// `worksheet`, `styles`
    kind: String,
    part: String,
}

impl Targets {
    fn read(xml: &mut Elements<'_>, limits: &Limits) -> Result<Targets, Refused> {
        let mut targets = Targets::default();
        while let Some(relation) = xml.child()? {
            let text = |name| relation.get(name).unwrap_or_default();
            if text("TargetMode") != "External" {
                let kind = text("Type")
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let part = name_from_top(text("Target"));
                let before = targets
                    .by_id
                    .insert(text("Id").to_owned(), Target { kind, part });
                if before.is_some() {
                    return Err(broken("two relations with one name"));
                }
                if targets.by_id.len() > limits.parts {
                    return Err(Refused::TooLarge("too many relations".into()));
                }
            }
            xml.skip()?;
        }
        Ok(targets)
    }

    /// The only part of this kind. Of two nobody knows which one counts, and a guess would bring wrong texts into the CSV.
    fn of_kind(&self, kind: &str) -> Result<Option<&str>, Refused> {
        let mut targets = self.by_id.values().filter(|target| target.kind == kind);
        let part = targets.next().map(|target| target.part.as_str());
        match targets.next() {
            Some(_) => Err(broken("two parts of one kind")),
            None => Ok(part),
        }
    }
}

/// `worksheets/sheet1.xml` is meant from the folder `xl`, and `/xl/worksheets/sheet1.xml` from the top of the packed file.
fn name_from_top(target: &str) -> String {
    if let Some(name) = target.strip_prefix('/') {
        return name.to_owned();
    }
    let mut folders = vec!["xl"];
    for name in target.split('/') {
        match name {
            "" | "." => {}
            ".." if folders.pop().is_some() => {}
            _ => folders.push(name), // `..` above the top stays, and no part is called like that
        }
    }
    folders.join("/")
}

impl Contents {
    fn read(
        xml: &mut Elements<'_>,
        targets: &Targets,
        limits: &Limits,
    ) -> Result<Contents, Refused> {
        let mut contents = Contents::default();
        let (mut tabs, mut copies) = (Vec::new(), BTreeSet::new());
        while let Some(element) = xml.child()? {
            match element.name {
                "workbookPr" if element.is_true("date1904") => {
                    contents.shift = SHIFT_OF_1904;
                    xml.skip()?;
                }
                "calcPr" => {
                    let is_done = !matches!(element.get("calcCompleted"), Some("0" | "false"));
                    contents.by_hand =
                        element.get("calcMode").unwrap_or("auto") != "auto" || !is_done;
                    xml.skip()?;
                }
                "sheets" => contents.read_tabs(xml, targets, limits, &mut tabs)?,
                "definedNames" => contents.read_names(xml, &mut copies)?,
                _ => xml.skip()?,
            }
        }
        // a name counts all tabs, also those with only a chart
        contents.copies = copies.iter().filter_map(|tab| *tabs.get(*tab)?).collect();
        Ok(contents)
    }

    /// `tabs` gets the number in `sheets` for each one, or `None`.
    fn read_tabs(
        &mut self,
        xml: &mut Elements<'_>,
        targets: &Targets,
        limits: &Limits,
        tabs: &mut Vec<Option<usize>>,
    ) -> Result<(), Refused> {
        while let Some(element) = xml.child()? {
            if element.name == "sheet" {
                let target = element.relation().and_then(|id| targets.by_id.get(id));
                let has_cells = target.filter(|target| target.kind == "worksheet");
                tabs.push(has_cells.map(|_| self.sheets.len()));
                if let Some(target) = has_cells {
                    let name = element.get("name").filter(|name| !name.is_empty());
                    self.sheets.push(SheetName {
                        name: name
                            .ok_or_else(|| broken("a sheet without a name"))?
                            .to_owned(),
                        part: target.part.clone(),
                    });
                }
                if tabs.len() > limits.parts {
                    return Err(Refused::TooLarge("too many sheets".into()));
                }
            }
            xml.skip()?;
        }
        Ok(())
    }

    /// Only our own names are kept. `copies`: the tabs that have some of their own.
    fn read_names(
        &mut self,
        xml: &mut Elements<'_>,
        copies: &mut BTreeSet<usize>,
    ) -> Result<(), Refused> {
        while let Some(element) = xml.child()? {
            if element.name != "definedName" {
                xml.skip()?;
                continue;
            }
            let mark = element.get("name").and_then(Mark::from_name);
            let tab = element.get("localSheetId").map(whole_number);
            let area = xml.text()?;
            match (mark, tab) {
                (Some(mark), None) => self.marks.push(Mark {
                    area: area.to_owned(),
                    ..mark
                }),
                (Some(_), Some(tab)) => copies.extend(tab),
                (None, _) => {}
            }
            if self.marks.len() > MAX_COLUMNS {
                return Err(Refused::MarksBroken("more than a sheet has columns".into()));
            }
        }
        Ok(())
    }
}

/// The list of all texts. Cells count them, so nothing in it may be left out.
fn read_texts(xml: &mut Elements<'_>, limits: &Limits) -> Result<Vec<Option<Arc<str>>>, Refused> {
    let mut texts = Vec::new();
    while let Some(element) = xml.child_of(&["si", "extLst"])? {
        if element.name != "si" {
            xml.skip()?;
            continue;
        }
        let text = read_rich_text(xml)?;
        texts.push((!text.is_empty()).then(|| text.into()));
        if texts.len() > limits.cells {
            return Err(Refused::TooLarge("too many texts".into()));
        }
    }
    Ok(texts)
}

/// One text: `<t>`, or several `<r><t>` with their own letters. Reading aids (`<rPh>`) are no part of it.
pub(crate) fn read_rich_text(xml: &mut Elements<'_>) -> Result<String, Refused> {
    let (mut text, mut has_whole, mut has_runs) = (String::new(), false, false);
    while let Some(element) = xml.child_of(&["t", "r", "rPh", "phoneticPr"])? {
        match element.name {
            "t" if !has_whole => {
                has_whole = true;
                text.push_str(&plain_text(xml.text()?));
            }
            "t" => return Err(broken("two texts in one")),
            "r" => {
                has_runs = true;
                read_run(xml, &mut text)?;
            }
            _ => xml.skip()?,
        }
    }
    if has_whole && has_runs {
        return Err(broken("two texts in one"));
    }
    Ok(text)
}

fn read_run(xml: &mut Elements<'_>, text: &mut String) -> Result<(), Refused> {
    let mut is_read = false;
    while let Some(element) = xml.child_of(&["rPr", "t"])? {
        match element.name {
            "t" if is_read => return Err(broken("two texts in one")),
            "t" => {
                is_read = true;
                text.push_str(&plain_text(xml.text()?));
            }
            _ => xml.skip()?,
        }
    }
    Ok(())
}

fn read_looks(xml: &mut Elements<'_>) -> Result<Vec<CellLook>, Refused> {
    let (mut forms, mut looks) = (HashMap::new(), Vec::new());
    while let Some(element) = xml.child()? {
        match element.name {
            "numFmts" => forms = read_forms(xml)?,
            "cellXfs" => {
                while let Some(element) = xml.child_of(&["xf"])? {
                    let number = element.get("numFmtId").unwrap_or("0");
                    let known = forms.get(number).copied();
                    let (look, places) = known.unwrap_or_else(|| look_of_number(number));
                    looks.push(CellLook {
                        look,
                        places,
                        has_mark: element.is_true("quotePrefix"),
                    });
                    if looks.len() > MOST_FORMS {
                        return Err(Refused::TooLarge("too many forms of cells".into()));
                    }
                    xml.skip()?;
                }
            }
            _ => xml.skip()?,
        }
    }
    Ok(looks)
}

type Shown = (Look, Option<u8>);

/// The number forms that a person made, by their number.
fn read_forms(xml: &mut Elements<'_>) -> Result<HashMap<String, Shown>, Refused> {
    let mut forms = HashMap::new();
    while let Some(element) = xml.child()? {
        if element.name == "numFmt"
            && let Some(number) = element.get("numFmtId")
        {
            let look = look_of(element.get("formatCode").unwrap_or_default());
            forms.insert(number.to_owned(), with_few_places(look));
            if forms.len() > MOST_FORMS {
                return Err(Refused::TooLarge("too many number forms".into()));
            }
        }
        xml.skip()?;
    }
    Ok(forms)
}

fn look_of_number(number: &str) -> Shown {
    with_few_places(whole_number(number).map_or((Look::Other, None), built_in))
}

/// Excel shows at most 30 decimals. A form with more than 255 is nothing that we know.
fn with_few_places((look, places): (Look, Option<usize>)) -> Shown {
    match places.map(u8::try_from).transpose() {
        Ok(places) => (look, places),
        Err(_) => (Look::Other, None),
    }
}
