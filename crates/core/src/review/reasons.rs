//! What deserves a second look, in words that need no decision. Nothing here changes what is written. Chapter 11.3 of `docs/core.md`.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};

use crate::facts::{code_length, has_edge, is_barcode};
use crate::signs::without_spaces;
use crate::*;

/// Compares single cells. Also for what another program has changed in the file meanwhile.
pub(crate) struct Reasons<'a> {
    review: &'a Review,
    /// What stands more than once in the column that names every row.
    double_names: HashSet<String>,
}

impl<'a> Reasons<'a> {
    pub(crate) fn new(review: &'a Review, lines: &[Line]) -> Reasons<'a> {
        let name = |line: &Line| {
            let key = Col::Old(review.key?);
            line.origins.iter().position(|column| *column == key)
        };
        let mut seen: HashSet<&str> = HashSet::new();
        let mut double_names = HashSet::new();
        for line in lines {
            let name = name(line).and_then(|at| line.texts.get(at));
            if let Some(name) = name
                && !name.is_empty()
                && !seen.insert(name)
            {
                double_names.insert(name.clone());
            }
        }
        Reasons {
            review,
            double_names,
        }
    }

    /// `row`: in the sheet, when it stands there.
    pub(crate) fn of(
        &self,
        row: Option<usize>,
        old_row: usize,
        column: Col,
        old: &str,
        new: &str,
    ) -> Vec<LookAt> {
        let is_title = self.review.is_title_row(Some(old_row));
        let mut look = vec![];
        if is_title {
            look.push(LookAt::Title);
        } else if new.is_empty() {
            look.push(LookAt::Empty);
        } else if self.is_double_name(column, new) {
            look.push(LookAt::Twice);
        }
        let mut strange = if is_title || new.is_empty() {
            vec![]
        } else {
            self.strange(column, new)
        };
        if !is_title && !strange.contains(&LookAt::Length) {
            look.extend(compared(old, new));
        }
        if !new.is_empty() && without_spaces(old) == without_spaces(new) {
            look.push(LookAt::Space);
            strange.retain(|reason| *reason != LookAt::Edge);
        }
        look.extend(strange);
        if new.contains('\n') && !old.contains('\n') {
            look.push(LookAt::Break);
        }
        if self.is_hidden(row, column) {
            look.push(LookAt::Hidden); // filled down over a filter: also the rows that nobody saw
        }
        look
    }

    fn of_new_row(&self, line: &Line, is_double: bool) -> (Vec<LookAt>, Vec<(Col, LookAt)>) {
        let mut look = if is_double {
            vec![LookAt::Twice]
        } else {
            vec![]
        };
        let mut strange = vec![];
        for (column, text) in line.origins.iter().zip(&line.texts) {
            if text.is_empty() {
                continue;
            }
            let double = self.is_double_name(*column, text).then_some(LookAt::Twice);
            for reason in double.into_iter().chain(self.strange(*column, text)) {
                if !look.contains(&reason) {
                    look.push(reason);
                }
                strange.push((*column, reason));
            }
        }
        (look, strange)
    }

    fn is_double_name(&self, column: Col, text: &str) -> bool {
        self.review.key.map(Col::Old) == Some(column) && self.double_names.contains(text)
    }

    /// A clear text, but no other one in this column is like that.
    fn strange(&self, column: Col, text: &str) -> Vec<LookAt> {
        let facts = match column {
            Col::Old(column) => self.review.facts.get(column),
            Col::New(_) => None,
        };
        let Some(facts) = facts else {
            return vec![];
        };
        let is_other_length =
            facts.usual > 0 && code_length(text).is_some_and(|length| length != facts.usual);
        let reasons = [
            (
                is_other_length || facts.no_barcodes && is_barcode(text),
                LookAt::Length,
            ),
            (facts.is_far_year(text), LookAt::Year),
            (has_edge(text) && !facts.edges, LookAt::Edge),
        ];
        let found = reasons.into_iter().filter(|(is_so, _)| *is_so);
        found.map(|(_, reason)| reason).collect()
    }

    fn is_hidden(&self, row: Option<usize>, column: Col) -> bool {
        let place = match column {
            Col::Old(column) => self.review.places.now.get(column).copied().flatten(),
            Col::New(place) => Some(place),
        };
        let sheet = &self.review.sheet;
        row.is_some_and(|row| sheet.hidden.contains(&row))
            || place.is_some_and(|place| sheet.hidden_columns.contains(&place))
    }
}

fn compared(old: &str, new: &str) -> Option<LookAt> {
    let ((old, _), (new, _)) = (as_number(old)?, as_number(new)?);
    let times = |high: f64, low: f64| {
        let times = rounded((high / low).abs(), 0);
        times.parse().unwrap_or(u64::MAX)
    };
    if old == 0.0 {
        None
    } else if new == 0.0 {
        Some(LookAt::Zero)
    } else if (old < 0.0) != (new < 0.0) {
        Some(LookAt::Sign)
    } else if new.abs() >= 10.0 * old.abs() {
        Some(LookAt::High(times(new, old)))
    } else if old.abs() >= 10.0 * new.abs() {
        Some(LookAt::Low(times(old, new)))
    } else {
        None
    }
}

impl Review {
    pub(super) fn give_reasons(&self, outcome: &mut Outcome) {
        let reasons = Reasons::new(self, &outcome.lines);
        for change in &mut outcome.changed {
            let row = Some(change.row);
            let (old, new) = (&change.old, &change.new);
            change.look = reasons.of(row, change.old_row, change.column, old, new);
        }
        let doubles = self.new_doubles(outcome);
        let mut new = outcome.lines.iter().filter(|line| line.source.is_none());
        for (added, is_double) in outcome.added.iter_mut().zip(doubles) {
            if let Some(line) = new.nth(added.count.saturating_sub(1)) {
                (added.look, added.strange) = reasons.of_new_row(line, is_double);
            }
        }
    }

