//! The rows of the new CSV, out of the rows of the sheet and the answers. Chapters 10.1 to 10.3 of `docs/core.md`.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

use super::asking::{Ask, Asking};
use super::rows::{Row, is_wide};
use super::*;

/// The old text, the new one, what every answer writes, and the answer.
const TEXTS_OF_A_QUESTION: usize = 6;

/// A row of the new file.
#[derive(Clone)]
pub(super) struct Draft<'a> {
    pub(super) source: Option<usize>,
    /// In the sheet. `None`: nothing of it stands there.
    pub(super) row: Option<usize>,
    pub(super) fields: Fields<'a>,
    /// Something waits for an answer, and the old row was put back.
    pub(super) is_put_back: bool,
    /// Added in Excel and written before: its row on the disk.
    pub(super) on_disk: Option<usize>,
}

impl Draft<'_> {
    /// So many of its fields had to be made.
    fn new_fields(&self) -> usize {
        match &self.fields {
            Fields::Old => 0,
            Fields::New(fields) => fields.len(),
        }
    }
}

#[derive(Clone)]
pub(super) enum Fields<'a> {
    /// Exactly those of its old row.
    Old,
    /// One for each of the first columns of the new file.
    New(Vec<Cow<'a, str>>),
}

/// What the answers make of the sheet.
pub(super) struct Writer<'a> {
    pub(super) review: &'a Review,
    pub(super) asking: Asking<'a>,
    order: Order,
    /// The new columns that go into the file, from left to right.
    pub(super) inside: Vec<&'a NewColumn>,
    /// The columns of the new file from left to right, with their places in the sheet. The same in all rows.
    pub(super) columns: Vec<(usize, Col)>,
    /// The new file has the columns of the old one, in their order, and no others.
    pub(super) has_old_columns: bool,
    /// So many texts may still be made. One value far to the right makes every row longer, and a million nearly empty rows are
    /// a million questions.
    room: usize,
    pub(super) changed: Vec<Change>,
    pub(super) added: Vec<AddedRow>,
    pub(super) removed: Vec<RemovedRow>,
    pub(super) waiting: Vec<Waiting>,
    pub(super) unlike: Unlike,
}

/// Where the new file does not say what the sheet says, because somebody has decided it. For the last check.
#[derive(Default)]
pub(super) struct Unlike {
    /// Rows of the sheet that are left out, stay as they were, or wait.
    pub(super) rows: HashSet<usize>,
    /// Cells with a text from an answer, or in a form that we have given it.
    pub(super) cells: HashSet<(usize, Col)>,
    /// Old rows that are empty lines now.
    pub(super) emptied: HashSet<usize>,
}

/// A row of the sheet, now that it is decided which new columns go in.
struct Shown<'a> {
    row: &'a Row,
    kind: Option<Kind>,
    count: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum What {
    /// As it stands in the sheet.
    New,
    /// An empty line.
    Empty,
    /// The old row.
    Keep,
}

/// What became of one row of the sheet.
pub(super) struct Made<'a> {
    pub(super) row: &'a Row,
    /// So many equal lines.
    pub(super) count: usize,
    /// `None`: it is left out.
    pub(super) draft: Option<Draft<'a>>,
    pub(super) changed: Vec<Change>,
    pub(super) added: Option<AddedRow>,
    /// A question about it is open.
    pub(super) waits: bool,
}

