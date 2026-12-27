//! The commands in a terminal: what they say, the number at their end, and which bytes on the PC are other ones afterwards.

mod fake;
mod work;

use std::path::{Path, PathBuf};

use fake::{Break, DOCUMENTS, EXCEL, HOME, Hold, Pc, Program};
use nomangle_core::{Alphabet, encode};
use nomangle_flow::home::Home;
use nomangle_flow::shared::Settings;
use nomangle_flow::terminal::{self, Command};
use nomangle_flow::texts::{isolated, unframed};
use nomangle_flow::world::{Lang, Trouble, World};
use work::*;

const SAMPLE: &[u8] = include_bytes!("../../../sample/sample-products.csv");
const ENTRY: &str = "the entry in the right-click menu";
/// The first pages of the project. Both show what `check` says about the sample.
const PAGES: [&str; 2] = [
    include_str!("../../../README.md"),
    include_str!("../../../README.ar.md"),
];

/// What happens on the PC in one case of a test.
type Act = fn(&Pc);

fn program(command: Command, lang: Lang) -> impl Fn(Program) -> (String, i32) {
    move |mut world| terminal::run(&mut world, &command, lang)
}

/// Somebody types a command. -> what stands in the terminal, and the number at the end.
fn typed(pc: &Pc, command: Command) -> (String, i32) {
    pc.run(program(command, Lang::En)).unwrap()
}

/// The same, and afterwards every file on the PC is as it was.
fn only_said(pc: &Pc, command: Command) -> (String, i32) {
    let before = everything(pc);
    let answer = typed(pc, command);
    assert_eq!(everything(pc), before);
    answer
}

fn check() -> Command {
    Command::Check(CSV.into())
}

fn undo() -> Command {
    Command::Undo {
        file: CSV.into(),
        list: false,
    }
}

fn list() -> Command {
    Command::Undo {
        file: CSV.into(),
        list: true,
    }
}

fn pc_with(csv: impl AsRef<[u8]>) -> Pc {
    let pc = Pc::new();
    pc.write(CSV, csv);
    pc
}

// ---- help

#[test]
fn the_help_names_every_command() {
    let pc = Pc::new();
    let help = "\
Edit a CSV in Excel. Only your changes go into the file.

nomangle FILE.csv              open the file in Excel
nomangle check FILE.csv        show what Excel alone would change; writes nothing
nomangle undo FILE.csv         bring back the version from before the last writing
nomangle undo FILE.csv --list  list the earlier versions
nomangle remove                delete the entry in the right-click menu and the settings
nomangle --version             the number of this version
--lang en or --lang ar         language of the output

A terminal does not wait for a program with a window. Typed by hand: start /wait nomangle check FILE.csv. \
A script (.cmd) waits by itself, and there nomangle check FILE.csv > OUT.txt works too. \
In PowerShell: nomangle check FILE.csv | Out-Host";
    assert_eq!(typed(&pc, Command::Help), (help.to_owned(), 0));

    let (arabic, code) = pc.run(program(Command::Help, Lang::Ar)).unwrap();
    assert_eq!((arabic.lines().count(), code), (help.lines().count(), 0));
    assert!(arabic.contains("فتح الملف في إكسل"));
    assert_eq!(pc.steps(), [""; 0]);
}

#[test]
fn a_program_with_another_name_calls_itself_so() {
    let pc = Pc::new();
    pc.set(|settings| settings.exe = "C:/Users/Sara/Downloads/nomangle (1).exe".into());
    let (help, _) = typed(&pc, Command::Help);
    assert!(
        help.contains("\n\"nomangle (1)\" check FILE.csv "),
        "{help}"
    );
}

#[test]
fn the_version_is_the_one_of_the_workspace() {
    let version = format!("NoMangle {}", env!("CARGO_PKG_VERSION"));
    assert_eq!(typed(&Pc::new(), Command::Version), (version, 0));
}

#[test]
fn another_command_ends_with_1() {
    let pc = Pc::new();
    let usage = "Unknown command. Help: nomangle --help".to_owned();
    assert_eq!(typed(&pc, Command::Unknown), (usage.clone(), 1));
    // the window is not for a terminal
    assert_eq!(typed(&pc, Command::Window(None)), (usage, 1));
    assert_eq!(pc.steps(), [""; 0]);
}

// ---- check

