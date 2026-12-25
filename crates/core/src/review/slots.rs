//! The cells that do not hold the value that we put there.

use std::borrow::Cow;

use crate::days::shifted_day_text;
use crate::decide::percent_text;
use crate::*;

pub(super) struct Slot {
    pub(super) decision: Decision,
    /// Its value is the result of a formula.
    pub(super) is_formula: bool,
    /// Behind the answer `New` stands a text that we have made: 501234567 -> 0501234567.
    pub(super) is_shaped: bool,
}

impl Slot {
    /// A cell that would simply be written becomes a question.
    pub(super) fn doubt(&mut self, kind: Kind) {
        let decision = std::mem::replace(&mut self.decision, Decision::Write(String::new()));
        let new = match decision {
            Decision::Write(text) => Some(text),
            Decision::Ask {
                form: Some(form),
                lead: Choice::Form,
                ..
            } => {
                self.is_shaped = true;
                Some(form)
            }
            Decision::Ask { new, .. } => new,
        };
        self.decision = Decision::Ask {
            kind,
            new,
            form: None,
            lead: Choice::Keep,
        };
    }

    /// Excel calculates only when it is told to: the result of a formula can be an old one, whatever else is to say about it.
    fn doubt_old_result(&mut self) {
        let has_text = |text: &Option<String>| text.as_ref().is_some_and(|text| !text.is_empty());
        match &mut self.decision {
            Decision::Write(_) => self.doubt(Kind::Stale),
            Decision::Ask {
                kind,
                new,
                form,
                lead,
            } if has_text(new) || has_text(form) => {
                *kind = Kind::Stale;
                *lead = Choice::Keep;
            }
            Decision::Ask { .. } => {}
        }
    }
}

impl Review {
    /// `cell`: `None` when it is empty now. `was`: the old text, `None` in a new row.
    pub(super) fn slot(
        &self,
        cell: Option<&Cell>,
        facts: &Facts,
        was: Option<&str>,
        is_title: bool,
    ) -> Slot {
        let decision = match cell {
            None => Decision::Write(String::new()),
            Some(cell) => decide(cell, facts, was, is_title, self.shift),
        };
        Slot {
            decision: self.in_our_letters(decision),
            is_formula: cell.is_some_and(|cell| cell.formula.is_some()),
            is_shaped: false,
        }
    }

    pub(super) fn doubt_old_result(&self, slot: &mut Slot) {
        if slot.is_formula && self.by_hand {
            slot.doubt_old_result();
        }
    }

    /// Nothing is offered that the alphabet of this file cannot write.
    fn in_our_letters(&self, decision: Decision) -> Decision {
        match decision {
            Decision::Write(text) if self.fits(&text) => Decision::Write(text),
            Decision::Write(text) => Decision::Ask {
                kind: Kind::Letters,
                new: None,
                // the Persian yeh looks like the Arabic one
                form: Some(text.replace('\u{6cc}', "\u{64a}")).filter(|text| self.fits(text)),
                lead: Choice::Keep,
            },
            Decision::Ask {
                kind,
                new,
                form,
                lead,
            } => Decision::Ask {
                kind,
                new: new.filter(|text| self.fits(text)),
                form: form.filter(|text| self.fits(text)),
                lead,
            },
        }
    }

    /// What a person sees in the lists for this cell: a day as a day, a percentage as a percentage.
    pub(super) fn shown<'a>(&self, cell: Option<&'a Cell>) -> Cow<'a, str> {
        let Some(cell) = cell else {
            return "".into();
        };
        match &cell.value {
            Value::Bool(value) => if *value { "TRUE" } else { "FALSE" }.into(),
            Value::Text(text) | Value::Date(text) => (&**text).into(),
            Value::Error(text) => text.as_deref().unwrap_or_default().into(),
            Value::Number(value) => self.shown_number(cell.look, *value).into(),
        }
    }

    fn shown_number(&self, look: Look, value: f64) -> String {
        let day = || shifted_day_text(value, self.shift);
        match look {
            Look::Percent if value.abs() < 1e15 => percent_text(value),
            Look::Date => day().unwrap_or_else(|| number_text(value, 0)),
            _ => number_text(value, 0),
        }
    }
}

/// Does the cell hold exactly the value that we put there?
pub(super) fn holds(cell: Option<&Cell>, put: &Key) -> bool {
    match (cell.map(|cell| &cell.value), put) {
        (None, Key::Empty) => true,
        (Some(Value::Number(value)), Key::Number(bits)) => *value == f64::from_bits(*bits),
        (Some(Value::Text(text)), Key::Text(put)) => **text == **put,
        _ => false,
    }
}

/// The same text in a cell, where a line break is always LF.
pub(super) fn is_same_text(one: &str, other: &str) -> bool {
    let has_long_break = one.contains("\r\n") || other.contains("\r\n");
    one == other || has_long_break && one.replace("\r\n", "\n") == other.replace("\r\n", "\n")
}
