//! The names of the files that we make, from the name of a CSV.

use std::ffi::OsStr;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::texts::Words;
use crate::world::Moment;

/// Excel opens no file whose path is longer, with all its folders.
const LONGEST_FOR_EXCEL: usize = 218;
/// Windows takes no longer name for one file or folder.
const LONGEST_NAME: usize = 255;
/// Only a help for people who look into our folder. The letters behind it make the difference.
const LONGEST_LABEL: usize = 60;

/// `products.csv` for `C:\Users\Sara\Documents\products.csv`.
pub fn name_of(path: &Path) -> String {
    let name = path.file_name().map(OsStr::to_string_lossy);
    name.unwrap_or_default().into_owned()
}

/// `products` and `.csv`. A name that only begins with a dot has no end.
fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        None | Some(0) => (name, ""),
        Some(dot) => name.split_at(dot),
    }
}

/// `products (2).csv`, or the name as it is for the first one.
pub fn numbered(name: &str, number: usize) -> String {
    let (stem, end) = split(name);
    match number {
        ..2 => name.to_owned(),
        _ => format!("{stem} ({number}){end}"),
    }
}

/// The workbook for a CSV, in our folder: `products.csv.xlsx`, and `products (2).csv.xlsx` for another file with this name.
///
/// Excel has trouble with `[` and `]` in a name, and with a long path. So a long name is cut.
pub fn workbook(csv: &Path, number: usize, home: &Path) -> String {
    let name = name_of(csv).replace('[', "(").replace(']', ")");
    let (stem, end) = split(&name);
    let around = units(&format!("/{}.xlsx", numbered(end, number)));
    let room = LONGEST_FOR_EXCEL.saturating_sub(units(&home.to_string_lossy()) + around);
    let name = format!("{}{end}", cut(stem, room));
    format!("{}.xlsx", numbered(&name, number))
}

/// `products.csv-1a2b3c4d`: the name, and the first letters of the sha256 of the full path. Large or small letters make no difference in it.
pub fn folder(csv: &Path, number: usize) -> String {
    let path = csv.to_string_lossy().to_lowercase();
    let label = cut(&name_of(csv), LONGEST_LABEL).to_owned();
    let letters: String = sha256(path.as_bytes()).chars().take(8).collect();
    match number {
        ..2 => format!("{label}-{letters}"),
        _ => format!("{label}-{letters}-{number}"),
    }
}

/// `products (my changes).csv`, then `products (my changes) 2.csv`.
pub fn second(w: Words, csv: &Path, number: usize) -> String {
    let name = name_of(csv);
    let (stem, end) = split(&name);
    let end = match number {
        ..2 => end.to_owned(),
        _ => format!(" {number}{end}"),
    };
    let around = units(&w.t("conflict.newname", &[("name", ""), ("ext", &end)]));
    let stem = cut(stem, LONGEST_NAME.saturating_sub(around));
    w.t("conflict.newname", &[("name", stem), ("ext", &end)])
}

/// A workbook from before, by the time when somebody last saved it: `2026-12-25 07.14.xlsx`.
pub fn old_workbook(saved: Moment, number: usize) -> String {
    let (day, clock) = (saved.to_string(), saved.clock().replace(':', "."));
    let day = day.split('T').next().unwrap_or_default();
    numbered(&format!("{day} {clock}.xlsx"), number)
}

/// By this they are sorted: the time in the name, and the number behind it. `None`: we never gave this name.
pub fn age(old_workbook: &str) -> Option<(&str, usize)> {
    let name = old_workbook.strip_suffix(".xlsx")?;
    let (time, number) = match name.split_once(" (") {
        None => (name, 1),
        Some((time, number)) => (time, number.strip_suffix(')')?.parse().ok()?),
    };
    let moment = format!("{}:00", time.replace(' ', "T").replace('.', ":"));
    moment.parse::<Moment>().ok()?;
    Some((time, number))
}

/// Windows counts so: a letter from outside the first 65,536 is two.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

fn cut(text: &str, room: usize) -> &str {
    let mut used = 0;
    let end = text.char_indices().find(|(_, letter)| {
        used += letter.len_utf16();
        used > room
    });
    end.map_or(text, |(at, _)| text[..at].trim_end())
}