#[test]
fn check_says_what_excel_alone_would_change() {
    let pc = Pc::new();
    let file = Path::new(DOCUMENTS).join("sample-products.csv");
    pc.write(&file, SAMPLE);
    let (said, code) = only_said(&pc, Command::Check(file));
    let lines = "\
sample-products.csv: 31 rows, 7 columns, UTF-8, comma, every value in quotation marks, line ends LF
sample-products.csv: Excel alone would change at least 121 cells
Zeros in front are lost: 59, for example 0101 -> 101 (row 2, column SKU)
Long numbers lose their last digits: 30, for example 2000000001010 -> 2E+12 (row 2, column Barcode)
Zeros at the end are lost: 28, for example 32.00 -> 32 (row 2, column Price)
Codes become dates: 3, for example 1-2 -> 2-Jan (row 4, column Size)
Codes become powers of ten: 1, for example 11E2 -> 1.10E+03 (row 31, column SKU)
Quotation marks are removed: \"0101\" -> 0101
The line ends change: LF -> CRLF
Nothing was written. Open the file with “nomangle sample-products.csv”, and none of this happens.";
    assert_eq!(said, lines);
    assert_eq!(code, 0);
    let shown = format!("```\n> nomangle check sample-products.csv\n{said}\n```");
    for page in PAGES {
        assert!(page.contains(&shown), "a first page shows another output");
    }
    let steps = ["stamp sample-products.csv", "read sample-products.csv"];
    assert_eq!(pc.steps(), steps, "it only reads");
    assert!(!pc.has_folder(HOME));
}

#[test]
fn check_in_arabic_keeps_every_value_in_its_place() {
    let pc = pc_with("الاسم,المقاس\r\nقهوة عربية,1-2\r\n");
    let (said, code) = pc.run(program(check(), Lang::Ar)).unwrap();
    assert_eq!(code, 0);
    let frames = |sign| said.matches(sign).count();
    assert_eq!(frames('\u{202a}') + frames('\u{202b}'), frames('\u{202c}'));
    let value = |text| format!("{}\u{200f}", isolated(text)); // and what is behind it runs from right to left
    for part in [
        format!("{}: الصفوف 2، الأعمدة 2، ", value("products.csv")),
        format!("مثال: {} ← {}", value("1-2"), value("2-Jan")),
        format!("الصف 2، العمود {}", value("المقاس")),
        // a command runs from left to right as a whole
        format!("«nomangle {}»", value("products.csv")),
    ] {
        assert!(said.contains(&part), "{part}\nis not in\n{said}");
    }
    let (english, _) = typed(&pc, check());
    assert_eq!(unframed(&english), english);
    assert!(english.contains("(row 2, column المقاس)"), "{english}");
}

#[test]
fn check_says_also_when_there_is_little_or_nothing() {
    let none = "Nothing was found that Excel alone would change in this file.";
    let end = "Nothing was written. Open the file with “nomangle products.csv”, and none of this happens.";
    let first = "products.csv: 2 rows, 2 columns, UTF-8";
    for (csv, lines) in [
        (
            "name,colour\r\ncup,red\r\n",
            vec![format!("{first}, comma, line ends CRLF"), none.to_owned()],
        ),
        (
            "name,size\r\ncup,007\r\n",
            vec![
                format!("{first}, comma, line ends CRLF"),
                "products.csv: Excel alone would change at least 1 cell".to_owned(),
                "Zeros in front are lost: 1, for example 007 -> 7 (row 2, column size)".to_owned(),
                end.to_owned(),
            ],
        ),
        (
            "name;colour\ncup;red\n",
            vec![
                format!("{first}, semicolon, line ends LF"),
                "products.csv: Excel alone would show each line in one cell".to_owned(),
                "The columns fall together: semicolon -> each line in one cell".to_owned(),
                "The line ends change: LF -> CRLF".to_owned(),
                end.to_owned(),
            ],
        ),
        // the only value in quotation marks is empty, so there is no example. And nobody knows what the formula gives
        (
            "name,colour\r\n=A1&\"x\",\"\"\r\n",
            vec![
                format!("{first}, comma, quotation marks where they are now, line ends CRLF"),
                "products.csv: Excel alone would change at least 1 cell".to_owned(),
                "Text becomes a formula: 1, for example =A1&\"x\" -> its result (row 2, column name)".to_owned(),
                "Quotation marks are removed".to_owned(),
                end.to_owned(),
            ],
        ),
    ] {
        let answer = only_said(&pc_with(csv), check());
        assert_eq!(answer, (lines.join("\n"), 0), "{csv}");
    }
}

