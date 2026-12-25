//! What test file 7 leaves open about reading a workbook: one thing is changed in one that is right.

mod common;

use std::io::Write;

use nomangle_core::{Value as CellValue, *};
use serde_json::{Value, json};
use zip::write::{SimpleFileOptions, ZipWriter};

const SHEET: &str = "xl/worksheets/sheet1.xml";
const TEXTS: &str = "xl/sharedStrings.xml";
const BOOK: &str = "xl/workbook.xml";
const RELATIONS: &str = "xl/_rels/workbook.xml.rels";
const CSV: &str = "no,name,price\r\n100001,Example One,12.50\r\n100002,\"Example, Two\",0.99\r\n";

fn parts() -> Value {
    common::json("7-reader.json")["base"].clone()
}

/// The workbook of file 7 in which `old` became `new`.
fn changed(part: &str, old: &str, new: &str) -> Value {
    let mut parts = parts();
    let text = parts[part].as_str().unwrap();
    assert_eq!(text.matches(old).count(), 1, "{old} in {part}");
    parts[part] = json!(text.replace(old, new));
    parts
}

fn read(book: &[u8], limits: &Limits) -> Result<Sheet, Refused> {
    let table = common::table(CSV.as_bytes())?;
    let book = Workbook::open(book, limits)?;
    let places = find_places(&book, &table, Allowed::default())?;
    book.sheet(places.sheet)
}

fn sheet_of(parts: &Value) -> Sheet {
    read(&common::workbook(parts), &Limits::default()).unwrap()
}

fn cell_of(sheet: &Sheet, row: usize, column: usize) -> &Cell {
    sheet.row(row).unwrap().cell(column).unwrap()
}

#[test]
fn a_wrong_thing_is_refused() {
    let many: String = (0..251).map(|number| format!(" a{number}=\"\"")).collect();
    // the names of all open elements stay in memory
    let long = "a".repeat(1_001);
    let cases = [
        (SHEET, "</worksheet>", "</worksheet><worksheet/>"),
        (SHEET, "</worksheet>", "</worksheet>1"),
        (SHEET, "<worksheet ", "1<worksheet "),
        (SHEET, "UTF-8", "ISO-8859-1"),
        (SHEET, "<sheetData>", "<?xml version=\"1.0\"?><sheetData>"),
        (SHEET, "<sheetData>", "<?sort up?><sheetData>"),
        (SHEET, "<sheetData>", "<x:sheetData/><sheetData>"),
        (SHEET, "<sheetData>", "<sheetData x:sorted=\"1\">"),
        (SHEET, "<cols>", "<1cols/><cols>"),
        (SHEET, "<cols>", "<a:b:cols/><cols>"),
        (SHEET, "<cols>", "<cols 1a=\"\">"),
        (SHEET, "<cols>", "<cols a:b:c=\"\">"),
        (SHEET, "<cols>", "<cols a=\"&#2;\">"),
        (SHEET, "<cols>", "<cols a=\"<\">"),
        (SHEET, "<cols>", &format!("<cols{many}>")),
        (SHEET, "<cols>", &format!("<{long}/><cols>")),
        (SHEET, "<cols>", &format!("<cols {long}=\"\">")),
        (SHEET, "<cols>", &format!("<cols xmlns:b=\"{long}\">")),
        (SHEET, "<cols>", &format!("<b xmlns=\"{long}\"/><cols>")),
        (SHEET, "<row r=\"3\">", "<row r=\"1048577\">"),
        // the row behind the last one that a sheet can have
        (
            SHEET,
            "</sheetData>",
            "<row r=\"1048576\"/><row/></sheetData>",
        ),
        (SHEET, "<v>12.5</v>", "<v>inf</v>"),
        (SHEET, "<v>12.5</v>", "<v>-Infinity</v>"),
        (SHEET, "<v>12.5</v>", "<v>nan</v>"),
        (SHEET, "<v>12.5</v>", "<v>1e999</v>"),
        (SHEET, "<v>12.5</v>", "<v>e5</v>"),
        (SHEET, "<v>12.5</v>", "<v>1&#1;</v>"),
        (SHEET, " s=\"3\"><v>12.5", " s=\"3\" t=\"e\"><v>oops"),
        (SHEET, " s=\"3\"><v>12.5", " s=\"3\" t=\"d\"><v>tomorrow"),
        (SHEET, "<cols>", "<cols><col min=\"1\" max=\"16384\"/>"),
        (TEXTS, "<t>price</t>", "<r><t>pri</t><t>ce</t></r>"),
        (TEXTS, "<t>price</t>", "<t>price&#0;</t>"),
        (TEXTS, "<t>price</t>", "<t>price&#8;</t>"),
        (TEXTS, "<t>price</t>", "<t>price]]></t>"),
        (BOOK, "name=\"orders\"", "name=\"\""),
        (RELATIONS, "rId2", "rId1"),
    ];
    for (part, old, new) in cases {
        let book = common::workbook(&changed(part, old, new));
        let refused = read(&book, &Limits::default()).err();
        assert_eq!(
            refused.map(|refused| refused.code()),
            Some("broken"),
            "{new}"
        );
    }
}