pub(crate) fn sha256(data: &[u8]) -> String {
    let bytes = Sha256::digest(data);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Lang;

    const HOME: &str = "C:/Users/Sara/NoMangle";

    #[test]
    fn a_workbook_is_called_like_its_csv() {
        for (csv, number, name) in [
            ("C:/a/products.csv", 1, "products.csv.xlsx"),
            ("C:/a/products.csv", 2, "products (2).csv.xlsx"),
            ("C:/a/list[1].csv", 1, "list(1).csv.xlsx"),
            ("C:/a/no end", 3, "no end (3).xlsx"),
            ("C:/a/.csv", 1, ".csv.xlsx"),
            ("C:/a/v1.2 final.txt", 2, "v1.2 final (2).txt.xlsx"),
            ("C:/a/الموظفون.csv", 1, "الموظفون.csv.xlsx"),
        ] {
            let made = workbook(Path::new(csv), number, Path::new(HOME));
            assert_eq!(made, name, "{csv}");
        }
    }

    #[test]
    fn excel_can_open_a_workbook_with_the_longest_name() {
        for letter in ["a", "م", "🌴"] {
            let csv = format!("C:/a/{}.csv", letter.repeat(251 / units(letter)));
            for number in [1, 2, 99] {
                let name = workbook(Path::new(&csv), number, Path::new(HOME));
                let path = format!("{HOME}/{name}");
                assert!((200..=218).contains(&units(&path)), "{path}");
                assert!(name.ends_with(".csv.xlsx"));
            }
        }
    }

    #[test]
    fn one_folder_for_each_path_whatever_letters_somebody_types() {
        let name = |csv: &str| folder(Path::new(csv), 1);
        assert_eq!(name("C:/a/products.csv"), "products.csv-3ea59bd2");
        assert_ne!(name("C:/a/products.csv"), name("C:/b/products.csv"));
        let letters = |name: String| name.rsplit_once('-').map(|(_, letters)| letters.to_owned());
        assert_eq!(
            letters(name("C:/A/Products.CSV")),
            letters(name("C:/a/products.csv"))
        );
        assert_eq!(
            folder(Path::new("C:/a/products.csv"), 2),
            name("C:/a/products.csv") + "-2"
        );
        let long = name(&format!("C:/a/{}.csv", "long ".repeat(50)));
        assert!(
            long.starts_with("long long") && long.len() <= 60 + 9,
            "{long}"
        );
    }

    #[test]
    fn a_second_file_says_whose_changes_it_holds() {
        let (en, ar) = (Words(Lang::En), Words(Lang::Ar));
        let csv = Path::new("C:/a/products.csv");
        assert_eq!(second(en, csv, 1), "products (my changes).csv");
        assert_eq!(second(en, csv, 2), "products (my changes) 2.csv");
        assert_eq!(
            second(ar, Path::new("C:/a/الموظفون.csv"), 1),
            "الموظفون (تعديلاتي).csv"
        );
        assert_eq!(second(en, Path::new("C:/a/data"), 3), "data (my changes) 3");
        let long = format!("C:/a/{}.csv", "a".repeat(251));
        assert_eq!(units(&second(en, Path::new(&long), 2)), 255);
    }

    #[test]
    fn old_workbooks_are_sorted_by_time() {
        let name = |moment: &str, number| old_workbook(moment.parse().unwrap(), number);
        assert_eq!(name("2026-12-25T07:14:59", 1), "2026-12-25 07.14.xlsx");
        assert_eq!(name("2026-12-25T07:14:59", 2), "2026-12-25 07.14 (2).xlsx");
        let times = [
            "2026-12-25T07:14:59",
            "2026-12-25T19:14:00",
            "2027-01-02T00:00:00",
        ];
        let names: Vec<String> = times
            .iter()
            .flat_map(|time| [1, 2, 10].map(|number| name(time, number)))
            .collect();
        assert!(names.iter().map(|name| age(name)).is_sorted());
        assert_eq!(
            age("2026-12-25 07.14 (2).xlsx"),
            Some(("2026-12-25 07.14", 2))
        );
        for foreign in [
            "prices.xlsx",
            "2026-12-25.xlsx",
            "2026-12-25 07.14.csv",
            "2026-13-25 07.14.xlsx",
            "2026-12-25 07.14 (x).xlsx",
        ] {
            assert_eq!(age(foreign), None, "{foreign}");
        }
    }
}