#[test]
fn one_row_and_one_column_have_words_of_their_own() {
    for (csv, form) in [
        ("cup\r\n", "1 value, UTF-8"),
        ("cup,red\r\n", "1 row, 2 columns, UTF-8, comma"),
        ("cup\r\nplate\r\n", "2 rows, 1 column, UTF-8"),
        (
            "cup,red\r\nplate,blue\r\n",
            "2 rows, 2 columns, UTF-8, comma",
        ),
    ] {
        let (said, _) = typed(&pc_with(csv), check());
        let form = format!("products.csv: {form}, line ends CRLF");
        assert_eq!(said.lines().next(), Some(&*form));
    }
}

#[test]
fn a_name_with_a_space_can_be_typed_as_it_is_shown() {
    let pc = Pc::new();
    let file = Path::new(DOCUMENTS).join("my numbers.csv");
    pc.write(&file, "phone\n07700900109\n");
    let (said, _) = typed(&pc, Command::Check(file));
    let form = "my numbers.csv: 2 rows, 1 column, UTF-8, line ends LF\n";
    assert!(said.starts_with(form), "{said}");
    assert!(said.contains("“nomangle \"my numbers.csv\"”"), "{said}");
}

#[test]
fn check_says_why_a_file_is_no_table() {
    for (csv, reason) in [
        ("", "The file is empty."),
        ("%PDF-1.7 …", "This is a PDF, only its name ends with .csv."),
        (
            "a,b\n1,cup\n2,\"cup, small\n3,plate\n",
            "In line 3 a quotation mark is opened and never closed. After it, nobody can say where a value ends.\n\
             Export the file again, or correct this line in Notepad:\n\
             3  2,\"cup, small",
        ),
    ] {
        let answer = only_said(&pc_with(csv), check());
        assert_eq!(answer, (format!("nomangle: {reason}"), 2));
    }
}

#[test]
fn check_says_what_windows_has_against_it() {
    let cases: [(Act, &str); 6] = [
        (|pc| pc.delete(CSV), "The file is not there any more."),
        (
            |pc| pc.open(CSV, EXCEL, Hold::Shut),
            "Microsoft Excel has the file open",
        ),
        (
            |pc| pc.mark(CSV, |file| file.only_in_the_cloud = true),
            "The file is only in the cloud at the moment",
        ),
        (
            |pc| pc.unplug("C:"),
            "The drive or the network folder with this file cannot be reached",
        ),
        (
            |pc| pc.at("read products.csv", Break::Error(Trouble::NoRight)),
            "Windows does not let you read this file.",
        ),
        (
            |pc| pc.at("read products.csv", Break::Error(Trouble::Other(1117))),
            "Windows says: ",
        ),
    ];
    for (act, reason) in cases {
        let pc = pc_with(ONE);
        act(&pc);
        let (said, code) = typed(&pc, check());
        assert!(said.starts_with(&format!("nomangle: {reason}")), "{said}");
        assert_eq!((said.lines().count(), code), (1, 2), "{said}");
    }
}

#[test]
fn a_file_that_is_too_big_is_not_even_read() {
    let pc = pc_with(ONE);
    pc.mark(CSV, |file| file.size = Some((256 << 20) + 1));
    let answer = "nomangle: It is bigger than 256 MB.".to_owned();
    assert_eq!(typed(&pc, check()), (answer, 2));
    assert_eq!(pc.steps(), ["stamp products.csv"]);
    pc.mark(CSV, |file| file.size = Some(256 << 20));
    assert_eq!(typed(&pc, check()).1, 0);
}

/// The alphabet has to be guessed, and in a terminal nobody is asked.
#[test]
fn check_does_not_guess_an_alphabet() {
    let old = Alphabet::Windows(1256);
    let pc = pc_with(encode("الاسم;الرقم\r\nسمير;007\r\n", old).unwrap());
    let (said, code) = only_said(&pc, check());
    assert_eq!(
        said,
        "nomangle: products.csv does not say in which encoding it was written. \
         Open it with “nomangle products.csv” and choose the encoding there."
    );
    assert_eq!(code, 2);

    // once she has chosen it in the window, it is known
    choose_the_alphabet(&pc, CSV, old);
    let (said, code) = only_said(&pc, check());
    let form = "2 rows, 2 columns, Windows-1256, semicolon, line ends CRLF";
    assert!(
        said.starts_with(&format!("products.csv: {form}\n")),
        "{said}"
    );
    assert_eq!(code, 0);

    // a file that says it by itself needs nobody
    pc.write(CSV, ONE);
    assert!(typed(&pc, check()).0.contains("2 columns, UTF-8, comma"));
}