#[test]
fn marks_that_say_two_things_are_refused() {
    let area = "'orders'!$B:$B";
    for (new, code) in [
        ("'other'!$B:$B", "marks-broken"),
        ("'orders'!$B:$C", "marks-broken"),
        ("'orders'!$B$2:$B$9", "marks-broken"),
        ("'it's'!$B:$B", "marks-broken"),
        ("#REF!", "column-deleted"),
        ("'orders'!$D:$D", "column-moved"),
    ] {
        let refused = read(
            &common::workbook(&changed(BOOK, area, new)),
            &Limits::default(),
        );
        assert_eq!(refused.err().unwrap().code(), code, "{new}");
    }
}

#[test]
fn without_marks_only_one_sheet_may_have_the_titles() {
    let names = |parts: &mut Value| {
        let text = parts[BOOK].as_str().unwrap();
        let (before, rest) = text.split_once("<definedNames>").unwrap();
        let (_, behind) = rest.split_once("</definedNames>").unwrap();
        parts[BOOK] = json!(format!("{before}{behind}"));
    };
    let mut one = parts();
    names(&mut one);
    assert!(read(&common::workbook(&one), &Limits::default()).is_ok());

    let second = "<sheet name=\"copy\" sheetId=\"2\" r:id=\"rId1\"/></sheets>";
    let mut two = changed(BOOK, "</sheets>", second);
    names(&mut two);
    let refused = read(&common::workbook(&two), &Limits::default())
        .err()
        .unwrap();
    assert_eq!(refused.code(), "sheet-unknown");

    // a title that stands there twice names no column
    let mut twice = changed(
        SHEET,
        "<c r=\"C1\" s=\"6\" t=\"s\"><v>2</v></c>",
        "<c r=\"C1\" t=\"s\"><v>1</v></c>",
    );
    names(&mut twice);
    let book = common::workbook(&twice);
    let book = Workbook::open(&book, &Limits::default()).unwrap();
    let table = common::table(b"no,name,name\r\n1,a,b\r\n").unwrap();
    let refused = find_places(&book, &table, Allowed::default())
        .err()
        .unwrap();
    assert_eq!(refused.code(), "sheet-unknown");
}

