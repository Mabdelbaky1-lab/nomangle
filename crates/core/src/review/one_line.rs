//! One row of the new file, field by field. Chapters 10.1 and 10.4 of `docs/core.md`.

use std::borrow::Cow;

use super::asking::Ask;
use super::lines::{Draft, Fields, Made, What, Writer};
use super::rows::Row;
use super::slots::{Slot, is_same_text};
use super::style::is_empty_line;
use super::*;

/// A field in a column of the CSV.
pub(super) struct Field<'a> {
    /// Where the column stands in the sheet.
    place: usize,
    column: usize,
    raw: Cow<'a, str>,
}

impl Field<'_> {
    fn is_empty(&self) -> bool {
        text_of(&self.raw).is_empty()
    }
}

impl<'a> Writer<'a> {
    pub(super) fn line(&mut self, row: &'a Row, count: usize, what: What) -> Made<'a> {
        let open = self.asking.open;
        let mut changed = vec![];
        let fields = match row.source {
            Some(old) if what == What::Keep && self.beside(row).is_empty() => self.old_fields(old),
            Some(_) if what == What::New && row.slots.is_empty() && self.has_old_columns => {
                Fields::Old
            }
            old => {
                let fields = match old {
                    Some(old) if what == What::Keep => self.fields_of_old_row(old),
                    _ => self.new_fields(row, what, &mut changed),
                };
                let more = self.texts_beside(row);
                Fields::New(self.in_columns(old, fields, &more))
            }
        };
        let draft = Draft {
            source: row.source,
            row: Some(row.row),
            fields,
            is_put_back: false,
            on_disk: None,
        };
        let added = row.source.is_none().then(|| AddedRow {
            row: row.row,
            cells: self.review.texts_of(&draft),
            count,
            look: vec![],
            strange: vec![],
        });
        Made {
            row,
            count,
            draft: Some(draft),
            changed,
            added,
            waits: self.asking.open > open,
        }
    }

    /// An old row as it was. Only its columns can be others.
    pub(super) fn old_fields(&self, old: usize) -> Fields<'a> {
        if self.has_old_columns {
            Fields::Old
        } else {
            Fields::New(self.in_columns(Some(old), self.fields_of_old_row(old), &[]))
        }
    }