/// Windows allows names that no text can hold.
fn no_text() -> PathBuf {
    #[cfg(unix)]
    let name = std::os::unix::ffi::OsStringExt::from_vec(b"products\xff.csv".to_vec());
    #[cfg(windows)]
    let name = std::os::windows::ffi::OsStringExt::from_wide(&[0x70, 0xd800, 0x2e, 0x63]);
    let name: std::ffi::OsString = name;
    Path::new(DOCUMENTS).join(name)
}

#[test]
fn a_name_that_is_no_text_is_refused_by_every_command() {
    for command in [
        Command::Check(no_text()),
        Command::Undo {
            file: no_text(),
            list: true,
        },
    ] {
        let (said, code) = only_said(&Pc::new(), command);
        let reason = "nomangle: The name of this file or of one of its folders holds signs that are no text.";
        assert!(said.starts_with(reason), "{said}");
        assert_eq!(code, 2);
    }
}

// ---- undo

fn folder_said() -> String {
    folder_of(CSV).to_string_lossy().into_owned()
}

/// With the sign between folder and file that this system uses, as the program writes it.
fn version_said(number: u32) -> String {
    let path = folder_of(CSV).join(format!("backup-{number:04}.csv"));
    path.to_string_lossy().into_owned()
}

#[test]
fn undo_brings_back_the_version_from_before_and_the_next_one_takes_that_back() {
    let pc = pc_with_versions();
    let line = |time: &str, number| {
        let path = version_said(number);
        format!(
            "products.csv is as it was {time}. The version from before this step is kept: {path}"
        )
    };
    assert_eq!(typed(&pc, undo()), (line("today at 09:20", 3), 0));
    assert_eq!(pc.read(CSV).unwrap(), TWO);
    assert_eq!(pc.read(version_said(3)).unwrap(), THREE);
    let log = pc.read(Path::new(HOME).join("log.txt")).unwrap();
    assert_eq!(log, b"2026-12-26T10:00:00 undone\r\n");

    pc.clock("2026-12-27T08:00:00");
    assert_eq!(typed(&pc, undo()), (line("yesterday at 10:00", 4), 0));
    assert_eq!(pc.read(CSV).unwrap(), THREE);
    assert_eq!(pc.list(DOCUMENTS), ["products.csv"]);
}

#[test]
fn the_versions_are_listed_with_the_names_of_their_files() {
    let pc = pc_with_versions();
    let where_they_are = format!("The earlier versions are here: {}", folder_said());
    let lines = [
        "backup-0002.csv  Today at 09:20, before 1 change",
        "backup-0001.csv  Yesterday at 14:30, the file as you opened it the first time",
        &where_they_are,
    ];
    assert_eq!(only_said(&pc, list()), (lines.join("\n"), 0));

    typed(&pc, undo());
    let lines = [
        "backup-0003.csv  Today at 10:00, before an earlier version was brought back",
        lines[1],
        &where_they_are,
    ];
    assert_eq!(only_said(&pc, list()), (lines.join("\n"), 0));
}

#[test]
fn undo_without_an_earlier_version_makes_no_folder() {
    let answer = "nomangle: There is no earlier version of products.csv.".to_owned();
    let new = pc_with(ONE);
    for command in [undo(), list()] {
        assert_eq!(only_said(&new, command), (answer.clone(), 2));
    }
    assert!(!new.has_folder(HOME));

    // opened, but nothing was written yet
    let opened = pc_with_saved_work();
    for command in [undo(), list()] {
        assert_eq!(only_said(&opened, command), (answer.clone(), 2));
    }
}

/// Two programs would write the same `state.json`, and one of them would lose a version.
#[test]
fn undo_touches_nothing_while_a_window_has_the_file() {
    let pc = pc_with_versions();
    let window = pc.start();
    assert!(window.claim(Path::new(CSV)));
    let answer = "nomangle: products.csv is still open in Excel. Save and close it first.";
    for command in [undo(), list()] {
        assert_eq!(only_said(&pc, command), (answer.to_owned(), 2));
    }
    drop(window);
    assert_eq!(typed(&pc, undo()).1, 0);
}

