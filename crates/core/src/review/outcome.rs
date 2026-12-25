//! The new CSV out of its rows, and what is to be said about it. Chapters 10.2, 10.4 and 10.6 of `docs/core.md`.

use std::collections::HashMap;

use super::check::check;
use super::lines::{Draft, Fields, Unlike, Writer};
use super::style::is_empty_line;
use super::*;

impl Review {
    pub fn result(
        &self,
        answers: Answers<'_>,
        order: Order,
        rest: Rest,
    ) -> Result<Outcome, Refused> {
        let (outcome, unlike) = self.outcome(answers, order, rest)?;
        check(self, &outcome, &unlike, order)?;
        Ok(outcome)
    }

    /// Before the last check.
    pub(super) fn outcome(
        &self,
        answers: Answers<'_>,
        order: Order,
        rest: Rest,
    ) -> Result<(Outcome, Unlike), Refused> {
        let mut writer = Writer::new(self, answers, order);
        let mut drafts = writer.drafts()?;
        let now = drafts.iter().filter_map(|draft| draft.source);
        let now: Vec<usize> = now.filter(|old| *old < self.old_count).collect();
        let moved = now.len() - longest_rise(&now).len();
        if moved > 0 && order == Order::Old {
            // the new rows stand below the old ones
            drafts.sort_by_key(|draft| match draft.source {
                Some(old) if old < self.old_count => (0, old),
                None => (1, 0),
                Some(old) => (2, old),
            });
        }
        let open = writer.asking.open;
        let csv = match (open, rest) {
            (0, _) | (_, Rest::Stay) => Some(self.csv_of(&drafts)?),
            (_, Rest::Wait) => None,
        };
        let mut notes = self.notes.clone();
        notes.extend(self.first_time(&drafts));
        let lines = self.lines_of(&drafts, &writer);
        drop(drafts);
        let mut outcome = Outcome {
            lines,
            csv,
            open,
            questions: writer.asking.questions(),
            changed: writer.changed,
            added: writer.added,
            removed: writer.removed,
            waiting: writer.waiting,
            moved,
            moved_by: (moved > 0).then(|| self.moved_by(&now)).flatten(),
            columns_in: writer.inside.iter().map(|column| column.place).collect(),
            notes,
            warnings: self.warnings.clone(),
        };
        self.give_reasons(&mut outcome);
        let warnings = self.warnings_about(&outcome, order);
        outcome.warnings.extend(warnings);
        Ok((outcome, writer.unlike))
    }

    fn lines_of(&self, drafts: &[Draft<'_>], writer: &Writer<'_>) -> Vec<Line> {
        // an answer for this row is missing, though it stands there with something else
        let mut asked = vec![false; self.old_count];
        for old in writer.asking.open_rows() {
            if let Some(asked) = asked.get_mut(old) {
                *asked = true;
            }
        }
        let columns: Vec<Col> = writer.columns.iter().map(|(_, column)| *column).collect();
        let mut origins: HashMap<usize, Arc<[Col]>> = HashMap::new();
        let line = |draft: &Draft<'_>| {
            let texts = self.texts_of(draft);
            let origins = origins
                .entry(texts.len())
                .or_insert_with(|| columns.iter().take(texts.len()).copied().collect());
            let is_asked = |old| asked.get(old).copied();
            Line {
                source: draft.source,
                row: draft.row,
                origins: Arc::clone(origins),
                waits: writer.asking.open > 0
                    && draft
                        .source
                        .and_then(is_asked)
                        .is_some_and(|is_asked| is_asked || draft.is_put_back),
                texts,
            }
        };
        drafts.iter().map(line).collect()
    }

    fn csv_of(&self, drafts: &[Draft<'_>]) -> Result<Vec<u8>, Refused> {
        let table = &self.table;
        let has_mark = !table.letters.mark.is_empty();
        let mark = if has_mark { "\u{feff}" } else { "" };
        let mut text = String::with_capacity(table.data.len() + mark.len());
        text.push_str(mark);
        text.push_str(&table.prefix);
        let ends_with_end = table
            .rows
            .last()
            .is_some_and(|row| row.end != LineEnd::None);
        for (at, draft) in drafts.iter().enumerate() {
            let is_empty = match &draft.fields {
                Fields::Old => {
                    let old = draft.source.unwrap_or(table.rows.len());
                    text.push_str(table.row_text(old));
                    is_empty_line(table, old)
                }
                Fields::New(fields) => {
                    for (at, field) in fields.iter().enumerate() {
                        if at > 0 {
                            text.push(table.separator);
                        }
                        text.push_str(field);
                    }
                    matches!(&fields[..], [only] if only.is_empty())
                }
            };
            let old_end = draft
                .source
                .and_then(|old| table.rows.get(old))
                .map(|row| row.end);
            let is_last = at + 1 == drafts.len();
            // the old file had no line end at its end. An empty line needs one, or it is no line
            if !is_last || ends_with_end || is_empty {
                let end = old_end.filter(|end| *end != LineEnd::None);
                text.push_str(end.unwrap_or(self.style.line_end).as_str());
            }
        }
        match table.letters.alphabet {
            Alphabet::Utf8 => Ok(text.into_bytes()),
            alphabet => encode(&text, alphabet)
                .map_err(|_| Refused::CheckFailed("a letter that this file cannot write".into())),
        }
    }

    /// Things that some programs cannot read, when the file did not have them before.
    fn first_time(&self, drafts: &[Draft<'_>]) -> Vec<Notice> {
        let count = |is_one: fn(&str) -> bool| {
            let fields = drafts.iter().flat_map(|draft| match &draft.fields {
                Fields::Old => &[][..],
                Fields::New(fields) => &fields[..],
            });
            let count = fields.filter(|field| is_one(field)).count();
            let is_old = || self.table.fields().any(is_one);
            if count > 0 && !is_old() { count } else { 0 }
        };
        let quotes = count(|field| field.starts_with('"'));
        let breaks = count(|field| field.contains('\n'));
        let letters = self.table.letters;
        let letters = match letters.alphabet {
            Alphabet::Utf8 if letters.mark.is_empty() => count(|field| !field.is_ascii()),
            _ => 0,
        };
        let notices = [
            (quotes, Notice::FirstQuotes(quotes)),
            (breaks, Notice::FirstBreaks(breaks)),
            (letters, Notice::FirstLetters(letters)),
        ];
        let found = notices.into_iter().filter(|(count, _)| *count > 0);
        found.map(|(_, notice)| notice).collect()
    }

    /// The column by which the rows are in order now and were not before. `now`: the old rows as they stand in the sheet.
    fn moved_by(&self, now: &[usize]) -> Option<(usize, bool)> {
        let first = self.table.first();
        let now: Vec<usize> = now.iter().copied().filter(|old| *old >= first).collect();
        sorted_by(&AsRead(&self.table), &now)
    }
}

/// The values of the CSV as a person reads them: a number is a number, also in a column of texts.
struct AsRead<'a>(&'a Table);

impl List for AsRead<'_> {
    fn height(&self) -> usize {
        self.0.rows.len()
    }

    fn width(&self) -> usize {
        self.0.width
    }

    fn key(&self, row: usize, column: usize) -> Key<'_> {
        let text = self.0.text_at(row, column);
        match as_number(&text) {
            _ if text.is_empty() => Key::Empty,
            Some((value, _)) => Key::number(value),
            None => Key::Text(text),
        }
    }
}
