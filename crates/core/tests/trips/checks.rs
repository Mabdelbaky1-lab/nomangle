//! Is a new CSV what the person wants? Nothing here comes from the rules of the program.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;

use nomangle_core::*;

use crate::file::{self, File, fields};
use crate::work::{Want, Work};

pub type Checked = Result<(), String>;

fn check(is_right: bool, what: impl FnOnce() -> String) -> Checked {
    if is_right { Ok(()) } else { Err(what()) }
}

pub struct Trip {
    pub file: File,
    pub table: Table,
    pub work: Work,
    pub order: Order,
}

impl fmt::Display for Trip {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (columns, order) = (&self.work.columns, self.order);
        writeln!(out, "  csv {:?}", self.file.rows)?;
        writeln!(
            out,
            "  sheet {}",
            serde_json::Value::from(self.work.sheet())
        )?;
        write!(out, "  columns {columns:?}, order {order:?}")
    }
}

/// The questions of a result by the cell or the row that they ask about.
struct Asked<'a> {
    cells: HashMap<(usize, usize), &'a Item>,
    rows: HashMap<usize, &'a Item>,
    /// The old row and the place of every cell that is said to wait.
    waiting: HashSet<(usize, usize)>,
    /// The columns of the sheet that are in the CSV now, from left to right.
    places: Vec<usize>,
}

impl<'a> Asked<'a> {
    fn new(work: &Work, outcome: &'a Outcome) -> Asked<'a> {
        let place_of = |column| match column {
            Col::New(place) => Some(place),
            Col::Old(_) => {
                (work.columns.iter()).position(|other| other.map(Col::Old) == Some(column))
            }
        };
        let mut goes_in = BTreeSet::new();
        let (mut cells, mut rows) = (HashMap::new(), HashMap::new());
        for question in &outcome.questions {
            let place = question.column.and_then(place_of);
            for item in &question.items {
                match (place, item.row) {
                    (Some(place), _) if question.kind == Kind::Column => {
                        if item.reply == Some(Reply::Choice(Choice::In)) {
                            goes_in.insert(place);
                        }
                    }
                    (Some(place), Some(row)) => drop(cells.insert((row, place), item)),
                    (_, Some(row)) => rows.extend((row..row + item.count).map(|row| (row, item))),
                    _ => {}
                }
            }
        }
        let waiting = outcome.waiting.iter().filter_map(|waiting| match waiting {
            Waiting::Cell(change) => Some((change.old_row, place_of(change.column)?)),
            _ => None,
        });
        let is_there = |place: &usize| work.columns[*place].is_some() || goes_in.contains(place);
        let places = (0..work.columns.len()).filter(is_there).collect();
        Asked {
            cells,
            rows,
            waiting: waiting.collect(),
            places,
        }
    }

    /// Does a question about one of its cells have no answer yet?
    fn is_open(&self, row: usize) -> bool {
        let mut cells = self.cells.iter().filter(|((other, _), _)| *other == row);
        cells.any(|(_, item)| item.reply.is_none())
    }

    /// The answer to a question about the row as a whole. The inner `None`: there is none yet.
    fn answer(&self, row: usize) -> Option<Option<Choice>> {
        let item = self.rows.get(&row)?;
        Some(match item.reply {
            Some(Reply::Choice(choice)) => Some(choice),
            _ => None,
        })
    }
}

impl Trip {
    /// A row with an open question must stand in the file as it was.
    pub fn check(&self, outcome: &Outcome) -> Checked {
        let Some(csv) = &outcome.csv else {
            return check(outcome.open > 0, || "no question, and no file".into());
        };
        let rows = self.file.rows_of(csv)?;
        let (count, named) = (rows.len(), outcome.lines.len());
        check(count == named, || {
            format!("{count} rows, and {named} are named")
        })?;
        let asked = Asked::new(&self.work, outcome);
        for (line, row) in outcome.lines.iter().zip(&rows) {
            check(fields(row, self.file.separator) == line.texts, || {
                format!("{row:?} says something else than {:?}", line.texts)
            })?;
            self.check_row(line, &asked)?;
            self.check_bytes(line, row, &asked)?;
        }
        self.check_end(outcome, &rows)?;
        self.check_that_all_are_there(outcome, &asked)?;
        self.check_order(outcome)?;
        self.check_list(outcome, &asked)?;
        self.check_names(outcome)
    }