    fn fields_of_old_row(&self, old: usize) -> Vec<Field<'a>> {
        let review = self.review;
        let fields = review.now().filter_map(|(column, place)| {
            let raw = review.table.field(old, column)?;
            Some(Field {
                place,
                column,
                raw: raw.into(),
            })
        });
        fields.collect()
    }

    /// `what`: `New` or `Empty`.
    fn new_fields(&mut self, row: &Row, what: What, changed: &mut Vec<Change>) -> Vec<Field<'a>> {
        let review = self.review;
        let columns = review.now().take_while(|(column, _)| *column < row.width);
        let mut fields: Vec<Field<'a>> = vec![];
        for (column, place) in columns {
            let raw = match row.slot(column) {
                None => review.unchanged(row.source, column),
                Some(slot) => self.field(row, column, slot, what, changed),
            };
            fields.push(Field { place, column, raw });
        }
        if what == What::New && self.has_lost_its_end(row, &fields) {
            fields.retain(|field| field.column < review.style.usual_width);
        }
        fields
    }

    fn field(
        &mut self,
        row: &Row,
        column: usize,
        slot: &Slot,
        what: What,
        changed: &mut Vec<Change>,
    ) -> Cow<'a, str> {
        let review = self.review;
        let was = row.source.map(|old| review.table.text_at(old, column));
        let was = was.as_deref();
        let (how, text) = match what {
            What::Empty => (Some(Source::New), String::new()),
            _ => {
                let now = || review.shown(review.cell(row.row, column)).into_owned();
                self.text(row, Col::Old(column), slot, was, now)
            }
        };
        if how != Some(Source::New) || slot.is_shaped {
            self.unlike.cells.insert((row.row, Col::Old(column)));
        }
        if was.is_some_and(|was| is_same_text(&text, was)) {
            return review.unchanged(row.source, column);
        }
        let raw = review.field_of(&text, Some(column), was);
        if let (Some(old_row), Some(how), Some(was), What::New) = (row.source, how, was, what) {
            changed.push(Change {
                row: row.row,
                old_row,
                column: Col::Old(column),
                old: was.into(),
                new: text_of(&raw).into_owned(),
                how: match how {
                    Source::New if slot.is_formula => Source::Formula,
                    how => how,
                },
                look: vec![],
            });
        }
        raw.into()
    }

    /// Where the text of a changed cell comes from, and the text. No source: nobody has decided yet.
    fn text(
        &mut self,
        row: &Row,
        column: Col,
        slot: &Slot,
        was: Option<&str>,
        now: impl Fn() -> String,
    ) -> (Option<Source>, String) {
        let kind = match &slot.decision {
            Decision::Write(text) => return (Some(Source::New), text.clone()),
            Decision::Ask { kind, .. } => *kind,
        };
        let is_sure = row.sure && was.is_some();
        let (options, is_first_suggested) = options_of(&slot.decision, was, is_sure);
        let answer = self.asking.ask(Ask {
            kind,
            column: Some(column),
            row: Some(row.row),
            old_row: row.source,
            count: 1,
            old: was.map(Into::into),
            now: now(),
            options,
            is_first_suggested,
        });
        match answer {
            None => (None, String::new()),
            Some((Reply::Choice(Choice::New), text)) => (Some(Source::New), text),
            Some((Reply::Choice(choice), text)) => (Some(Source::Answer(choice)), text),
            Some((Reply::Text(_), text)) => (Some(Source::Text), text),
        }
    }

    /// The same questions for what stands in new columns. With the places of these columns.
    fn texts_beside(&mut self, row: &Row) -> Vec<(usize, String)> {
        let review = self.review;
        let is_title = review.is_title_row(row.source);
        let mut texts = vec![];
        for (column, cell) in self.beside(row) {
            let at = Col::New(column.place);
            let slot = review.slot_beside(column, cell, is_title);
            let now = || review.shown(Some(cell)).into_owned();
            let (how, text) = self.text(row, at, &slot, None, now);
            if how != Some(Source::New) {
                self.unlike.cells.insert((row.row, at));
            }
            texts.push((column.place, text));
        }
        texts
    }

    /// It had more fields than the others, and nothing stands there any more: they go.
    fn has_lost_its_end(&self, row: &Row, fields: &[Field<'_>]) -> bool {
        let review = self.review;
        let usual = review.style.usual_width;
        let first = review.table.first();
        let Some(old) = row
            .source
            .filter(|old| *old >= first && self.inside.is_empty())
        else {
            return false;
        };
        let mut before = review.now().skip_while(|(column, _)| *column < usual);
        let mut behind = fields.iter().filter(|field| field.column >= usual);
        before.any(|(column, _)| !review.table.text_at(old, column).is_empty())
            && !review.cells(row.row).any(|(column, _)| column >= usual)
            && behind.all(Field::is_empty)
    }

    /// Every field stands in its place, below its own title. A row ends with its last field, and with the new columns that follow it
    /// directly: a short row stays short. What is missing before its end is an empty field. `more`: what stands in new columns.
    fn in_columns(
        &self,
        old: Option<usize>,
        mut fields: Vec<Field<'a>>,
        more: &[(usize, String)],
    ) -> Vec<Cow<'a, str>> {
        let table = &self.review.table;
        fields.sort_unstable_by_key(|field| field.place);
        let is_empty = old.is_some_and(|old| is_empty_line(table, old));
        if let Some(old) = old {
            // It gets a field behind its end only when something stands there. An empty line has none at all
            let has_none = is_empty && table.width > 1;
            let is_none = |last: &mut Field<'_>| {
                (has_none || table.field(old, last.column).is_none()) && last.is_empty()
            };
            while fields.pop_if(is_none).is_some() {}
        }
        let last = fields.last().map(|field| field.place);
        // a new field that was left empty makes no row longer
        let mut typed = more.iter().rev().filter(|(_, text)| !text.is_empty());
        let Some(last) = last.max(typed.next().map(|(place, _)| *place)) else {
            return vec![empty_line(is_empty)];
        };
        let (mut fields, mut more) = (fields.into_iter().peekable(), more.iter().peekable());
        let mut line: Vec<Cow<'a, str>> = vec![];
        for (place, column) in &self.columns {
            let raw = match column {
                Col::Old(_) if *place > last => break,
                Col::Old(column) => match fields.next_if(|field| field.place == *place) {
                    Some(field) => field.raw,
                    None => self.review.field_of("", Some(*column), None).into(),
                },
                Col::New(_) => {
                    let text = more
                        .next_if(|(at, _)| at == place)
                        .map(|(_, text)| text.as_str());
                    let text = text.unwrap_or_default();
                    self.review.field_of(text, None, None).into()
                }
            };
            line.push(raw);
        }
        match &line[..] {
            [only] if only.is_empty() => vec![empty_line(is_empty)],
            _ => line,
        }
    }
}

/// One empty field alone would look like no row at all.
fn empty_line(was_empty: bool) -> Cow<'static, str> {
    if was_empty { "" } else { "\"\"" }.into()
}

impl Review {
    /// The columns of the CSV that are still there, and their places in the sheet.
    fn now(&self) -> impl Iterator<Item = (usize, usize)> {
        let now = self.places.now.iter().enumerate();
        now.filter_map(|(column, place)| Some((column, (*place)?)))
    }

    /// The old field, or an empty one behind the end of the old row and in a new one.
    fn unchanged(&self, old: Option<usize>, column: usize) -> Cow<'_, str> {
        match old.and_then(|old| self.table.field(old, column)) {
            Some(raw) => raw.into(),
            None => self.field_of("", Some(column), None).into(),
        }
    }
}