#[test]
fn too_much_is_refused_before_it_is_in_the_memory() {
    let usual = Limits::default();
    let long = format!("<cols long=\"{}\">", "a".repeat(200_000));
    let long = changed(SHEET, "<cols>", &long);
    let merged = "</sheetData><mergeCells><mergeCell ref=\"D1:D2\"/><mergeCell ref=\"E1:E2\"/>\
                  <mergeCell ref=\"F1:F2\"/><mergeCell ref=\"G1:G2\"/><mergeCell ref=\"H1:H2\"/></mergeCells>";
    let merged = changed(SHEET, "</sheetData>", merged);
    let formula = "<c r=\"C3\" s=\"3\"><f t=\"array\" ref=\"A1:C9\">B2</f>";
    let formula = changed(SHEET, "<c r=\"C3\" s=\"3\">", formula);
    for (parts, limits, what) in [
        (
            &long,
            Limits {
                string: 1_000,
                ..usual
            },
            "one start",
        ),
        (&merged, Limits { cells: 9, ..usual }, "merged cells"),
        (&formula, Limits { cells: 9, ..usual }, "formulas"),
        // the five texts have 34 letters
        (&parts(), Limits { texts: 33, ..usual }, "texts"),
    ] {
        let book = common::workbook(parts);
        assert!(read(&book, &usual).is_ok(), "{what}");
        let refused = read(&book, &limits).err().map(|refused| refused.code());
        assert_eq!(refused, Some("too-large"), "{what}");
    }
}

#[test]
fn more_marks_than_a_sheet_has_columns_are_not_kept() {
    let mark = "<definedName name=\"_nm_c00001\" hidden=\"1\">orders!$A:$A</definedName>";
    let marks = mark.repeat(16_385) + "</definedNames>";
    let book = common::workbook(&changed(BOOK, "</definedNames>", &marks));
    let Some(Refused::MarksBroken(what)) = Workbook::open(&book, &Limits::default()).err() else {
        panic!("read");
    };
    assert_eq!(what, "more than a sheet has columns");
}

/// These lists stay in memory as a whole. The last number is what the workbook may have more than it has already.
#[test]
fn a_list_of_the_workbook_has_an_end() {
    let styles = "xl/styles.xml";
    let form = "<numFmt numFmtId=\"#\"/>";
    let relation = "<Relationship Id=\"#\"/>";
    for (what, part, before, [open, entry, close], most) in [
        (
            "too many number forms",
            styles,
            "<fonts ",
            ["<numFmts>", form, "</numFmts>"],
            131_072,
        ),
        (
            "too many forms of cells",
            styles,
            "</cellXfs>",
            ["", "<xf/>", ""],
            131_065,
        ),
        (
            "too many relations",
            RELATIONS,
            "</Relationships>",
            ["", relation, ""],
            9_997,
        ),
        (
            "too many sheets",
            BOOK,
            "</sheets>",
            ["", "<sheet/>", ""],
            9_999,
        ),
    ] {
        let with = |count: usize| {
            let entries = (0..count).map(|number| entry.replace('#', &number.to_string()));
            let entries: String = entries.collect();
            let parts = changed(part, before, &format!("{open}{entries}{close}{before}"));
            read(&common::workbook(&parts), &Limits::default()).err()
        };
        assert_eq!(with(most), None, "{what}");
        assert_eq!(with(most + 1), Some(Refused::TooLarge(what.into())));
    }
}

#[test]
fn all_parts_together_may_not_be_too_long() {
    let parts = parts();
    let used = [BOOK, RELATIONS, SHEET, TEXTS, "xl/styles.xml"];
    let bytes: usize = used
        .iter()
        .map(|part| parts[part].as_str().unwrap().len())
        .sum();
    let book = common::workbook(&parts);
    let limits = |unpacked: usize| Limits {
        unpacked: unpacked as u64,
        ..Limits::default()
    };
    assert!(read(&book, &limits(bytes)).is_ok());
    assert_eq!(
        read(&book, &limits(bytes - 1)).err().unwrap().code(),
        "too-large"
    );
}

#[test]
fn an_empty_zip_and_one_without_a_list_of_types() {
    let empty = ZipWriter::new(std::io::Cursor::new(Vec::new()))
        .finish()
        .unwrap()
        .into_inner();
    assert_eq!(
        read(&empty, &Limits::default()).err().unwrap().code(),
        "not-complete"
    );
    let mut parts = parts();
    parts["[Content_Types].xml"] = Value::Null;
    let book = common::workbook(&parts);
    assert_eq!(
        read(&book, &Limits::default()).err().unwrap().code(),
        "not-xlsx"
    );
}