    fn old_text(&self, row: Option<usize>, place: usize) -> &str {
        let column = self.work.columns[place];
        let text = row
            .zip(column)
            .and_then(|(row, column)| self.file.texts[row].get(column));
        text.map_or("", String::as_str)
    }

    /// Everything that came out of the CSV is deleted. New columns alone do not count.
    pub fn is_empty(&self) -> bool {
        self.length() == 0
    }

    /// The rows of the sheet down to the last one with something in a column of the CSV.
    fn length(&self) -> usize {
        let is_old = |place: &usize| self.work.columns[*place].is_some();
        let old: Vec<usize> = (0..self.work.columns.len()).filter(is_old).collect();
        self.length_in(&old)
    }

    /// The rows down to the last one with something in one of these columns.
    fn length_in(&self, places: &[usize]) -> usize {
        let last = (0..self.work.rows.len()).rfind(|row| self.is_filled(*row, places));
        last.map_or(0, |last| last + 1)
    }

    /// Does something stand in one of these columns?
    fn is_filled(&self, row: usize, places: &[usize]) -> bool {
        let row = &self.work.rows[row];
        places.iter().any(|place| match row.typed.get(place) {
            Some(typed) => !typed.cell.is_null(),
            None => !self.old_text(row.old, *place).is_empty(),
        })
    }

    fn check_row(&self, line: &Line, asked: &Asked) -> Checked {
        let text = |field: usize| line.texts.get(field).map_or("", String::as_str);
        let places = asked.places.iter().enumerate();
        let texts: Vec<(usize, &str)> =
            places.map(|(field, place)| (*place, text(field))).collect();
        check(line.texts.len() <= texts.len().max(1), || {
            format!("too long: {line:?}")
        })?;
        let Some(row) = line.row else {
            return self.check_old(line, &texts);
        };
        match asked.answer(row) {
            Some(_) if line.waits => self.check_old(line, &texts),
            Some(None | Some(Choice::Keep)) => self.check_old(line, &texts),
            Some(Some(Choice::Empty)) => {
                let is_empty = |(place, text): &(usize, &str)| match self.work.columns[*place] {
                    Some(_) => text.is_empty(),
                    None => self.is_wanted(row, *place, text, None),
                };
                check(texts.iter().all(is_empty), || {
                    format!("must be an empty line: {line:?}")
                })
            }
            Some(Some(Choice::Out)) => Err(format!("was left out: {line:?}")),
            _ if line.waits || asked.is_open(row) => {
                self.check_old(line, &texts)?;
                self.check_waiting(line, row, &texts, asked)
            }
            _ => texts.iter().try_for_each(|(place, text)| {
                let item = asked.cells.get(&(row, *place));
                let is_right = match item {
                    Some(item) => item.text.as_deref() == Some(*text),
                    None => self.is_wanted(row, *place, text, line.source),
                };
                check(is_right, || {
                    let typed = self.work.rows.get(row).and_then(|row| row.typed.get(place));
                    let options = item.map(|item| &item.options);
                    format!(
                        "row {row}, place {place}: {text:?}, typed {typed:?}, asked {options:?}"
                    )
                })
            }),
        }
    }

    /// The row says what it said before. A new column can stand beside it already.
    fn check_old(&self, line: &Line, texts: &[(usize, &str)]) -> Checked {
        let is_old = |(place, text): &(usize, &str)| match self.work.columns[*place] {
            Some(_) => *text == self.old_text(line.source, *place),
            None => {
                let is_there = |row| self.is_wanted(row, *place, text, None);
                text.is_empty() || line.row.is_some_and(is_there)
            }
        };
        check(line.source.is_some() && texts.iter().all(is_old), || {
            format!("must be the old row: {line:?}")
        })
    }

