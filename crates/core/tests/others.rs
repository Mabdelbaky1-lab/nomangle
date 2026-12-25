//! Two strangers read what we write. `calamine` opens our workbooks and `csv` reads the CSV files, and both must see the
//! same cells as we do, in every file that stands in `vectors/` and `sample/`.

mod common;

use std::collections::BTreeSet;
use std::io::Cursor;
use std::path::Path;
use std::sync::LazyLock;

use calamine::{Data, Range, Reader, Xlsx};
use nomangle_core::*;
use serde_json::Value;

/// Every CSV that a test file holds: before the work, after it, and as it stands on the disk.
fn collect(case: &Value, found: &mut BTreeSet<Vec<u8>>) {
    let object = match case {
        Value::Object(object) => object,
        Value::Array(list) => return list.iter().for_each(|case| collect(case, found)),
        _ => return,
    };
    for (name, value) in object {
        match (name.as_str(), value.as_str()) {
            ("csv" | "disk" | "clear", Some(text)) => drop(found.insert(text.into())),
            ("csv64" | "new64", Some(text)) => drop(found.insert(common::base64(text))),
            // the new text of one cell has the same name
            ("new", Some(text)) if object.contains_key("csv") => drop(found.insert(text.into())),
            _ => collect(value, found),
        }
    }
}

fn collect_folder(folder: &Path, found: &mut BTreeSet<Vec<u8>>) {
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_some_and(|ending| ending == "csv") {
            found.insert(std::fs::read(path).unwrap());
        }
    }
}

/// All files that can be opened.
static TABLES: LazyLock<Vec<Table>> = LazyLock::new(|| {
    let mut found = BTreeSet::new();
    for name in [
        "2-fields",
        "3-cells",
        "9-real-excel",
        "11-changes",
        "13-commit",
        "14-layout",
    ] {
        collect(&common::json(&format!("{name}.json")), &mut found);
    }
    for name in [
        "8-attacks",
        "10-generated",
        "15-answers",
        "16-books",
        "17-second-save",
        "18-two-doubts",
    ] {
        common::lines(&format!("{name}.jsonl.gz")).for_each(|case| collect(&case, &mut found));
    }
    found.insert(common::bytes("11-many.csv.gz"));
    found.insert(common::bytes("real-excel/5-utf8-20000-rows.csv.gz"));
    collect_folder(&common::place("real-excel"), &mut found);
    collect_folder(&common::place("../sample"), &mut found);
    found
        .iter()
        .filter_map(|data| common::table(data).ok())
        .collect()
});

/// All tables, shared among the cores of the machine. -> what `look` has counted
fn count_in_all(look: impl Fn(&Table) -> usize + Sync) -> usize {
    let tables = &*TABLES;
    assert!(tables.len() > 15_000, "only {} files", tables.len());
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let look = |tables: &[Table]| tables.iter().map(&look).sum::<usize>();
    let count = std::thread::scope(|scope| {
        let parts = tables.chunks(tables.len().div_ceil(threads));
        let running: Vec<_> = parts.map(|part| scope.spawn(move || look(part))).collect();
        running.into_iter().map(|part| part.join().unwrap()).sum()
    });
    println!("{} files, {count} cells", tables.len());
    count
}

fn first_sheet(table: &Table) -> Range<Data> {
    let mut book = Cursor::new(Vec::new());
    write_workbook(table, "orders", &Layout::default(), &mut book).unwrap();
    let mut book: Xlsx<_> = calamine::open_workbook_from_rs(book).unwrap();
    book.worksheet_range("orders").unwrap()
}

#[test]
fn calamine_sees_the_cells_that_we_put_into_the_workbook() {
    let count = count_in_all(|table| {
        let sheet = first_sheet(table);
        let mut count = 0;
        for row in 0..table.rows.len() {
            for column in 0..table.width {
                let seen = sheet.get_value((row as u32, column as u32));
                let is_same = match (table.put(row, column), seen) {
                    (Put::Empty, None | Some(Data::Empty)) => true,
                    (Put::Number(number), Some(Data::Float(seen))) => number == *seen,
                    (Put::Text(text), Some(Data::String(seen))) => text == *seen,
                    _ => false,
                };
                assert!(is_same, "{:?}, {seen:?}", table.put(row, column));
                count += 1;
            }
        }
        count
    });
    assert!(count > 100_000, "{count}");
}

/// `"Example" One`: a quote that ends before the field does. Every program reads that in its own way, and we keep it as it is.
fn has_broken_quotes(table: &Table) -> bool {
    let fields =
        |row: usize| (0..table.rows[row].fields.len()).map(move |column| table.raw(row, column));
    let mut raw = (0..table.rows.len()).flat_map(fields);
    raw.any(|raw| raw.starts_with('"') && text_of(raw) == raw)
}

#[test]
fn csv_reads_the_same_fields() {
    let broken = TABLES
        .iter()
        .filter(|table| has_broken_quotes(table))
        .count();
    println!("{broken} files with broken quotes are left out");
    assert!(broken * 20 < TABLES.len());
    let count = count_in_all(|table| {
        if has_broken_quotes(table) {
            return 0;
        }
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .delimiter(table.separator as u8)
            .from_reader(table.text.as_bytes());
        let seen: Vec<Vec<String>> = reader
            .records()
            .map(|record| record.unwrap().iter().map(str::to_owned).collect())
            .collect();
        // an empty line is a row for us, and `csv` goes on to the next one
        let is_line =
            |row: &usize| table.rows[*row].fields.len() > 1 || !table.raw(*row, 0).is_empty();
        let texts = |row| table.texts(row).map(String::from).collect();
        let ours: Vec<Vec<String>> = (0..table.rows.len()).filter(is_line).map(texts).collect();
        assert_eq!(seen, ours, "{:?}", table.text);
        ours.iter().map(Vec::len).sum()
    });
    assert!(count > 100_000, "{count}");
}
