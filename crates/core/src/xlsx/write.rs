//! Our own workbook: one sheet, seven parts, and the same bytes for the same CSV. Chapter 5 of `docs/core.md`.
//!
//! No clock, no name of a person and no name of a program goes into it. The parts have the form that Excel itself opens
//! without a word, so nothing in them is changed for the sake of beauty.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{self, Seek, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

use crate::*;

/// One filled cell.
#[derive(Clone, PartialEq, Debug)]
pub struct Out<'a> {
    pub row: usize,
    pub column: usize,
    pub value: Put<'a>,
    pub form: CellForm,
    pub bold: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CellForm {
    General,
    Text,
    Decimals(usize),
}

impl CellForm {
    fn of_column(form: &Form) -> CellForm {
        match (form.number, form.why) {
            (false, _) => CellForm::Text,
            // General, because 6 must not look like 6.00 between 1.5 and 2.25
            (true, Why::Mixed) => CellForm::General,
            (true, _) => CellForm::Decimals(form.decimals),
        }
    }

    /// `@`, `0.00`: as Excel writes it.
    pub fn code(self) -> String {
        match self {
            CellForm::General => "General".into(),
            CellForm::Text => "@".into(),
            CellForm::Decimals(0) => "0".into(),
            CellForm::Decimals(count) => format!("0.{}", "0".repeat(count)),
        }
    }

    /// Excel knows these forms by a number.
    fn built_in(self) -> Option<usize> {
        match self {
            CellForm::General => Some(0),
            CellForm::Decimals(0) => Some(1),
            CellForm::Decimals(2) => Some(2),
            CellForm::Text => Some(49),
            CellForm::Decimals(_) => None,
        }
    }
}

/// Every filled cell, row by row. An empty one gets no cell: it takes the form of its column, and that keeps the zero of a
/// new 0501234567.
pub fn cells_of(table: &Table) -> impl Iterator<Item = Out<'_>> {
    (0..table.rows.len()).flat_map(|row| cells_of_row(table, row))
}

fn cells_of_row(table: &Table, row: usize) -> impl Iterator<Item = Out<'_>> {
    let is_title = table.titles && table.head == Some(row);
    table
        .forms
        .iter()
        .enumerate()
        .filter_map(move |(column, form)| {
            let value = table.put(row, column);
            let form = match &value {
                Put::Empty => return None,
                // also in the row with the titles: the year 2025 above prices is not 2025.00
                Put::Number(_) => CellForm::Decimals(decimals_of(table.raw(row, column))),
                Put::Text(_) if is_title => CellForm::of_column(form),
                Put::Text(_) => CellForm::Text,
            };
            Some(Out {
                row,
                column,
                value,
                form,
                bold: is_title,
            })
        })
}

/// 2.5 is shown as 2.5, also between 1.25 and 3.75. `number` is a plain number, perhaps in quotes.
fn decimals_of(number: &str) -> usize {
    text_of(number)
        .split_once('.')
        .map_or(0, |(_, rest)| rest.len())
}

/// The name of the file without its ending, as far as Excel takes it.
pub fn sheet_name(file_name: &str) -> String {
    let is_ending = |dot: &usize| file_name[..*dot].contains(|sign| sign != '.');
    let end = file_name
        .rfind('.')
        .filter(is_ending)
        .unwrap_or(file_name.len());
    let is_forbidden = |sign: char| sign < ' ' || "[]:*?/\\'".contains(sign);
    let name = file_name[..end].replace(is_forbidden, " ");
    let mut units = 0;
    let fits = |sign: &char| {
        units += sign.len_utf16();
        units <= 31
    };
    let name: String = name.trim().chars().take_while(fits).collect();
    let name = name.trim();
    // Excel keeps this name for itself
    if name.is_empty() || name.eq_ignore_ascii_case("history") {
        "CSV".into()
    } else {
        name.into()
    }
}

/// More titles are Arabic than not, or the whole file has more Arabic letters than Latin ones.
pub fn right_to_left(table: &Table) -> bool {
    let is_arabic = |sign: char| ('\u{600}'..='\u{6ff}').contains(&sign);
    let titles = table
        .head
        .filter(|_| table.titles)
        .into_iter()
        .flat_map(|head| table.texts(head));
    let (mut words, mut arabic_words) = (0, 0);
    for title in titles {
        let arabic = title.contains(is_arabic);
        words += usize::from(arabic || title.contains(|sign: char| sign.is_ascii_alphabetic()));
        arabic_words += usize::from(arabic);
    }
    if arabic_words * 2 > words {
        return true;
    }
    let (mut arabic, mut latin) = (0, 0);
    for sign in table.text.chars() {
        arabic += usize::from(is_arabic(sign));
        latin += usize::from(sign.is_ascii_alphabetic());
    }
    arabic > latin
}