    /// What stands in Excel and is not in the file yet: the person is told about every such cell.
    fn check_waiting(
        &self,
        line: &Line,
        row: usize,
        texts: &[(usize, &str)],
        asked: &Asked,
    ) -> Checked {
        let is_named = |(place, text): &(usize, &str)| {
            let is_waiting = |source| asked.waiting.contains(&(source, *place));
            self.is_wanted(row, *place, text, line.source)
                || asked.cells.contains_key(&(row, *place))
                || line.source.is_some_and(is_waiting)
        };
        let unnamed = texts.iter().find(|cell| !is_named(cell));
        check(unnamed.is_none(), || {
            format!("nobody says that {unnamed:?} waits: {line:?}")
        })
    }

    /// Nobody was asked about this cell.
    fn is_wanted(&self, row: usize, place: usize, text: &str, source: Option<usize>) -> bool {
        let Some(row) = self.work.rows.get(row) else {
            // below the last row everything is empty
            return text.is_empty();
        };
        match row.typed.get(&place).map(|typed| &typed.want) {
            None | Some(Want::Old) => {
                let old = self.old_text(row.old, place);
                // of two rows with 2 and 2.0 nobody knows which one was which
                let is_same = |old: f64| text.parse() == Ok(old);
                text == old || source != row.old && old.parse().is_ok_and(is_same)
            }
            Some(Want::Text(wanted)) => text == wanted,
            Some(Want::Number(number)) => text.parse() == Ok(*number),
            Some(Want::Ask) => false,
        }
    }

    /// A row that nobody touched has the same quotes and the same line end.
    fn check_bytes(&self, line: &Line, row: &str, asked: &Asked) -> Checked {
        let is_untouched = |row: usize| {
            let row = self.work.rows.get(row);
            row.is_some_and(|row| row.old == line.source && row.typed.is_empty())
        };
        let columns = asked.places.iter().map(|place| self.work.columns[*place]);
        let has_old_columns = columns.eq((0..self.table.width).map(Some));
        let Some(source) = line.source.filter(|_| has_old_columns) else {
            return Ok(());
        };
        if !line.waits && !line.row.is_none_or(is_untouched) {
            return Ok(());
        }
        let old = &self.file.rows[source];
        let ((text, end), (old_text, old_end)) = (file::parts(row), file::parts(old));
        let is_last = end.is_empty() || old_end.is_empty();
        check(text == old_text && (is_last || end == old_end), || {
            format!("nobody has touched {old:?}, and now it is {row:?}")
        })
    }

    /// No line end at the end of the file: there is none afterwards either.
    fn check_end(&self, outcome: &Outcome, rows: &[String]) -> Checked {
        let has_end =
            |rows: &[String]| rows.last().is_none_or(|row| !file::parts(row).1.is_empty());
        let is_empty = outcome.lines.last().is_none_or(|line| line.texts == [""]);
        let is_right = is_empty || has_end(rows) == has_end(&self.file.rows);
        check(is_right, || "another end of the file".into())
    }

    fn check_that_all_are_there(&self, outcome: &Outcome, asked: &Asked) -> Checked {
        let mut count = BTreeMap::<usize, usize>::new();
        for row in outcome.lines.iter().filter_map(|line| line.row) {
            *count.entry(row).or_default() += 1;
        }
        let new_ones = outcome.waiting.iter().flat_map(|waiting| match waiting {
            Waiting::Added(added) => added.row..added.row + added.count,
            _ => 0..0,
        });
        let new_ones: BTreeSet<usize> = new_ones.collect();
        let length = self.length();
        for row in 0..self.length_in(&asked.places) {
            let count = count.get(&row).copied().unwrap_or(0);
            let is_out = matches!(asked.answer(row), Some(None | Some(Choice::Out)));
            // an empty row between the list and a remark in a new column below it
            let is_none = row >= length && !self.is_filled(row, &asked.places);
            let may_be_missing = is_out || is_none || asked.is_open(row) || new_ones.contains(&row);
            check(count == 1 || count == 0 && may_be_missing, || {
                format!("row {row} of the sheet is {count} times in the file")
            })?;
        }
        let named = outcome.lines.iter().filter_map(|line| line.source);
        let named = named.chain(outcome.removed.iter().map(|row| row.old_row));
        let named: BTreeSet<usize> = named.collect();
        let is_empty = |old: &usize| self.file.texts[*old].iter().all(String::is_empty);
        let lost = (0..self.file.texts.len()).find(|old| !named.contains(old) && !is_empty(old));
        check(lost.is_none(), || {
            format!("nobody says that the old row {lost:?} is gone")
        })?;
        check(new_ones.is_empty() || outcome.removed.is_empty(), || {
            "a new row waits, and an old one is gone already".into()
        })
    }