impl<'a> Writer<'a> {
    pub(super) fn new(review: &'a Review, answers: Answers<'a>, order: Order) -> Writer<'a> {
        let mut writer = Writer {
            review,
            asking: Asking::new(review, answers),
            order,
            inside: vec![],
            columns: vec![],
            has_old_columns: false,
            room: review.most_texts,
            changed: vec![],
            added: vec![],
            removed: vec![],
            waiting: vec![],
            unlike: Unlike::default(),
        };
        writer.inside = writer.ask_about_new_columns();
        writer.columns = review.columns_with(&writer.inside);
        let old = (0..review.table.width).map(Col::Old);
        writer.has_old_columns = writer.columns.iter().map(|(_, column)| *column).eq(old);
        writer
    }

    fn ask_about_new_columns(&mut self) -> Vec<&'a NewColumn> {
        let mut inside = vec![];
        for column in &self.review.extra {
            let mut options = vec![(Choice::Out, String::new())];
            if column.can_go_in {
                options.push((Choice::In, String::new()));
            }
            let answer = self.asking.ask(Ask {
                kind: Kind::Column,
                column: Some(Col::New(column.place)),
                row: None,
                old_row: None,
                count: 1,
                old: Some(String::new()),
                now: format!("{} ({})", column.title, column.count),
                options,
                is_first_suggested: true,
            });
            if matches!(answer, Some((Reply::Choice(Choice::In), _))) {
                inside.push(column);
            }
        }
        inside
    }

    /// What stands in a row in the new columns that go in.
    pub(super) fn beside(&self, row: &Row) -> Vec<(&'a NewColumn, &'a Cell)> {
        let cells = self.review.sheet.row(row.row);
        let cell = |column: &&'a NewColumn| Some((*column, cells?.cell(column.place)?));
        self.inside.iter().filter_map(cell).collect()
    }

    fn spend(&mut self, texts: usize) -> Result<(), Refused> {
        let most = self.review.most_texts;
        let room = self.room.checked_sub(texts);
        self.room = room.ok_or_else(|| Refused::TooLarge(format!("over {most} texts")))?;
        Ok(())
    }

    /// The rows of the new file, as they stand in the sheet. Behind them the empty lines from the end of the old file.
    pub(super) fn drafts(&mut self) -> Result<Vec<Draft<'a>>, Refused> {
        let review = self.review;
        let mut is_there = vec![false; review.old_count];
        let mut made = Vec::with_capacity(review.rows.len());
        for shown in self.rows() {
            let row = self.make(&shown)?;
            if row.draft.is_some()
                && let Some(is_there) = row.row.source.and_then(|old| is_there.get_mut(old))
            {
                *is_there = true;
            }
            made.push(row);
        }
        let mut gone: Vec<usize> = (0..review.old_count)
            .filter(|old| !is_there[*old])
            .collect();
        let together = self.must_wait_together(&made, !gone.is_empty());
        let mut drafts = vec![];
        for row in made {
            self.take(row, together, &mut drafts)?;
        }
        if together {
            let cells = |old: &usize| Waiting::Removed {
                old_row: *old,
                cells: review.old_texts(*old),
            };
            self.waiting.extend(gone.iter().map(cells));
            drafts = self.with_gone_rows(drafts, &std::mem::take(&mut gone))?;
        }
        self.put_titles_on_top(&mut drafts, &mut gone)?;
        self.removed = gone
            .into_iter()
            .map(|old| RemovedRow {
                old_row: old,
                cells: review.old_texts(old),
            })
            .collect();
        for old in review.old_count..review.table.rows.len() {
            drafts.push(self.old_draft(old)?);
        }
        Ok(drafts)
    }

    /// A row that has something only in new columns is an empty row while they stay out, and below all others it is none. When one of
    /// them goes in, nothing of it may be lost without a word.
    fn rows(&self) -> Vec<Shown<'a>> {
        let mut rows: Vec<Shown<'a>> = Vec::with_capacity(self.review.rows.len());
        for row in &self.review.rows {
            let mut kind = row.kind;
            if kind == Some(Kind::BlankRow) {
                if !self.beside(row).is_empty() {
                    kind = Some(self.kind_beside(row));
                } else if row.row >= self.review.found {
                    continue;
                } else if let Some(above) = rows.last_mut()
                    && above.kind == kind
                    && above.row.row + above.count == row.row
                {
                    above.count += row.count;
                    continue;
                }
            }
            rows.push(Shown {
                row,
                kind,
                count: row.count,
            });
        }
        rows
    }

    fn kind_beside(&self, row: &Row) -> Kind {
        let has_total = self.beside(row).iter().any(|(_, cell)| {
            let formula = cell.formula.as_ref();
            formula.is_some_and(|formula| is_wide(&formula.text))
        });
        if has_total {
            Kind::TotalRow
        } else {
            Kind::LooseRow
        }
    }

    fn make(&mut self, shown: &Shown<'a>) -> Result<Made<'a>, Refused> {
        let (row, asked) = (shown.row, self.asking.count);
        let (mut what, mut waits) = (Some(What::New), false);
        if let Some(kind) = shown.kind {
            let answer = self.ask_about_row(shown, kind);
            what = match answer.as_ref().map(|(reply, _)| reply) {
                Some(Reply::Choice(Choice::New)) => Some(What::New),
                Some(Reply::Choice(Choice::Empty)) => Some(What::Empty),
                Some(Reply::Choice(Choice::Keep)) => Some(What::Keep),
                Some(_) => None,
                // an old row stays as it is, and a new one is not there yet
                None if row.source.is_some() => Some(What::Keep),
                None => {
                    waits = true;
                    None
                }
            };
        }
        if matches!(what, None | Some(What::Keep)) {
            self.unlike.rows.insert(row.row);
        }
        if let (Some(What::Empty), Some(old)) = (what, row.source) {
            self.unlike.emptied.insert(old);
        }
        let made = match what {
            Some(what) => self.line(row, shown.count, what),
            None => Made {
                row,
                count: shown.count,
                draft: None,
                changed: vec![],
                added: None,
                waits,
            },
        };
        let shown_whole = if shown.kind.is_some() { row.width } else { 0 };
        let fields = made.draft.as_ref().map_or(0, Draft::new_fields);
        let asked = (self.asking.count - asked) * TEXTS_OF_A_QUESTION;
        self.spend(shown_whole + fields + asked)?;
        Ok(made)
    }

    fn ask_about_row(&mut self, shown: &Shown<'_>, kind: Kind) -> Option<(Reply, String)> {
        let row = shown.row;
        let mut choices = match kind {
            Kind::BlankRow => vec![Choice::Out, Choice::Empty],
            Kind::EmptiedRow if row.stays => vec![Choice::Keep, Choice::Out, Choice::Empty],
            Kind::EmptiedRow => vec![Choice::Out, Choice::Empty],
            Kind::ShiftedRow => vec![Choice::Keep, Choice::New],
            _ => vec![Choice::Out, Choice::New],
        };
        if kind == Kind::EmptiedRow && !row.stays && row.sure {
            choices.push(Choice::Keep);
        }
        let before = row.source.map(|old| self.review.old_texts(old));
        let separator = self.review.table.separator.to_string();
        let now = match kind {
            Kind::BlankRow => String::new(),
            _ => self.texts_now(row).join(&separator),
        };
        self.asking.ask(Ask {
            kind,
            column: None,
            row: Some(row.row),
            old_row: row.source,
            count: shown.count,
            old: Some(before.unwrap_or_default().join(&separator)),
            now,
            options: choices
                .into_iter()
                .map(|choice| (choice, String::new()))
                .collect(),
            is_first_suggested: true,
        })
    }

    /// What a person sees in this row.
    fn texts_now(&self, row: &Row) -> Vec<Cow<'a, str>> {
        let review = self.review;
        let shown = |column: usize| {
            let old = || row.source.map(|old| review.table.text_at(old, column));
            match (review.places.now.get(column), row.slot(column)) {
                (Some(None), _) => "".into(),
                (_, Some(_)) => review.shown(review.cell(row.row, column)),
                _ => old().unwrap_or_default(),
            }
        };
        let new = self.beside(row).into_iter();
        let new = new.map(|(_, cell)| review.shown(Some(cell)));
        (0..row.width).map(shown).chain(new).collect()
    }

    /// Nobody can say which of the removed rows a new row is that waits, or one that is perhaps another one than we think. Then only
    /// rows are written that are surely the old ones, and all others wait together.
    fn must_wait_together(&self, made: &[Made<'_>], are_some_gone: bool) -> bool {
        made.iter()
            .any(|made| made.waits && !self.is_known(made.row))
            && (are_some_gone
                || made
                    .iter()
                    .any(|made| !made.changed.is_empty() && !self.is_known(made.row)))
    }

    /// Surely the old row, with something in it that is still the same, and with its old name: a row that got the name of another one
    /// may stand for that one, and the other one would be missing.
    fn is_known(&self, row: &Row) -> bool {
        let Some(old) = row.source.filter(|_| row.sure) else {
            return false;
        };
        let is_same = |column: usize| column < row.width && row.slot(column).is_none();
        let has_text = |column: &usize| !self.review.table.text_at(old, *column).is_empty();
        let has_name = self.review.is_title_row(row.source) || self.review.name.is_none_or(is_same);
        let mut alive = self.review.alive();
        has_name && alive.any(|column| is_same(column) && has_text(&column))
    }

    /// The row goes into the file, or it waits and the old one stands there.
    fn take(
        &mut self,
        made: Made<'a>,
        together: bool,
        drafts: &mut Vec<Draft<'a>>,
    ) -> Result<(), Refused> {
        let Some(draft) = made.draft else {
            return Ok(()); // left out
        };
        let row = made.row;
        if !made.waits && !(together && !self.is_known(row)) {
            self.changed.extend(made.changed);
            self.added.extend(made.added);
            let below = |rows| Draft {
                row: draft.row.map(|row| row + rows),
                ..draft.clone()
            };
            drafts.extend((0..made.count).map(below));
            return Ok(());
        }
        self.unlike.rows.insert(row.row);
        self.waiting
            .extend(made.changed.into_iter().map(Waiting::Cell));
        self.waiting.extend(made.added.map(Waiting::Added));
        if let Some(old) = row.source {
            // as it was, as a whole: what stands in a new column waits too
            let new = self.new_cells(&draft, row.row, old);
            self.waiting.extend(new);
            drafts.push(Draft {
                row: Some(row.row),
                ..self.old_draft(old)?
            });
        }
        Ok(())
    }

    fn new_cells(&self, draft: &Draft<'_>, row: usize, old_row: usize) -> Vec<Waiting> {
        let Fields::New(fields) = &draft.fields else {
            return vec![];
        };
        let cells = self
            .columns
            .iter()
            .zip(fields)
            .filter_map(|((_, column), field)| {
                let text = text_of(field);
                let is_new = matches!(column, Col::New(_)) && !text.is_empty();
                is_new.then(|| {
                    Waiting::Cell(Change {
                        row,
                        old_row,
                        column: *column,
                        old: String::new(),
                        new: text.into_owned(),
                        how: Source::New,
                        look: vec![],
                    })
                })
            });
        cells.collect()
    }

    /// An old row as it was. Only its columns can be others.
    fn old_draft(&mut self, old: usize) -> Result<Draft<'a>, Refused> {
        let draft = Draft {
            source: Some(old),
            row: None,
            fields: self.old_fields(old),
            is_put_back: true,
            on_disk: None,
        };
        self.spend(draft.new_fields())?;
        Ok(draft)
    }

    /// Removed rows that wait: each one stands behind the nearest old row before it.
    fn with_gone_rows(
        &mut self,
        drafts: Vec<Draft<'a>>,
        gone: &[usize],
    ) -> Result<Vec<Draft<'a>>, Refused> {
        let there: HashSet<usize> = drafts.iter().filter_map(|draft| draft.source).collect();
        let mut behind: BTreeMap<Option<usize>, Vec<Draft<'a>>> = BTreeMap::new();
        let (mut last, mut missing) = (None, gone.iter().copied().peekable());
        for old in 0..self.review.old_count {
            if missing.next_if_eq(&old).is_some() {
                behind.entry(last).or_default().push(self.old_draft(old)?);
            } else if there.contains(&old) {
                last = Some(old);
            }
        }
        let mut all = behind.remove(&None).unwrap_or_default();
        for draft in drafts {
            let old = draft.source;
            all.push(draft);
            all.extend(old.and_then(|_| behind.remove(&old)).unwrap_or_default());
        }
        Ok(all)
    }

    /// Sorting without "my data has headers" moves the titles, and deleting loses them.
    fn put_titles_on_top(
        &mut self,
        drafts: &mut Vec<Draft<'a>>,
        gone: &mut Vec<usize>,
    ) -> Result<(), Refused> {
        let review = self.review;
        let now = match review.head {
            Head::Fine => return Ok(()),
            // in the old order they stand on top
            Head::Moved if self.order == Order::Old => return Ok(()),
            Head::Moved => "moved",
            Head::Gone => "gone",
        };
        let Some(head) = review.table.head else {
            return Ok(());
        };
        let answer = self.asking.ask(Ask {
            kind: Kind::Head,
            column: None,
            row: None,
            old_row: Some(head),
            count: 1,
            old: Some(String::new()),
            now: now.into(),
            options: vec![(Choice::Top, String::new()), (Choice::New, String::new())],
            is_first_suggested: true,
        });
        if matches!(answer, Some((Reply::Choice(Choice::New), _))) {
            return Ok(());
        }
        let titles = match drafts.iter().position(|draft| draft.source == Some(head)) {
            Some(at) => drafts.remove(at),
            None => {
                gone.retain(|old| *old != head);
                self.old_draft(head)?
            }
        };
        let first = drafts.iter().position(|draft| review.has_text(draft));
        drafts.insert(first.unwrap_or(drafts.len()), titles);
        Ok(())
    }
}

impl Review {
    pub(super) fn old_texts(&self, old: usize) -> Vec<String> {
        self.table.texts(old).map(Cow::into_owned).collect()
    }

    /// The texts of a row of the new file.
    pub(super) fn texts_of(&self, draft: &Draft<'_>) -> Vec<String> {
        match (&draft.fields, draft.source) {
            (Fields::New(fields), _) => {
                let texts = fields.iter().map(|field| text_of(field).into_owned());
                texts.collect()
            }
            (Fields::Old, Some(old)) => self.old_texts(old),
            (Fields::Old, None) => vec![],
        }
    }

    fn has_text(&self, draft: &Draft<'_>) -> bool {
        self.texts_of(draft).iter().any(|text| !text.is_empty())
    }

    /// The columns of the new file from left to right, when these new ones go in.
    fn columns_with(&self, inside: &[&NewColumn]) -> Vec<(usize, Col)> {
        let now = self.places.now.iter().enumerate();
        let old = now.filter_map(|(column, place)| Some(((*place)?, Col::Old(column))));
        let new = inside
            .iter()
            .map(|column| (column.place, Col::New(column.place)));
        let mut columns: Vec<(usize, Col)> = old.chain(new).collect();
        columns.sort_unstable();
        columns
    }
}