    /// Which of the new rows stand in the new file more than once, though no two old rows were equal? Only when no column names
    /// the rows, for else the name is there twice, and this says more.
    fn new_doubles(&self, outcome: &Outcome) -> Vec<bool> {
        let is_filled = |added: &&AddedRow| added.cells.iter().any(|text| !text.is_empty());
        let filled = outcome.added.iter().filter(is_filled);
        let mut count: HashMap<&[String], usize> =
            filled.map(|added| (&added.cells[..], 0)).collect();
        if self.key.is_some() || count.is_empty() || !self.has_only_different_rows() {
            return vec![false; outcome.added.len()];
        }
        for line in &outcome.lines {
            if let Some(count) = count.get_mut(&line.texts[..]) {
                *count += 1;
            }
        }
        let is_double = |added: &AddedRow| count.get(&added.cells[..]).is_some_and(|n| *n > 1);
        outcome.added.iter().map(is_double).collect()
    }

    /// Among the old rows below the titles that have something.
    fn has_only_different_rows(&self) -> bool {
        let table = &self.table;
        let hasher = RandomState::new();
        let mut seen: HashMap<u64, Vec<usize>> = HashMap::new();
        for row in table.first()..self.old_count {
            if table.texts(row).all(|text| text.is_empty()) {
                continue;
            }
            let hash = hasher.hash_one(table.texts(row).collect::<Vec<_>>());
            let alike = seen.entry(hash).or_default();
            if alike
                .iter()
                .any(|other| table.texts(*other).eq(table.texts(row)))
            {
                return false;
            }
            alike.push(row);
        }
        !seen.is_empty()
    }

    pub(super) fn warnings_about(&self, outcome: &Outcome, order: Order) -> Vec<Notice> {
        let mut warnings = vec![];
        let total = self.old_count.saturating_sub(self.table.first());
        let gone = outcome.removed.len();
        if gone >= 3 && gone * 2 > total || gone >= 10 && gone * 5 > total {
            warnings.push(Notice::ManyRemoved(gone, total));
        }
        let changed = &outcome.changed;
        let rows: HashSet<usize> = changed.iter().map(|change| change.old_row).collect();
        let columns: HashSet<Col> = changed.iter().map(|change| change.column).collect();
        if rows.len() >= 10 && rows.len() * 2 > total && columns.len() * 2 > self.table.width {
            // perhaps another list was pasted over this one
            warnings.push(Notice::MostChanged(rows.len(), total));
        }
        if outcome.moved > 0 && order == Order::Old {
            let removed = outcome.removed.iter().map(|row| row.old_row);
            let doubles = self.count_doubles(rows.into_iter().chain(removed).collect());
            if doubles > 0 {
                warnings.push(Notice::EqualRows(doubles));
            }
        }
        warnings
    }

    /// So many of these old rows had a double. The rows stand in another order now: which one of the two was it?
    fn count_doubles(&self, rows: BTreeSet<usize>) -> usize {
        let first = self.table.first();
        let values = |row: usize| -> Vec<Key> {
            let columns = self.alive().map(|column| self.table.put(row, column));
            let mut values: Vec<Key> = columns.map(Key::from).collect();
            let last = values.iter().rposition(|key| *key != Key::Empty);
            values.truncate(last.map_or(0, |last| last + 1));
            values
        };
        let mine = rows.into_iter().filter(|row| *row >= first).map(values);
        let mine: Vec<Vec<Key>> = mine.filter(|values| !values.is_empty()).collect();
        let mut count: HashMap<&[Key], usize> = mine.iter().map(|row| (&row[..], 0)).collect();
        if count.is_empty() {
            return 0;
        }
        for row in first..self.old_count {
            if let Some(count) = count.get_mut(&values(row)[..]) {
                *count += 1;
            }
        }
        let is_double = |row: &&Vec<Key>| count.get(&row[..]).is_some_and(|count| *count > 1);
        mine.iter().filter(is_double).count()
    }
}