#[test]
fn undo_leaves_what_somebody_else_has_written() {
    let pc = pc_with_versions();
    pc.write(CSV, FOREIGN);
    let (said, code) = typed(&pc, undo());
    let folder = folder_said();
    let reason = "products.csv was changed after NoMangle wrote it, so nothing was brought back.";
    let answer = format!("nomangle: {reason}\nThe earlier versions are here: {folder}");
    assert_eq!((said, code), (answer, 2));
    assert_eq!(pc.read(CSV).unwrap(), FOREIGN);
    let log = pc.read(Path::new(HOME).join("log.txt")).unwrap();
    assert_eq!(log, b"2026-12-26T10:00:00 stopped why=csv-changed\r\n");
}

#[test]
fn undo_says_why_it_was_not_possible() {
    let is_here = format!("The earlier versions are here: {}", folder_said());
    let version = version_said(2);
    let cases: [(Act, &str, &str); 8] = [
        (
            |pc| pc.open(CSV, EXCEL, Hold::Firm),
            "Microsoft Excel has the CSV open. Close it there and try again.",
            "",
        ),
        (
            |pc| pc.mark(CSV, |file| file.read_only = true),
            "The CSV is write-protected, or Windows does not let you change it.",
            "",
        ),
        (
            |pc| pc.leave_room(Some(0)),
            "The backup could not be made, and NoMangle never writes without one.\nThere is not enough space on the disk.",
            "",
        ),
        (
            |pc| pc.guard(DOCUMENTS, Trouble::Protected),
            "Windows protects this folder from programs that it does not know. Allow NoMangle in Windows Security under “Ransomware protection”, then try again. The finished CSV is safe here:",
            &version,
        ),
        (
            |pc| pc.mark(CSV, |file| file.second_name = true),
            "This CSV has a second name in another place (a hard link), and the old content would stay there. So NoMangle does not replace it.",
            &is_here,
        ),
        (
            |pc| {
                pc.at(
                    "new products.csv.nomangle.tmp",
                    Break::Error(Trouble::Other(1117)),
                )
            },
            "The new file could not be written into the folder of the CSV.\nWindows says: ",
            "",
        ),
        (
            |pc| pc.delete(CSV),
            "The CSV is not in its place any more. Somebody has moved, renamed or deleted it.",
            &is_here,
        ),
        (
            |pc| pc.write(folder_of(CSV).join("backup-0002.csv"), "opened in Excel"),
            "This earlier version was changed or removed after NoMangle kept it, so it was not brought back. Choose another one.",
            &is_here,
        ),
    ];
    for (act, reason, end) in cases {
        let pc = pc_with_versions();
        act(&pc);
        let csv = pc.read(CSV);
        let (said, code) = typed(&pc, undo());
        assert!(said.starts_with(&format!("nomangle: {reason}")), "{said}");
        assert!(said.ends_with(end), "{said}\ndoes not end with\n{end}");
        assert_eq!((pc.read(CSV), code), (csv, 2), "{said}");
    }
}

/// The two rarest ends: not refused, and not done either. So the number is the one for something unexpected.
#[test]
fn undo_ends_with_3_when_nobody_knows_what_stands_in_the_csv() {
    let lost = pc_with_versions();
    lost.at("swap products.csv", Break::Lost);
    lost.at("place products.csv", Break::Error(Trouble::Network));
    let (said, code) = typed(&lost, undo());
    let head = "nomangle: products.csv is not in its place at the moment\nWriting broke off, ";
    let where_they_are = format!("\nThe earlier versions are here: {}", folder_said());
    assert!(said.starts_with(head), "{said}");
    assert!(said.ends_with(&where_they_are), "{said}");
    assert_eq!(code, 3);
    let (_, code) = typed(&lost, list());
    assert_eq!(code, 0, "the next start brings the old file home");
    assert_eq!(lost.read(CSV).unwrap(), THREE);

    let other = pc_with_versions();
    other.after("swap products.csv", |pc| pc.write(CSV, FOREIGN));
    let (said, code) = typed(&other, undo());
    let head =
        "nomangle: products.csv does not hold what was written\nNoMangle read the file again ";
    assert!(said.starts_with(head), "{said}");
    assert!(said.ends_with(&where_they_are), "{said}");
    assert_eq!(code, 3);
}