#[test]
fn a_formula_belongs_to_every_cell_that_it_fills() {
    let formula = "<c r=\"A2\" s=\"1\"><f t=\"array\" ref=\"A2:C3\">D2:F3</f>";
    let mut parts = changed(SHEET, "<c r=\"A2\" s=\"1\">", formula);
    let text = parts[SHEET].as_str().unwrap();
    parts[SHEET] = json!(text.replace("<c r=\"C3\" s=\"3\">", "<c r=\"C3\" s=\"3\"><f>1-0.01</f>"));
    let sheet = sheet_of(&parts);
    let formula = |row, column| {
        let formula = cell_of(&sheet, row, column).formula.as_ref();
        formula.map(|formula| (formula.text.as_str(), formula.row))
    };
    assert_eq!(formula(0, 0), None);
    assert_eq!(formula(1, 0), Some(("D2:F3", 1)));
    assert_eq!(formula(2, 1), Some(("D2:F3", 1)));
    assert_eq!(formula(2, 2), Some(("1-0.01", 2)));

    // the cell with the formula is not the first one of its area: a what-if table
    let formula_below = "<c r=\"A3\" s=\"1\"><f t=\"dataTable\" ref=\"A2:C3\">A9</f>";
    let sheet = sheet_of(&changed(SHEET, "<c r=\"A3\" s=\"1\">", formula_below));
    let rows = [(1, 0), (2, 1), (2, 0)]
        .map(|(row, column)| cell_of(&sheet, row, column).formula.as_ref().unwrap().row);
    assert_eq!(rows, [1, 1, 2]);
}

#[test]
fn an_apostrophe_belongs_to_a_text_that_was_typed() {
    let style = "<xf numFmtId=\"49\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"";
    let styles = changed(
        "xl/styles.xml",
        &format!("{style}/>"),
        &format!("{style} quotePrefix=\"1\"/>"),
    );
    assert_eq!(cell_of(&sheet_of(&styles), 1, 1).look, Look::Mark);
    let mut result = styles.clone();
    let text = result[SHEET].as_str().unwrap();
    result[SHEET] = json!(text.replace(
        "<c r=\"B2\" s=\"2\" t=\"s\"><v>3</v>",
        "<c r=\"B2\" s=\"2\" t=\"str\"><v>a</v>"
    ));
    let sheet = sheet_of(&result);
    assert_eq!(cell_of(&sheet, 1, 1).look, Look::Plain);
    assert_eq!(cell_of(&sheet, 1, 1).value, CellValue::Text("a".into()));
}

#[test]
fn there_is_only_one_zero() {
    let sheet = sheet_of(&changed(SHEET, "<v>12.5</v>", "<v>-0</v>"));
    let CellValue::Number(zero) = cell_of(&sheet, 1, 2).value else {
        panic!("no number");
    };
    assert_eq!(zero.to_bits(), 0.0_f64.to_bits());
}

#[test]
fn how_the_columns_look_comes_from_the_first_window() {
    let view = "</sheetView><sheetView workbookViewId=\"1\"><pane xSplit=\"2\" ySplit=\"7\" state=\"frozen\"/></sheetView></sheetViews>";
    let mut parts = changed(SHEET, "</sheetView></sheetViews>", view);
    let text = parts[SHEET].as_str().unwrap();
    parts[SHEET] = json!(text.replace(
        "<col min=\"2\" max=\"2\" width=\"14\"",
        "<col min=\"2\" max=\"2\" hidden=\"1\" width=\"14\""
    ));
    let sheet = sheet_of(&parts);
    assert_eq!(sheet.frozen, (0, 1));
    assert!(sheet.hidden_columns.iter().eq([&1]));
    assert_eq!(
        (
            sheet.widths.get(&0),
            sheet.widths.get(&1),
            sheet.widths.get(&2)
        ),
        (Some(&8.0), None, Some(&8.0))
    );
}