/// The hidden name that finds this column again: `_nm_3fa2b1c4_c00003`. Excel moves it along with its column. The eight
/// digits say from which CSV the workbook comes.
pub(crate) fn mark_name(sha256: &str, column: usize) -> String {
    format!(
        "_nm_{}_c{:05}",
        sha256.get(..8).unwrap_or(sha256),
        column + 1
    )
}

const TOP: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    "\n"
);
const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006";

pub fn write_workbook<W: Write + Seek>(
    table: &Table,
    sheet: &str,
    layout: &Layout,
    out: W,
) -> io::Result<()> {
    let mut parts = Parts(ZipWriter::new(out));
    parts.write("[Content_Types].xml", &content_types())?;
    parts.write(
        "_rels/.rels",
        &relationships(&[("officeDocument", "xl/workbook.xml")]),
    )?;
    parts.write("xl/workbook.xml", &workbook(table, sheet))?;
    parts.write(
        "xl/_rels/workbook.xml.rels",
        &relationships(&[
            ("worksheet", "worksheets/sheet1.xml"),
            ("styles", "styles.xml"),
            ("sharedStrings", "sharedStrings.xml"),
        ]),
    )?;
    let mut used = Used::new(table);
    parts.begin("xl/worksheets/sheet1.xml")?;
    write_sheet(table, layout, &mut used, &mut parts.0)?;
    parts.write("xl/styles.xml", &used.styles.xml())?;
    parts.begin("xl/sharedStrings.xml")?;
    used.texts.write(&mut parts.0)?;
    parts.0.finish()?;
    Ok(())
}

struct Parts<W: Write + Seek>(ZipWriter<W>);

impl<W: Write + Seek> Parts<W> {
    fn begin(&mut self, name: &str) -> io::Result<()> {
        // level 1: the file is only a working copy, and it is written in less than half the time
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(1))
            .last_modified_time(DateTime::default());
        Ok(self.0.start_file(name, options)?)
    }

    fn write(&mut self, name: &str, content: &str) -> io::Result<()> {
        self.begin(name)?;
        self.0.write_all(content.as_bytes())
    }
}

