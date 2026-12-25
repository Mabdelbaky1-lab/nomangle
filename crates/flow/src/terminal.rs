//! `check`, `undo` and `remove` in a terminal: the same rules as in the windows, other words around them. Nothing is asked here: where a window would ask,
//! a command says no and has touched nothing.

use std::path::{Path, PathBuf};

use nomangle_core::{Alphabet, FileHarm, Harm, HarmAt, Stop, Table, damage, short_pair};

use crate::csv::{self, Csv, NotOpened};
use crate::folder::{Folder, Stopped};
use crate::harm;
use crate::home::{Home, Removed};
use crate::names::name_of;
use crate::reasons;
use crate::shape::Shape;
use crate::shared::Logged;
use crate::texts::{Words, isolated, number, shown, unframed};
use crate::world::{Lang, Trouble, World};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Command {
    /// Without a command: the window. Nothing for the terminal.
    Window(Option<PathBuf>),
    Check(PathBuf),
    Undo {
        file: PathBuf,
        list: bool,
    },
    Remove,
    Help,
    Version,
    /// Something else was typed.
    Unknown,
}

/// The number at the end: a script goes by it.
const DONE: i32 = 0;
const WRONG_COMMAND: i32 = 1;
const NOTHING_TOUCHED: i32 = 2;
const UNEXPECTED: i32 = 3;

/// Why a command was not carried out, and the number at the end.
struct No {
    why: Vec<String>,
    code: i32,
}

impl From<Vec<String>> for No {
    fn from(why: Vec<String>) -> No {
        No {
            why,
            code: NOTHING_TOUCHED,
        }
    }
}

/// -> the text for the terminal, without a line end behind the last line, and the number at the end: 0 done, 1 wrong command, 2 nothing touched,
/// 3 unexpected.
pub fn run<W: World>(world: &mut W, command: &Command, lang: Lang) -> (String, i32) {
    let w = Words(lang);
    let terminal = Terminal { world, w };
    let (lines, code) = match command {
        Command::Check(file) => terminal.answer(terminal.check(file)),
        Command::Undo { file, list: false } => terminal.answer(terminal.undo(file)),
        Command::Undo { file, list: true } => terminal.answer(terminal.list(file)),
        Command::Remove => terminal.answer(terminal.remove()),
        Command::Help => (terminal.help(), DONE),
        Command::Version => {
            let version = format!("{} {}", w.app(), env!("CARGO_PKG_VERSION"));
            (vec![version], DONE)
        }
        // the program opens its window before it comes here
        Command::Window(_) | Command::Unknown => {
            (vec![terminal.line("cli.usage", &[])], WRONG_COMMAND)
        }
    };
    let said = lines.join("\n");
    match lang {
        // English runs from left to right already, and a script reads this
        Lang::En => (unframed(&said), code),
        Lang::Ar => (said, code),
    }
}

struct Terminal<'w, W> {
    world: &'w W,
    w: Words,
}