/// The first thing is always to see how far the last writing came. When that is not possible, nothing is done and no version is named.
#[test]
fn undo_does_not_guess_how_the_last_writing_ended() {
    for command in [undo(), list()] {
        // a virus scanner looks at our file just now
        let pc = pc_with_versions();
        pc.at("read state.json", Break::Error(Trouble::InUse));
        let (said, code) = only_said(&pc, command.clone());
        assert!(!said.contains("no earlier version"), "{said}");
        assert_eq!(code, 2);

        // the CSV is lost, and still it cannot be brought home
        let network = || Break::Error(Trouble::Network);
        let lost = pc_with_versions();
        lost.at("swap products.csv", Break::Lost);
        lost.at("place products.csv", network());
        let (first, _) = typed(&lost, undo());
        lost.at("place products.csv", network());
        assert_eq!(typed(&lost, command), (first, 3));
        assert_eq!(lost.read(CSV), None);
    }
}

#[test]
fn undo_can_break_off_at_every_step() {
    let pc = pc_with_versions();
    let count = pc.breaks(program(undo(), Lang::En), |pc, case| {
        pc.switch_on();
        // whatever comes next tidies up
        assert_eq!(typed(pc, list()).1, 0, "{case}");
        let csv = pc.read(CSV).unwrap();
        assert!(csv == TWO || csv == THREE, "{case}");
        for version in [ONE, TWO, THREE] {
            assert!(is_somewhere(pc, version), "{case}");
        }
        assert_eq!(pc.list(DOCUMENTS), ["products.csv"], "{case}");
    });
    assert!(count > 100, "{count}");
}

// ---- remove

fn pc_with_settings(pc: Pc) -> Pc {
    pc.set(|settings| settings.menu_entry = true);
    pc.run(|world| {
        let chosen = |settings: &mut Settings| settings.language = Some(Lang::Ar);
        Home(&world).change_settings(chosen).unwrap();
    });
    pc
}

#[test]
fn remove_says_what_is_gone_and_what_stays() {
    let versions = pc_with_settings(pc_with_versions());
    let kept = format!("Removed: {ENTRY} and the settings. Kept: {HOME}");
    assert_eq!(typed(&versions, Command::Remove), (kept, 0));
    assert!(!versions.has_entry());
    assert!(is_somewhere(&versions, ONE) && is_somewhere(&versions, TWO));
    assert_eq!(on_top(&versions), [""; 0]);
    assert_eq!(
        typed(&versions, undo()).1,
        0,
        "its versions are still known"
    );

    // opened once, and nothing was written: nothing is worth keeping
    let little = pc_with_settings(pc_with_a_csv());
    little.run(|world| start(&world, CSV).unwrap());
    let removed = format!("Removed: {ENTRY} and the settings.");
    assert_eq!(typed(&little, Command::Remove), (removed, 0));
    assert!(!little.has_entry() && !little.has_folder(HOME));

    let none = "There was nothing to remove.".to_owned();
    assert_eq!(typed(&little, Command::Remove), (none, 0));
    assert_eq!(everything(&little).len(), 1, "only the CSV");
}

#[test]
fn remove_touches_nothing_when_it_says_no() {
    let open = "products.csv is still open in Excel. Save and close it first.";
    let pending = "products.csv has changes that are not written yet.\n\
        Open it in NoMangle once more, and write them or choose “Start again from the CSV”.";
    let menu = "The right-click menu could not be changed.";
    let cases: [(Act, bool, &str); 3] = [
        (|pc| pc.open(WORKBOOK, EXCEL, Hold::Firm), false, open),
        (|_| {}, false, pending),
        (
            |pc| pc.at("entry off", Break::Error(Trouble::NoRight)),
            true,
            menu,
        ),
    ];
    for (act, is_all_written, reason) in cases {
        let pc = pc_with_settings(pc_with_saved_work());
        if is_all_written {
            pc.run(|world| take(&world, CSV).unwrap().seen(&world, SAVED, true));
        }
        act(&pc);
        let answer = (format!("nomangle: {reason}"), 2);
        assert_eq!(only_said(&pc, Command::Remove), answer);
        assert!(pc.has_entry());
    }

    let pc = pc_with_settings(pc_with_versions());
    let window = pc.start();
    assert!(window.claim(Path::new(CSV)));
    let answer = (format!("nomangle: {open}"), 2);
    assert_eq!(only_said(&pc, Command::Remove), answer);
    assert!(pc.has_entry());
}