fn content_types() -> String {
    let kind = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let part = |(part, name): (&str, &str)| {
        format!(r#"<Override PartName="/xl/{part}.xml" ContentType="{kind}.{name}+xml"/>"#)
    };
    let parts = [
        ("workbook", "sheet.main"),
        ("worksheets/sheet1", "worksheet"),
        ("styles", "styles"),
        ("sharedStrings", "sharedStrings"),
    ];
    let mut out = format!(r#"{TOP}<Types xmlns="{PACKAGE}/content-types">"#);
    out += r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#;
    out += r#"<Default Extension="xml" ContentType="application/xml"/>"#;
    out += &parts.map(part).concat();
    out + "</Types>"
}

/// `rId1` and so on, in this order.
fn relationships(targets: &[(&str, &str)]) -> String {
    let mut out = format!(r#"{TOP}<Relationships xmlns="{PACKAGE}/relationships">"#);
    for (id, (kind, target)) in (1..).zip(targets) {
        out += &format!(r#"<Relationship Id="rId{id}" Type="{OFFICE}/{kind}" Target="{target}"/>"#);
    }
    out + "</Relationships>"
}

fn workbook(table: &Table, sheet: &str) -> String {
    let name = xml_text(sheet).replace('"', "&quot;");
    let in_formula = xml_text(&sheet.replace('\'', "''"));
    let mut out = format!(r#"{TOP}<workbook xmlns="{MAIN}" xmlns:r="{OFFICE}"><workbookPr/>"#);
    out += r#"<bookViews><workbookView xWindow="0" yWindow="500" windowWidth="28800" windowHeight="16000"/></bookViews>"#;
    out += &format!(
        r#"<sheets><sheet name="{name}" sheetId="1" r:id="rId1"/></sheets><definedNames>"#
    );
    for column in 0..table.width {
        let (mark, letters) = (mark_name(&table.sha256, column), column_letters(column));
        out += &format!(
            r#"<definedName name="{mark}" hidden="1">'{in_formula}'!${letters}:${letters}</definedName>"#
        );
    }
    out + r#"</definedNames><calcPr calcId="191029"/></workbook>"#
}

fn write_sheet<'a>(
    table: &'a Table,
    layout: &Layout,
    used: &mut Used<'a>,
    out: &mut impl Write,
) -> io::Result<()> {
    let last_column = column_letters(table.width.saturating_sub(1));
    let last_row = table.rows.len().max(1);
    write!(out, r#"{TOP}<worksheet xmlns="{MAIN}" xmlns:r="{OFFICE}">"#)?;
    write!(out, r#"<dimension ref="A1:{last_column}{last_row}"/>"#)?;
    write!(out, "{}", sheet_view(table, layout))?;
    write!(out, r#"<sheetFormatPr defaultRowHeight="15"/>"#)?;
    write!(
        out,
        "{}<sheetData>",
        columns(table, layout, &mut used.styles)
    )?;
    let mut line = String::new();
    for row in 0..table.rows.len() {
        line.clear();
        line += &format!(r#"<row r="{}">"#, row + 1);
        for cell in cells_of_row(table, row) {
            line += &xml_cell(cell, used);
        }
        line += "</row>";
        out.write_all(line.as_bytes())?;
    }
    write!(out, "</sheetData>")?;
    write!(
        out,
        r#"<pageMargins left="0.7" right="0.7" top="0.75" bottom="0.75" header="0.3" footer="0.3"/>"#
    )?;
    // no green corner in a column of numbers that are texts, all the way down to the last row of Excel
    write!(
        out,
        r#"<ignoredErrors><ignoredError sqref="A1:{last_column}1048576" numberStoredAsText="1"/></ignoredErrors>"#
    )?;
    write!(out, "</worksheet>")
}

fn xml_cell<'a>(cell: Out<'a>, used: &mut Used<'a>) -> String {
    let place = column_letters(cell.column) + &(cell.row + 1).to_string();
    let style = used.styles.number((cell.form, cell.bold));
    match cell.value {
        Put::Empty => String::new(),
        // `{number}` is the shortest text that is this number, and it never has an exponent
        Put::Number(number) => format!(r#"<c r="{place}" s="{style}"><v>{number}</v></c>"#),
        Put::Text(text) => {
            let text = used.texts.number(text);
            format!(r#"<c r="{place}" s="{style}" t="s"><v>{text}</v></c>"#)
        }
    }
}

/// The titles stay in place while a person scrolls, or what stayed in place last time.
fn sheet_view(table: &Table, layout: &Layout) -> String {
    let titles = table.head.filter(|_| table.titles);
    let (left, above) = layout
        .frozen
        .unwrap_or((0, titles.map_or(0, |head| head + 1)));
    let left = left.min(table.width.saturating_sub(1));
    let above = above.min(table.rows.len().max(1));
    let corner = format!("{}{}", column_letters(left), above + 1);
    let pane = match (left, above) {
        (0, 0) => "",
        (0, _) => "bottomLeft",
        (_, 0) => "topRight",
        _ => "bottomRight",
    };

    let direction = if right_to_left(table) {
        r#" rightToLeft="1""#
    } else {
        ""
    };
    let mut out =
        format!(r#"<sheetViews><sheetView{direction} tabSelected="1" workbookViewId="0">"#);
    if !pane.is_empty() {
        out += "<pane";
        if left > 0 {
            out += &format!(r#" xSplit="{left}""#);
        }
        if above > 0 {
            out += &format!(r#" ySplit="{above}""#);
        }
        out += &format!(r#" topLeftCell="{corner}" activePane="{pane}" state="frozen"/>"#);
    }
    if pane == "bottomRight" {
        out += r#"<selection pane="topRight"/><selection pane="bottomLeft"/>"#;
    }
    out += "<selection";
    if !pane.is_empty() {
        out += &format!(r#" pane="{pane}""#);
    }
    out + &format!(r#" activeCell="{corner}" sqref="{corner}"/></sheetView></sheetViews>"#)
}

fn columns(table: &Table, layout: &Layout, styles: &mut Styles) -> String {
    if table.width == 0 {
        return String::new(); // an empty list of columns is an error for Excel
    }
    let mut widths = own_widths(table);
    for (column, width) in &layout.widths {
        if let Some(own) = widths.get_mut(*column).filter(|_| is_width(*width)) {
            *own = *width;
        }
    }
    let is_hidden = |column: usize| layout.hidden.contains(&column);
    let one_is_left = !(0..table.width).all(is_hidden);
    let mut out = String::from("<cols>");
    for (column, (form, width)) in table.forms.iter().zip(widths).enumerate() {
        let number = column + 1;
        let style = styles.number((CellForm::of_column(form), false));
        let hidden = if one_is_left && is_hidden(column) {
            r#" hidden="1""#
        } else {
            ""
        };
        out += &format!(
            r#"<col min="{number}" max="{number}" width="{width}" style="{style}"{hidden} customWidth="1"/>"#
        );
    }
    out + "</cols>"
}

/// The styles and texts that the cells point at by number.
struct Used<'a> {
    styles: Styles,
    texts: Texts<'a>,
}

impl Used<'_> {
    fn new(table: &Table) -> Self {
        let mut styles = Styles(vec![(CellForm::General, false)]);
        for bold in [false, true] {
            for form in &table.forms {
                styles.number((CellForm::of_column(form), bold));
            }
        }
        styles.number((CellForm::Text, false));
        Used {
            styles,
            texts: Texts::default(),
        }
    }
}

/// A form, and whether it is bold.
struct Styles(Vec<(CellForm, bool)>);

/// Everything around the number forms that Excel wants to see. Font 1 is the bold one.
const FONTS: &str = concat!(
    r#"<fonts count="2"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font>"#,
    r#"<font><b/><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts>"#,
    r#"<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>"#,
    r#"<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>"#,
    r#"<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>"#,
);
const CELL_STYLES: &str = concat!(
    r#"<cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles><dxfs count="0"/>"#,
    r#"<tableStyles count="0" defaultTableStyle="TableStyleMedium9" defaultPivotStyle="PivotStyleLight16"/>"#,
);
/// The first number that Excel leaves for forms of our own.
const OWN_FORMS: usize = 164;

impl Styles {
    fn number(&mut self, style: (CellForm, bool)) -> usize {
        let known = self.0.iter().position(|known| *known == style);
        known.unwrap_or_else(|| {
            self.0.push(style);
            self.0.len() - 1
        })
    }

    fn xml(&self) -> String {
        let mut own: Vec<CellForm> = vec![];
        let mut formats = String::new();
        for (form, bold) in &self.0 {
            let id = form.built_in().unwrap_or_else(|| {
                let known = own.iter().position(|known| known == form);
                OWN_FORMS + known.unwrap_or(own.len())
            });
            if id == OWN_FORMS + own.len() {
                own.push(*form);
            }
            formats += &format!(r#"<xf numFmtId="{id}" fontId="{}""#, u8::from(*bold));
            formats += r#" fillId="0" borderId="0" xfId="0""#;
            if *form != CellForm::General {
                formats += r#" applyNumberFormat="1""#;
            }
            if *bold {
                formats += r#" applyFont="1""#;
            }
            formats += "/>";
        }
        let mut out = format!(r#"{TOP}<styleSheet xmlns="{MAIN}">"#);
        if !own.is_empty() {
            out += &format!(r#"<numFmts count="{}">"#, own.len());
            for (id, form) in (OWN_FORMS..).zip(&own) {
                out += &format!(r#"<numFmt numFmtId="{id}" formatCode="{}"/>"#, form.code());
            }
            out += "</numFmts>";
        }
        let count = self.0.len();
        out + &format!(
            r#"{FONTS}<cellXfs count="{count}">{formats}</cellXfs>{CELL_STYLES}</styleSheet>"#
        )
    }
}

/// The shared texts, each only once, in the order of their first use.
#[derive(Default)]
struct Texts<'a> {
    numbers: HashMap<Cow<'a, str>, usize>,
    in_order: Vec<Cow<'a, str>>,
    uses: usize,
}

impl<'a> Texts<'a> {
    fn number(&mut self, text: Cow<'a, str>) -> usize {
        self.uses += 1;
        let next = self.in_order.len();
        *self.numbers.entry(text).or_insert_with_key(|text| {
            self.in_order.push(text.clone());
            next
        })
    }

    fn write(&self, out: &mut impl Write) -> io::Result<()> {
        let (uses, count) = (self.uses, self.in_order.len());
        write!(
            out,
            r#"{TOP}<sst xmlns="{MAIN}" count="{uses}" uniqueCount="{count}">"#
        )?;
        for text in &self.in_order {
            let keep = text.trim() != text.as_ref() || text.contains('\n') || text.contains("  ");
            let space = if keep { " xml:space=\"preserve\"" } else { "" };
            write!(out, "<si><t{space}>{}</t></si>", xml_text(text))?;
        }
        write!(out, "</sst>")
    }
}