impl<W: World> Terminal<'_, W> {
    fn answer(&self, result: Result<Vec<String>, No>) -> (Vec<String>, i32) {
        result.map_or_else(
            |no| {
                let name = isolated(&self.name());
                let values = [("exe", &*name), ("reason", &*no.why.join("\n"))];
                (vec![self.w.t("cli.error", &values)], no.code)
            },
            |lines| (lines, DONE),
        )
    }

    /// The name of this program, as this person knows it: the .exe can have another one.
    fn name(&self) -> String {
        let exe = self.world.exe();
        let name = exe.file_stem().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    /// A line with a command in it. Somebody can type `{exe}` as it stands there.
    fn line(&self, key: &str, values: &[(&str, &str)]) -> String {
        let exe = isolated(&as_typed(&self.name()));
        self.w.t(key, &[&[("exe", &*exe)], values].concat())
    }

    fn help(&self) -> Vec<String> {
        let commands = [
            "cli.help.open",
            "cli.help.check",
            "cli.help.undo",
            "cli.help.undo.list",
            "cli.help.remove",
            "cli.help.version",
            "cli.help.lang",
        ];
        let commands = commands.map(|key| self.line(key, &[]));
        let first = [self.w.t("app.line", &[]), String::new()];
        let last = [String::new(), self.line("cli.help.wait", &[])];
        first.into_iter().chain(commands).chain(last).collect()
    }

    // ---- check: it reads, and that is all

    fn check(&self, path: &Path) -> Result<Vec<String>, No> {
        let (w, table, region) = (self.w, self.table(path)?, self.world.region());
        let file = name_of(path);
        let found = damage(&table, &region);
        let values = harm::most_first(&found);
        let whole = harm::examples(w, &table, &region, &found.file);
        let mut lines = vec![self.form(&file, &table)];
        if values.is_empty() && whole.is_empty() {
            lines.push(w.t("cli.check.none", &[]));
            return Ok(lines);
        }
        lines.push(harm::headline(w, &file, &found));
        lines.extend(values.into_iter().map(|kind| self.harmed(&table, kind)));
        lines.extend(whole.into_iter().map(|kind| self.harmed_as_a_whole(kind)));
        let file = isolated(&as_typed(&file));
        lines.push(self.line("cli.check.end", &[("file", &file)]));
        Ok(lines)
    }

    /// When the file does not say its alphabet, the one counts that the person has chosen in the window. Nobody is asked here.
    fn table(&self, path: &Path) -> Result<Box<Table>, No> {
        let read = |chosen| self.read(path, chosen);
        if let Some(table) = read(None)? {
            return Ok(table);
        }
        let known = Home(self.world).find(path).ok().flatten();
        let chosen = known.and_then(|folder| folder.card.letters);
        if let Some(table) = chosen.map(|_| read(chosen)).transpose()?.flatten() {
            return Ok(table);
        }
        let file = isolated(&as_typed(&name_of(path)));
        Err(vec![self.line("cli.check.letters", &[("file", &file)])].into())
    }

    /// `None`: a person has to say which alphabet it is.
    fn read(&self, path: &Path, chosen: Option<Alphabet>) -> Result<Option<Box<Table>>, No> {
        match csv::read(self.world, path, chosen) {
            Ok(Csv::Table(table)) => Ok(Some(table)),
            Ok(Csv::Letters { .. }) => Ok(None),
            Err(why) => {
                let mut lines = why.said(self.w);
                lines.extend(
                    why.line()
                        .map(|(line, text)| format!("{line}  {}", isolated(text))),
                );
                Err(lines.into())
            }
        }
    }

    /// `products.csv: 411 rows, 9 columns, UTF-8, comma, line ends CRLF`
    fn form(&self, file: &str, table: &Table) -> String {
        let (rows, columns) = (table.rows.len(), table.width);
        let key = match (rows, columns) {
            (1, 1) => "cli.check.form.one-value",
            (1, _) => "cli.check.form.one-row",
            (_, 1) => "cli.check.form.one-column",
            _ => "cli.check.form",
        };
        let values = [
            ("file", &*isolated(file)),
            ("rows", &number(rows)),
            ("columns", &number(columns)),
            ("form", &Shape::of(table).said(self.w)),
        ];
        self.w.t(key, &values)
    }

    fn harmed(&self, table: &Table, (harm, count, at): (Harm, usize, &HarmAt)) -> String {
        let [old, new] = match &at.after {
            Some(after) => short_pair(&at.before, after).map(|value| isolated(&value)),
            None => [shown(&at.before), self.w.t(harm::key_afterwards(harm), &[])],
        };
        let values = [
            ("what", &*self.w.t(harm::key(harm), &[])),
            ("n", &number(count)),
            ("old", &old),
            ("new", &new),
            ("row", &at.row.to_string()),
            ("col", &shown(&table.title(at.column.saturating_sub(1)))),
        ];
        self.w.t("cli.check.line", &values)
    }

    fn harmed_as_a_whole(&self, (harm, [old, new]): (FileHarm, [String; 2])) -> String {
        let what = self.w.t(harm::key_for_the_file(harm), &[]);
        if old.is_empty() {
            return what; // nothing in this file shows it
        }
        let values = [
            ("what", &*what),
            ("old", &shown(&old)),
            ("new", &shown(&new)),
        ];
        self.w.t("cli.check.file", &values)
    }

    // ---- undo

    /// The folder of this CSV, for this program alone until its end, and in it a writing that broke off is finished.
    fn take(&self, path: &Path) -> Result<Folder, No> {
        if path.to_str().is_none() {
            return Err(NotOpened::NoName.said(self.w).into());
        }
        let taken = Home(self.world).take(path);
        let taken = taken.map_err(|why| reasons::own_folder(self.w, why.trouble, &why.path))?;
        let mut folder = taken.ok_or_else(|| vec![self.about(path, "remove.open")])?;
        let loaded = folder.load(self.world);
        loaded.map_err(|why| self.not_undone(&folder, why, &folder.path))?;
        Ok(folder)
    }

    fn about(&self, path: &Path, key: &str) -> String {
        self.w.t(key, &[("file", &isolated(&name_of(path)))])
    }

    fn undo(&self, path: &Path) -> Result<Vec<String>, No> {
        let mut folder = self.take(path)?;
        let newest = folder.versions(self.world).into_iter().next();
        let Some((number, version)) = newest else {
            return Err(vec![self.about(path, "no.nothing-to-undo")].into());
        };
        let kept = folder.version_at(number).unwrap_or_default();
        let result = folder.undo(self.world, Some(number));
        Home(self.world).log(match result {
            Ok(_) => Logged::Undone,
            Err(Stopped { stop, .. }) => Logged::Stopped(stop.code()),
        });
        result.map_err(|why| self.not_undone(&folder, why, &kept))?;
        // the one that stood in the CSV until now is the newest of all
        let last = folder.state.backups.len().checked_sub(1);
        let before = last.and_then(|last| folder.version_at(last));
        let values = [
            ("file", &*isolated(&name_of(path))),
            ("time", &self.w.time_inside(version.at(), self.world.now())),
            ("path", &reasons::path(&before.unwrap_or_default())),
        ];
        Ok(vec![self.w.t("cli.undo.done", &values)])
    }

    fn not_undone(&self, folder: &Folder, why: Stopped, kept: &Path) -> No {
        let is_open = why.why == Some(Trouble::InUse);
        let holder = is_open.then(|| self.world.holder(&folder.card.csv));
        let holder = holder.flatten();
        No {
            why: reasons::not_undone(self.w, folder, why, holder.as_deref(), kept),
            code: match why.stop {
                // the CSV is not what it was, and not what it should be
                Stop::CsvLost | Stop::CheckAfter => UNEXPECTED,
                _ => NOTHING_TOUCHED,
            },
        }
    }

    /// The names of the files stand in it, so a person can take an older version out of the folder herself.
    fn list(&self, path: &Path) -> Result<Vec<String>, No> {
        let folder = self.take(path)?;
        let versions = folder.versions(self.world);
        if versions.is_empty() {
            return Err(vec![self.about(path, "no.nothing-to-undo")].into());
        }
        let now = self.world.now();
        let line = |(number, version): &(usize, crate::pages::Version)| {
            let name = folder.version_at(*number).map(|path| name_of(&path));
            let values = [
                ("id", &*isolated(&name.unwrap_or_default())),
                ("version", &version.said(self.w, now)),
            ];
            self.w.t("cli.undo.line", &values)
        };
        let mut lines: Vec<String> = versions.iter().map(line).collect();
        lines.push(
            self.w
                .t("undo.where", &[("path", &reasons::path(&folder.path))]),
        );
        Ok(lines)
    }

    // ---- remove

    fn remove(&self) -> Result<Vec<String>, No> {
        let removed = Home(self.world).remove(true);
        let removed = removed.map_err(|why| reasons::not_removed(self.w, &why))?;
        let folder = reasons::path(&self.world.home());
        Ok(vec![match removed {
            Removed::Nothing => self.w.t("cli.remove.none", &[]),
            Removed::All => self.w.t("cli.remove.all", &[]),
            Removed::Kept => self.w.t("cli.remove.done", &[("path", &folder)]),
        }])
    }
}

/// In quotation marks when a terminal would take it for two words, or a sign in it for something else.
fn as_typed(name: &str) -> String {
    let is_plain = |sign: char| sign.is_alphanumeric() || "._-".contains(sign);
    match name.chars().all(is_plain) {
        true => name.to_owned(),
        false => format!("\"{name}\""),
    }
}
