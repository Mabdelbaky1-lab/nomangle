//! The questions: which ones are open, what one of them shows, and what a click on an answer says to the engine. Chapters 9.6, 10.8 and 14.4 of
//! `docs/core.md`.
//!
//! One question is one window about one cell or one row. Only a column whose values have moved without the others is asked about as a whole. An answer always says
//! what it writes, and nothing is ever answered without a click.

use std::borrow::Cow;
use std::iter::once;
use std::ptr;

use nomangle_core::{
    Answer as Given, Choice, Item, Kind, Outcome, Question, Reply, as_number, column_letters,
    encode, is_hidden, short_pair,
};

use crate::facts::Facts;
use crate::page::{Answer, Button, Form, Page, Sign, Text, Tick, Tone, id};
use crate::shape::alphabet_name;
use crate::texts::{Words, in_a_cell, isolated, number, shown, unframed};

/// What one answer is for.
#[derive(Clone, PartialEq, Debug)]
pub struct Ask<'a> {
    pub question: &'a Question,
    pub about: About,
    pub first: &'a Item,
    /// Only when it is about a whole column: every other cell of it that has moved.
    pub others: Vec<&'a Item>,
}

/// The words depend on it: "In the file" is a value, a row, or nothing that fits into one line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum About {
    Cell,
    Row,
    /// A column, or the row with the titles.
    Whole,
}

/// The questions without an answer, in the order in which they are asked and stand in the list: the one of the engine.
pub fn asks(outcome: &Outcome) -> Vec<Ask<'_>> {
    let questions = outcome.questions.iter();
    questions.flat_map(|one| asks_of(one, false)).collect()
}

/// The ones that she has answered, in the same order.
pub fn decided(outcome: &Outcome) -> Vec<Ask<'_>> {
    let questions = outcome.questions.iter();
    questions.flat_map(|one| asks_of(one, true)).collect()
}

fn asks_of(question: &Question, is_answered: bool) -> Vec<Ask<'_>> {
    let items = question.items.iter();
    let wanted = items.filter(|item| item.reply.is_some() == is_answered);
    let (together, each): (Vec<&Item>, Vec<&Item>) =
        wanted.partition(|item| has_moved_as_one(question.kind, item));
    let mut together = together.into_iter();
    let whole = together.next().map(|first| Ask {
        question,
        about: About::Whole,
        first,
        others: together.collect(),
    });
    let each = each.into_iter().map(|first| Ask {
        question,
        about: about(question.kind),
        first,
        others: vec![],
    });
    whole.into_iter().chain(each).collect()
}

/// Nobody can say for 200 cells one after the other whether a column was sorted by mistake. But where the old value cannot be offered (the cell stands in a new
/// row), "keep the column" would leave the question open for ever: such a cell is asked about by itself.
fn has_moved_as_one(kind: Kind, item: &Item) -> bool {
    let choices = item.options.iter().map(|(choice, _)| *choice);
    kind == Kind::Alone && choices.eq([Choice::Keep, Choice::New])
}

fn about(kind: Kind) -> About {
    match kind {
        Kind::Head | Kind::Column => About::Whole,
        Kind::ShiftedRow | Kind::EmptiedRow | Kind::BlankRow | Kind::TotalRow | Kind::LooseRow => {
            About::Row
        }
        _ => About::Cell,
    }
}