    fn check_order(&self, outcome: &Outcome) -> Checked {
        let is_in_sheet_order = outcome.lines.iter().filter_map(|line| line.row).is_sorted();
        let is_in_old_order = outcome
            .lines
            .iter()
            .filter_map(|line| line.source)
            .is_sorted();
        let is_right = match self.order {
            Order::Old if self.work.is_moved && outcome.moved > 0 => is_in_old_order,
            // the person has moved nothing, so every row must stand where she sees it
            _ => is_in_sheet_order,
        };
        let titles_go_back = outcome
            .questions
            .iter()
            .any(|question| question.kind == Kind::Head);
        check(is_right || titles_go_back, || {
            "another order of the rows".into()
        })
    }

    /// The person is shown every old cell that says something else now, and no other one.
    fn check_list(&self, outcome: &Outcome, asked: &Asked) -> Checked {
        let is_asked = |row: Option<usize>| row.is_some_and(|row| asked.rows.contains_key(&row));
        let lines = outcome.lines.iter().filter(|line| !is_asked(line.row));
        let changed = lines.flat_map(|line| {
            asked
                .places
                .iter()
                .enumerate()
                .filter_map(|(field, place)| {
                    let (old, column) = (line.source?, self.work.columns[*place]?);
                    let new = line.texts.get(field).map_or("", String::as_str);
                    (new != self.old_text(line.source, *place)).then_some((old, column, new))
                })
        });
        let named = outcome
            .changed
            .iter()
            .filter_map(|change| match change.column {
                Col::Old(column) if !is_asked(Some(change.row)) => {
                    Some((change.old_row, column, change.new.as_str()))
                }
                _ => None,
            });
        let (changed, named): (BTreeSet<_>, BTreeSet<_>) = (changed.collect(), named.collect());
        check(changed == named, || {
            format!("changed is {changed:?}, and named {named:?}")
        })
    }

    fn check_names(&self, outcome: &Outcome) -> Checked {
        let known = self.known_rows();
        outcome.lines.iter().try_for_each(|line| {
            let old = line.row.and_then(|row| known.get(&row));
            check(old.is_none() || old == line.source.as_ref(), || {
                format!("this was the row {old:?}: {line:?}")
            })
        })
    }

    /// The rows of the sheet that nobody has touched, each with its row in the CSV, when there is no doubt about it: every row of
    /// the table has its own number and two more texts. A list with less than that can look as if its numbers were typed anew.
    pub fn known_rows(&self) -> HashMap<usize, usize> {
        let is_filled = |row: &&Vec<String>| row.iter().any(|text| !text.is_empty());
        let old: Vec<&Vec<String>> = self.file.texts.iter().filter(is_filled).collect();
        let there: Vec<usize> = self.work.columns.iter().flatten().copied().collect();
        let texts = |row: &Vec<String>| {
            let texts = there.iter().filter_map(|column| row.get(*column));
            texts.filter(|text| !text.is_empty()).count()
        };
        let numbers: BTreeSet<_> = old.iter().filter_map(|row| row.first()).collect();
        let has_numbers = self.file.kinds[0] == file::Kind::Id && there.contains(&0);
        let is_table =
            has_numbers && numbers.len() == old.len() && old.iter().all(|row| texts(row) > 2);
        let rows = self.work.rows.iter().enumerate();
        let untouched = rows.filter(|(_, row)| is_table && row.typed.is_empty());
        let known = untouched.filter_map(|(place, row)| Some((place, row.old?)));
        known
            .filter(|(_, old)| is_filled(&&self.file.texts[*old]))
            .collect()
    }
}