/// Excel for Windows writes no time, and fills up the first header, so that it can change this part later. The list at the end
/// says nothing of it.
#[test]
fn packed_as_excel_for_windows_does_it() {
    let (mut zip, mut list) = (Vec::new(), Vec::new());
    let parts = parts();
    let parts = parts.as_object().unwrap();
    for (number, (name, text)) in parts.iter().enumerate() {
        let mut packer =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        packer.write_all(text.as_str().unwrap().as_bytes()).unwrap();
        let packed = packer.finish().unwrap();
        let mut sum = flate2::Crc::new();
        sum.update(text.as_str().unwrap().as_bytes());

        let mut header = Vec::new();
        for number in [20, 6, 8, 0, 0x21] {
            header.extend_from_slice(&u16::to_le_bytes(number));
        }
        for number in [
            sum.sum(),
            packed.len() as u32,
            sum.amount(),
            name.len() as u32,
        ] {
            header.extend_from_slice(&number.to_le_bytes());
        }
        list.extend_from_slice(b"PK\x01\x02\x2d\0");
        list.extend_from_slice(&header);
        list.extend_from_slice(&[0; 10]);
        list.extend_from_slice(&(zip.len() as u32).to_le_bytes());
        list.extend_from_slice(name.as_bytes());

        let filler = [&b"\x20\xa2\x04\x02\x28\xa0\0\x02"[..], &[0; 512]].concat();
        let filler = if number == 0 { &filler[..] } else { b"" };
        header[24..].copy_from_slice(&(filler.len() as u16).to_le_bytes());
        for piece in [b"PK\x03\x04", &header[..], name.as_bytes(), filler, &packed] {
            zip.extend_from_slice(piece);
        }
    }
    let (start, count) = (zip.len() as u32, parts.len() as u16);
    zip.extend_from_slice(&list);
    zip.extend_from_slice(b"PK\x05\x06\0\0\0\0");
    zip.extend_from_slice(&[count.to_le_bytes(), count.to_le_bytes()].concat());
    zip.extend_from_slice(&[(list.len() as u32).to_le_bytes(), start.to_le_bytes()].concat());
    zip.extend_from_slice(&[0; 2]);

    let sheet = read(&zip, &Limits::default()).unwrap();
    assert_eq!(cell_of(&sheet, 1, 2).value, CellValue::Number(12.5));

    // the same file, but the list says one byte more than there is, and the header says it too
    let long = |zip: &mut [u8], header: &[u8], size: usize| {
        let name = SHEET.as_bytes();
        let place = zip.windows(name.len()).enumerate();
        let mut places = place.filter(|(at, found)| {
            *found == name && zip[at - header.len()..].starts_with(&header[..4])
        });
        let at = places.next().unwrap().0 - header.len() + size;
        zip[at] += 1;
    };
    let mut lie = zip.clone();
    long(&mut lie, &[b"PK\x03\x04", &[0; 26][..]].concat(), 22);
    long(&mut lie, &[b"PK\x01\x02", &[0; 42][..]].concat(), 24);
    assert_eq!(
        read(&lie, &Limits::default()).err().unwrap().code(),
        "broken"
    );
}

/// Some programs write a part while they pack it. Then its sizes stand behind it, and not in front.
#[test]
fn a_part_with_its_size_behind_it() {
    let mut zip = ZipWriter::new_stream(Vec::new());
    for (name, text) in parts().as_object().unwrap() {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_str().unwrap().as_bytes()).unwrap();
    }
    let book = zip.finish().unwrap().into_inner();
    assert_eq!(
        cell_of(&read(&book, &Limits::default()).unwrap(), 1, 2).value,
        CellValue::Number(12.5)
    );
}