impl<'a> Ask<'a> {
    pub fn items(&self) -> impl Iterator<Item = &'a Item> {
        once(self.first).chain(self.others.iter().copied())
    }

    /// Her answer keeps something out of the CSV that Excel shows. Nobody misses an empty row.
    pub fn holds_back(&self) -> bool {
        match &self.first.reply {
            Some(Reply::Text(_)) => true,
            Some(Reply::Choice(Choice::Keep | Choice::Empty)) => true,
            Some(Reply::Choice(Choice::Out)) => !self.is_about_an_empty_row(),
            _ => false,
        }
    }

    /// Its text would only be a row of separators.
    pub fn is_about_an_empty_row(&self) -> bool {
        matches!(self.question.kind, Kind::BlankRow | Kind::EmptiedRow)
    }

    /// What can be answered, the suggested one first. The engine knows the row only as it was opened. When the file has another one now, "keep the old row" would
    /// put a row there that nobody has seen since. Where nothing is suggested, the answer that writes nothing doubtful stands on top: "Keep" in an old row, and
    /// "Leave it empty" in a new one, which has nothing to keep.
    fn offered(&self, facts: &Facts<'_>) -> Vec<Choice> {
        let old_row = self.first.old_row.filter(|_| self.about == About::Row);
        let is_another = old_row.is_some_and(|row| facts.is_another_row_now(row));
        let choices = self.first.options.iter().map(|(choice, _)| *choice);
        let mut offered: Vec<Choice> = choices
            .filter(|choice| !(is_another && *choice == Choice::Keep))
            .collect();
        if self.about == About::Cell && self.first.suggested.is_none() {
            offered.sort_by_key(|choice| *choice != Choice::Empty);
        }
        offered
    }

    /// What is there now, as a person reads it. Of a new row only its filled cells: `,,,0522000967,,,` says nothing more, and looks like a mistake. Where cells
    /// moved sideways their places are the point, so such a row stays as it stands in the file.
    pub fn shown_now(&self, w: Words, facts: &Facts<'_>) -> Cow<'a, str> {
        let now = &self.first.now;
        if self.about != About::Row || self.first.old_row.is_some() {
            return now.into();
        }
        let filled = now.split(facts.disk.separator());
        let filled: Vec<&str> = filled.filter(|text| !text.is_empty()).collect();
        filled.join(&w.t("form.join", &[])).into()
    }

    fn suggested(&self, facts: &Facts<'_>) -> Option<Choice> {
        let offered = self.offered(facts);
        self.first
            .suggested
            .filter(|choice| offered.first() == Some(choice))
    }

    /// Would the same answer mean the same? More than the same words: whatever is different in one point is asked about by itself.
    fn is_like(&self, other: &Ask<'_>, facts: &Facts<'_>) -> bool {
        ptr::eq(self.question, other.question)
            && self.offered(facts) == other.offered(facts)
            && self.suggested(facts) == other.suggested(facts)
    }
}

/// The other questions that the box "the same answer for the others" is about.
fn like<'b, 'a>(
    facts: &'b Facts<'_>,
    asks: &'b [Ask<'a>],
    ask: &'b Ask<'a>,
) -> impl Iterator<Item = &'b Ask<'a>> {
    asks.iter()
        .filter(move |other| !ptr::eq(*other, ask) && ask.is_like(other, facts))
}

/// The window for one of the questions. `done`: so many were answered since the person began. `same`: the box is ticked.
pub fn page(
    w: Words,
    facts: &Facts<'_>,
    asks: &[Ask<'_>],
    at: usize,
    done: usize,
    same: bool,
) -> Option<Page> {
    let ask = asks.get(at)?;
    let said = Said { w, facts, ask };
    let all = done + asks.len();
    let count = [("i", &*number(done + at + 1)), ("n", &*number(all))];
    let others = like(facts, asks, ask).count();
    let key = match ask.about {
        About::Row => "ask.same.rows",
        _ => "ask.same",
    };
    Some(Page {
        name: match ask.question.kind {
            Kind::Alone if ask.about == About::Whole => "ask-alone",
            _ => "ask",
        },
        form: Form::Question,
        width: 470,
        title: match all {
            1 => w.titled(facts.file),
            _ => w.t("ask.count", &count),
        },
        sign: Sign::Ask,
        headline: said.head(),
        lines: said.lines(),
        answers: said.answers(),
        tick: (others > 0).then(|| Tick {
            id: id::TICK,
            text: w.t(key, &[("n", &number(others))]),
            on: same,
            help: String::new(),
        }),
        buttons: vec![Button::new(id::HARMLESS, w.t("b.cancel", &[]))],
        main: ask.suggested(facts).map(|_| id::ANSWER),
        close: id::HARMLESS,
        ..Page::default()
    })
}

/// The word for this question in the last column of the list. The window gives a cell its direction, so there are no signs around a value.
pub fn note(w: Words, facts: &Facts<'_>, ask: &Ask<'_>) -> String {
    unframed(&Said { w, facts, ask }.note())
}

/// What she has answered, in the words of the button that she has pressed. The window gives a cell its direction.
pub fn answered(w: Words, facts: &Facts<'_>, ask: &Ask<'_>) -> String {
    let said = Said { w, facts, ask };
    let (words, _) = match &ask.first.reply {
        Some(Reply::Choice(choice)) => said.answer(*choice),
        // "keep" was about another value than the one that was opened: see `reply`
        Some(Reply::Text(text)) if said.before().as_deref() == Some(text) => said.keep(),
        Some(Reply::Text(text)) => (w.t("a.new", &[("new", &shown(text))]), String::new()),
        None => Default::default(),
    };
    in_a_cell(&words)
}

/// The next question behind this one that the box "the same for the others" is not about.
pub fn behind_the_like(facts: &Facts<'_>, asks: &[Ask<'_>], at: usize) -> usize {
    let Some(ask) = asks.get(at) else {
        return at + 1;
    };
    let mut behind = asks.iter().enumerate().skip(at + 1);
    let other = behind.find(|(_, other)| !ask.is_like(other, facts));
    other.map_or(asks.len(), |(at, _)| at)
}

/// What a click on an answer says to the engine: one answer for each cell and each row. Empty: the person types it again in Excel, and the question stays open.
pub fn answers(
    facts: &Facts<'_>,
    asks: &[Ask<'_>],
    at: usize,
    pressed: u16,
    same: bool,
) -> Vec<Given> {
    let Some(ask) = asks.get(at) else {
        return vec![];
    };
    let place = pressed.checked_sub(id::ANSWER).map(usize::from);
    let Some(choice) = place.and_then(|place| ask.offered(facts).get(place).copied()) else {
        return vec![];
    };
    let others = like(facts, asks, ask).filter(|_| same);
    let items = ask.items().chain(others.flat_map(Ask::items));
    let given = |item: &Item| Given {
        kind: ask.question.kind,
        column: ask.question.column,
        row: item.row,
        reply: reply(facts, ask, item, choice),
    };
    items.map(given).collect()
}

/// "Keep" means what stands in the file now. The engine knows only what was opened, so another text goes to it as one that the person has typed.
fn reply(facts: &Facts<'_>, ask: &Ask<'_>, item: &Item, choice: Choice) -> Reply {
    if choice == Choice::Keep
        && let Some(column) = ask.question.column
        && let Some(now) = facts.in_the_file(item.old_row, column)
        && item.old.as_deref() != Some(&*now)
    {
        return Reply::Text(now.into_owned());
    }
    Reply::Choice(choice)
}

/// The sentences of one question.
struct Said<'b, 'a> {
    w: Words,
    facts: &'b Facts<'b>,
    ask: &'b Ask<'a>,
}

impl Said<'_, '_> {
    fn kind(&self) -> Kind {
        self.ask.question.kind
    }

    fn is(&self, kind: Kind) -> bool {
        self.kind() == kind
    }

    /// What an answer writes.
    fn option(&self, choice: Choice) -> Option<&str> {
        let mut options = self.ask.first.options.iter();
        let (_, text) = options.find(|(offered, _)| *offered == choice)?;
        Some(text)
    }

    /// What stands in this cell in the file. `None`: the file does not have it.
    fn before(&self) -> Option<Cow<'_, str>> {
        let column = self.ask.question.column?;
        self.facts.in_the_file(self.ask.first.old_row, column)
    }

    /// The number of the row that Excel shows.
    fn row(&self, behind: usize) -> Option<String> {
        Some((self.ask.first.row? + behind + 1).to_string())
    }

    // ---- the sentences with their values ----

    fn note(&self) -> String {
        match self.is_left_over() {
            true => self.said("q.date.note.left"),
            false => self.said(&format!("q.{}.note", self.kind().code())),
        }
        .unwrap_or_default()
    }

    fn head(&self) -> String {
        let special = match self.kind() {
            Kind::Head if self.ask.first.now == "gone" => Some("q.head.gone"),
            Kind::Date if self.is_left_over() => Some("q.date.head.left"),
            Kind::Date if self.is_one_more_day() => Some("q.date.head.form"),
            Kind::BlankRow if self.ask.first.count > 1 => Some("q.blank-row.head.more"),
            _ => None,
        };
        let usual = format!("q.{}.head", self.kind().code());
        self.said(special.unwrap_or(&usual))
            .unwrap_or_else(|| self.note())
    }

    fn why(&self) -> Option<Text> {
        let special = match self.kind() {
            Kind::Decimals => return self.why_so_many(),
            Kind::Date if self.is_left_over() => Some("q.date.why.left"),
            // it had only the one value that moved away
            Kind::EmptiedRow if self.ask.first.suggested == Some(Choice::Keep) => {
                Some("q.emptied-row.moved")
            }
            Kind::Word if !self.others().all(|text| is_number_or_day(&text)) => {
                Some("q.word.why.unlike")
            }
            // seen in the real Excel for Windows: a picture that was put into a cell is saved like this
            Kind::Error if self.ask.first.now == "#VALUE!" => Some("q.error.why.picture"),
            _ => None,
        };
        let usual = format!("q.{}.why", self.kind().code());
        self.said(special.unwrap_or(&usual)).map(Text::plain)
    }

    /// `None`: a value that belongs into the sentence is not known. Then the window does without it.
    fn said(&self, key: &str) -> Option<String> {
        let values = self.values();
        let values: Vec<(&str, &str)> = values
            .iter()
            .map(|(name, value)| (*name, &**value))
            .collect();
        self.w.maybe(key, &values)
    }

    /// Whatever its sentences can name, without a look at the whole column: the list says a note for every question.
    fn values(&self) -> Vec<(&'static str, String)> {
        let now = Some(shown(&self.ask.first.now));
        let new = self.option(Choice::New).map(shown);
        let form = self.option(Choice::Form);
        let own = match self.kind() {
            Kind::Alone => vec![("n", Some(number(self.ask.question.items.len())))],
            Kind::Error | Kind::Truth => vec![("new", now)],
            Kind::Twin => vec![("old", self.before().map(|old| shown(&old))), ("new", now)],
            Kind::Zeros => vec![("n", form.map(|form| number(digits(form).len())))],
            Kind::Date => vec![("new", new)],
            Kind::MaybeDate => vec![("new", now), ("date", form.map(shown))],
            Kind::Percent => vec![("shown", now), ("new", new)],
            Kind::Letters => vec![
                ("letter", Some(self.missing_letter())),
                (
                    "enc",
                    Some(isolated(&alphabet_name(self.facts.shape.letters))),
                ),
            ],
            _ => vec![],
        };
        let column = self.ask.question.column;
        let last = self.ask.first.count.saturating_sub(1);
        let everywhere = [
            (
                "col",
                column.map(|column| shown(&self.facts.known.title(column))),
            ),
            ("row", self.row(0)),
            ("last", self.row(last)),
        ];
        let all = own.into_iter().chain(everywhere);
        all.filter_map(|(name, value)| Some((name, value?)))
            .collect()
    }

    /// Everything that the file has in this column.
    fn others(&self) -> impl Iterator<Item = Cow<'_, str>> {
        let column = self.ask.question.column.into_iter();
        column.flat_map(|column| self.facts.column_in_the_file(column))
    }

    /// The most decimals of this column. In a column of words the engine asks because the cell shows fewer: then a number in the file can have as many, and the
    /// sentence would be no reason.
    fn why_so_many(&self) -> Option<Text> {
        let (_, behind) = self.ask.first.now.split_once('.')?;
        let numbers = self.others().filter_map(|text| as_number(&text));
        let most = numbers.map(|(_, decimals)| decimals).max()?;
        let why = self.w.t("q.decimals.why", &[("n", &number(most))]);
        (most < behind.len()).then(|| Text::plain(why))
    }

    fn missing_letter(&self) -> String {
        let now = &self.ask.first.now;
        match encode(now, self.facts.shape.letters) {
            Err(letter) => shown(&letter.to_string()),
            Ok(_) => shown(now),
        }
    }

    // ---- days ----

    /// A number was typed over a date, and the cell kept the form of a date: `new` is suggested.
    fn is_left_over(&self) -> bool {
        self.is(Kind::Date) && self.ask.first.suggested == Some(Choice::New)
    }

    /// The column has days already, and only the way to write this one is not clear.
    fn is_one_more_day(&self) -> bool {
        let form = self.option(Choice::Form);
        form.is_some_and(|form| !self.is_the_only_day(form))
    }

    /// A day in a column of numbers is most likely a mistake, and the answer says so. The same for a time among days. Any other form than these two is one that
    /// the engine has found in the column.
    fn is_the_only_day(&self, form: &str) -> bool {
        let looks: [fn(&str) -> bool; 2] = [is_day, is_time];
        let looks = looks.into_iter().find(|looks| looks(form));
        looks.is_some_and(|looks| !self.others().any(|text| looks(&text)))
    }

    // ---- where it stands, and what stood there ----

    fn lines(&self) -> Vec<Text> {
        let what = match self.ask.about {
            About::Cell => self.lines_of_a_cell(),
            About::Row => self.lines_of_a_row(),
            About::Whole => vec![],
        };
        what.into_iter().chain(self.why()).collect()
    }

    fn lines_of_a_cell(&self) -> Vec<Text> {
        let (now, before) = (&self.ask.first.now, self.before());
        let [old, new] = short_pair(before.as_deref().unwrap_or_default(), now);
        let old = before.map(|_| self.value("ask.old", "old", &old));
        let lines = [self.place(), old, Some(self.value("ask.new", "new", &new))];
        lines.into_iter().flatten().collect()
    }

    fn lines_of_a_row(&self) -> Vec<Text> {
        let item = self.ask.first;
        let (shows_old, shows_new) = match self.kind() {
            Kind::ShiftedRow => (true, true),
            Kind::EmptiedRow => (true, false),
            Kind::BlankRow => (false, false),
            _ => (false, true),
        };
        let row = item.old_row.and_then(|row| self.facts.disk.row(row));
        let old = row
            .filter(|_| shows_old)
            .map(|row| self.facts.disk.line(row));
        let now = self.ask.shown_now(self.w, self.facts);
        let [short_old, short_new] = short_pair(old.as_deref().unwrap_or_default(), &now);
        let old = old.map(|_| self.value("ask.old", "old", &short_old));
        let new = shows_new.then(|| self.value("ask.new", "new", &short_new));
        old.into_iter().chain(new).collect()
    }

    fn value(&self, key: &str, name: &str, value: &str) -> Text {
        let value = match value {
            "" => self.w.t("changed.empty", &[]),
            value => isolated(value),
        };
        self.w.s(key, &[(name, &value)]).toned(Tone::Value)
    }

    fn place(&self) -> Option<Text> {
        let (item, column) = (self.ask.first, self.ask.question.column?);
        let row = self.row(0)?;
        let col = shown(&self.facts.known.title(column));
        let mut values = vec![("row", &*row), ("col", &*col)];
        let is_there = item.old_row.and_then(|row| self.facts.disk.row(row));
        if is_there.is_none() {
            return Some(self.w.s("ask.where.new", &values));
        }
        let named = self.facts.known.row(item.row, item.old_row, Some(column));
        let Some(name) = named.called.or(named.name).map(|name| shown(&name)) else {
            return Some(self.w.s("ask.where.plain", &values));
        };
        values.push(("name", &name));
        Some(self.w.s("ask.where", &values))
    }

    // ---- the answers ----

    fn answers(&self) -> Vec<Answer> {
        let offered = self.ask.offered(self.facts);
        let offered = offered.into_iter().map(|choice| self.answer(choice));
        let all = offered.chain(once(self.again()));
        all.zip(id::ANSWER..)
            .map(|((text, note), id)| Answer { id, text, note })
            .collect()
    }

    /// The words of an answer and the small line below them.
    fn answer(&self, choice: Choice) -> (String, String) {
        let several = self.ask.first.count > 1;
        match (self.ask.about, self.kind(), choice) {
            (_, Kind::Head, Choice::Top) => self.both("q.head.top", None),
            (_, Kind::Head, _) => self.both("q.head.new", None),
            (_, Kind::Column, Choice::In) => self.both("q.column.in", Some("q.column.in.note")),
            (_, Kind::Column, _) => self.both("q.column.out", Some("q.column.out.note")),
            (About::Whole, _, Choice::Keep) => self.both("q.alone.keep", Some("q.alone.keep.note")),
            (About::Whole, ..) => self.both("q.alone.new", Some("q.alone.new.note")),
            (_, Kind::ShiftedRow, Choice::Keep) => {
                self.both("q.shifted-row.keep", Some("q.shifted-row.keep.note"))
            }
            (_, Kind::ShiftedRow, _) => {
                self.both("q.shifted-row.new", Some("q.shifted-row.new.note"))
            }
            (About::Row, Kind::EmptiedRow, Choice::Out) => self.both("a.row.remove", None),
            (About::Row, _, Choice::Keep) => self.both("a.row.keep", Some("a.keep.note")),
            (About::Row, _, Choice::Out) if several => self.both("a.row.out.more", None),
            (About::Row, _, Choice::Out) => self.both("a.row.out", Some("a.row.out.note")),
            (About::Row, _, Choice::Empty) if several => self.both("a.row.empty.more", None),
            (About::Row, _, Choice::Empty) => self.both("a.row.empty", None),
            (About::Row, ..) => self.both("a.row.new", None),
            (About::Cell, _, Choice::Keep) => self.keep(),
            (About::Cell, ..) => self.write(choice),
        }
    }

    fn both(&self, key: &str, note: Option<&str>) -> (String, String) {
        let note = note.map(|note| self.w.t(note, &[]));
        (self.w.t(key, &[]), note.unwrap_or_default())
    }

    fn keep(&self) -> (String, String) {
        let note = self.w.t("a.keep.note", &[]);
        match self.before().as_deref() {
            // the row is not in the file any more: to keep the old value is to write it
            None => self.write(Choice::Keep),
            Some("") => (self.w.t("a.keep.empty", &[]), note),
            Some(old) => {
                let [old, _] = short_pair(old, &self.ask.first.now);
                (self.w.t("a.keep", &[("old", &isolated(&old))]), note)
            }
        }
    }

    fn write(&self, choice: Choice) -> (String, String) {
        let text = self.option(choice).unwrap_or_default();
        if text.is_empty() {
            return self.both("a.empty", Some("a.empty.note"));
        }
        if self.is(Kind::Hidden) && choice == Choice::New {
            return self.both("q.hidden.new", Some("a.new.note"));
        }
        if self.is(Kind::Hidden) && without_hidden(&self.ask.first.now) == text {
            return self.both("q.hidden.form", None);
        }
        let [_, short] = short_pair(self.before().as_deref().unwrap_or_default(), text);
        let note = match choice {
            Choice::Form => self.note_of_the_form(text),
            _ => "a.new.note",
        };
        let new = self.w.t("a.new", &[("new", &isolated(&short))]);
        (new, self.w.t(note, &[]))
    }

    /// "Written like the others in this column" only where the file has such others.
    fn note_of_the_form(&self, form: &str) -> &'static str {
        let is_percent = |text: &str| text.ends_with('%');
        match self.kind() {
            Kind::Apostrophe => "a.form.note.apostrophe",
            Kind::Decimals => "a.form.note.round",
            Kind::Form => "a.form.note.cell",
            _ if self.is_the_only_day(form) => "a.new.note.date",
            _ if is_percent(form) && !self.others().any(|text| is_percent(&text)) => "a.new.note",
            _ => "a.form.note",
        }
    }

    /// The last answer changes nothing here.
    fn again(&self) -> (String, String) {
        let column = self.ask.question.column;
        let place = column.and_then(|column| self.facts.known.place(column));
        match (self.ask.about, place, self.row(0)) {
            (About::Cell, Some(place), Some(row)) if !self.is(Kind::Alone) => {
                let cell = isolated(&format!("{}{row}", column_letters(place)));
                let note = self.w.t("a.again.note", &[("cell", &cell)]);
                (self.w.t("a.again", &[]), note)
            }
            // no single cell to type into: a whole step has to go back
            _ => self.both("q.alone.again", Some("q.alone.again.note")),
        }
    }
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// -13.50, (80.00), 1,234.50, 24/12/2026, 12:30
fn is_number_or_day(text: &str) -> bool {
    text.contains(char::is_numeric) && !text.contains(char::is_alphabetic)
}

/// 2026-12-24, with a time or without: so the engine writes a day when the column has no other form for it.
fn is_day(text: &str) -> bool {
    begins_like(text, "0000-00-00")
}

/// 12:30
fn is_time(text: &str) -> bool {
    begins_like(text, "00:00")
}

/// `0` stands for any digit.
fn begins_like(text: &str, look: &str) -> bool {
    let fits = |(sign, wanted): (u8, u8)| match wanted {
        b'0' => sign.is_ascii_digit(),
        _ => sign == wanted,
    };
    text.len() >= look.len() && text.bytes().zip(look.bytes()).all(fits)
}

/// As the engine does it: marks for the direction and spaces without a width, and wide spaces at the ends. Also those that come to an end by that: with one of
/// them left it is no text without hidden signs.
fn without_hidden(text: &str) -> String {
    const WIDE: [char; 3] = ['\u{a0}', '\u{2007}', '\u{202f}'];
    let inner = text.trim_start_matches(WIDE).trim_end_matches(WIDE);
    inner.replace(is_hidden, "").trim_matches(WIDE).to_owned()
}
