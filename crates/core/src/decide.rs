//! `CORE.md`, chapter 9. What a changed cell becomes

use serde::{Deserialize, Serialize};

use crate::*;

/// What is not clear about a cell, a row or a column. In the order in which the window shows them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Head,
    Alone,
    Column,
    Error,
    NoResult,
    Stale,
    Long,
    Twin,
    Zeros,
    Plus,
    Apostrophe,
    Date,
    MaybeDate,
    Percent,
    Truth,
    Form,
    Decimals,
    Comma,
    Spelling,
    Digits,
    Far,
    Word,
    Hidden,
    Equals,
    Letters,
    Merged,
    Titles,
    ShiftedRow,
    EmptiedRow,
    BlankRow,
    TotalRow,
    LooseRow,
}
/// The answers that a question can offer.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Choice {
    /// The old text.
    Keep,
    /// The value of the workbook, plainly written.
    New,
    /// The same value in the form of its column.
    Form,
    Empty,
    /// This row or column does not go into the CSV.
    Out,
    In,
    /// The titles go back to the top.
    Top,
}

impl Kind {
    /// Its name in `texts.csv` (behind `q.`) and in `vectors/`.
    pub fn code(self) -> &'static str {
        match self {
            Kind::Head => "head",
            Kind::Alone => "alone",
            Kind::Column => "column",
            Kind::Error => "error",
            Kind::NoResult => "no-result",
            Kind::Stale => "stale",
            Kind::Long => "long",
            Kind::Twin => "twin",
            Kind::Zeros => "zeros",
            Kind::Plus => "plus",
            Kind::Apostrophe => "apostrophe",
            Kind::Date => "date",
            Kind::MaybeDate => "maybe-date",
            Kind::Percent => "percent",
            Kind::Truth => "truth",
            Kind::Form => "form",
            Kind::Decimals => "decimals",
            Kind::Comma => "comma",
            Kind::Spelling => "spelling",
            Kind::Digits => "digits",
            Kind::Far => "far",
            Kind::Word => "word",
            Kind::Hidden => "hidden",
            Kind::Equals => "equals",
            Kind::Letters => "letters",
            Kind::Merged => "merged",
            Kind::Titles => "titles",
            Kind::ShiftedRow => "shifted-row",
            Kind::EmptiedRow => "emptied-row",
            Kind::BlankRow => "blank-row",
            Kind::TotalRow => "total-row",
            Kind::LooseRow => "loose-row",
        }
    }
}

impl Choice {
    /// Its name in `texts.csv` (behind the kind of the question) and in `vectors/`.
    pub fn code(self) -> &'static str {
        match self {
            Choice::Keep => "keep",
            Choice::New => "new",
            Choice::Form => "form",
            Choice::Empty => "empty",
            Choice::Out => "out",
            Choice::In => "in",
            Choice::Top => "top",
        }
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Decision {
    Write(String),
    Ask {
        kind: Kind,
        new: Option<String>,
        form: Option<String>,
        lead: Choice,
    },
} // lead: Keep, New or Form

pub struct Facts {/* 9.1 */}
impl Facts {
    pub fn of(table: &Table, column: usize) -> Facts {
        todo!()
    }
    pub fn new_column(cells: &[&Cell]) -> Facts {
        todo!()
    }
}
/// What a changed cell becomes. `old`: `None` in a new row.
pub fn decide(cell: &Cell, facts: &Facts, old: Option<&str>, title: bool, shift: f64) -> Decision {
    let look = match cell.look {
        Look::Mark => Look::Mark,
        _ => Look::Plain,
    };
    follow(decide_once(cell, facts, old, title, shift), old, |text| {
        let typed = Cell {
            value: Value::Text(text.into()),
            look,
            places: None,
            formula: None,
        };
        decide_once(&typed, facts, old, title, shift)
    })
}

/// 9.2 to 9.4
fn decide_once(cell: &Cell, facts: &Facts, old: Option<&str>, title: bool, shift: f64) -> Decision {
    todo!()
}

/// `SPEC.md` 4.1: an answer never jumps over a question. What we would suggest is given to the rules once more, as if it had
/// been typed. When they ask, we follow their suggestion, and when they have none, we have none either.
fn follow(first: Decision, old: Option<&str>, typed: impl Fn(&str) -> Decision) -> Decision {
    let Some(suggested) = lead_of(&first).map(str::to_owned) else {
        return first;
    };
    let Decision::Ask {
        kind,
        new,
        form,
        lead,
    } = first
    else {
        return first;
    };
    let ask = |form, lead| Decision::Ask {
        kind,
        new: new.clone(),
        form,
        lead,
    };
    let mut text = suggested.clone();
    for _ in 0..4 {
        let next = if old == Some(text.as_str()) {
            text.clone()
        } else {
            match typed(&text) {
                Decision::Write(next) => next,
                then => match (lead_of(&then), &then) {
                    (Some(next), _) => next.to_owned(),
                    // RTL mark + 46380: without the mark it could be a day. Offered, but not suggested
                    (
                        None,
                        Decision::Ask {
                            kind: Kind::Word,
                            form: Some(tidy),
                            ..
                        },
                    ) if lead == Choice::Form => {
                        return ask(Some(tidy.clone()), Choice::Keep);
                    }
                    _ if lead == Choice::Form => return ask(Some(text), Choice::Keep),
                    _ => return ask(form, Choice::Keep),
                },
            }
        };
        if next == text {
            return match lead {
                Choice::Form => ask(Some(text), lead),
                _ if text == suggested => ask(form, lead),
                _ => ask(form, Choice::Keep), // `new` is always the plain value of the workbook
            };
        }
        text = next;
    }
    ask(form, Choice::Keep)
}

/// The text behind the lead. `None`: written at once, or nothing but the old text is suggested.
fn lead_of(decision: &Decision) -> Option<&str> {
    match decision {
        Decision::Ask {
            new,
            lead: Choice::New,
            ..
        } => new.as_deref(),
        Decision::Ask {
            form,
            lead: Choice::Form,
            ..
        } => form.as_deref(),
        _ => None,
    }
}
pub fn options_of(
    decision: &Decision,
    old: Option<&str>,
    sure: bool,
) -> (Vec<(Choice, String)>, bool) {
    todo!()
} // bool: the first one is suggested
pub fn steps(old: &[Key], now: &[Key], most: usize) -> Option<usize> {
    todo!()
} // None: more than `most`
pub fn moved_by(old: &[Key], now: &[Key]) -> i32 {
    todo!()
} // 10.1, 0: nothing moved

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(kind: Kind, new: &str, form: Option<&str>, lead: Choice) -> Decision {
        Decision::Ask {
            kind,
            new: Some(new.into()),
            form: form.map(Into::into),
            lead,
        }
    }

    /// A column of prices, very small: what the real rules say about these texts.
    fn prices(text: &str) -> Decision {
        match text {
            "46380.00" => ask(Kind::MaybeDate, text, None, Choice::Keep),
            "12,75" => ask(Kind::Word, text, Some("12.75"), Choice::Keep),
            "\u{661}\u{662}.\u{665}" => ask(Kind::Digits, text, Some("12.50"), Choice::Form),
            "13.505" => ask(Kind::Decimals, text, Some("13.51"), Choice::New),
            _ => Decision::Write(text.into()),
        }
    }

    #[test]
    fn an_answer_never_jumps_over_a_question() {
        let hidden = |form| ask(Kind::Hidden, "raw", Some(form), Choice::Form);
        let kept = |form| ask(Kind::Hidden, "raw", Some(form), Choice::Keep);
        let old = Some("5.00");
        assert_eq!(follow(hidden("12.75"), old, prices), hidden("12.75"));
        assert_eq!(follow(hidden("46380.00"), old, prices), kept("46380.00"));
        assert_eq!(follow(hidden("12,75"), old, prices), kept("12.75"));
        // two steps in one: the sign goes, and then the digits become 0 to 9
        assert_eq!(
            follow(hidden("\u{661}\u{662}.\u{665}"), old, prices),
            hidden("12.50")
        );
        // asked again with the same suggestion: the person has seen it already
        assert_eq!(follow(hidden("13.505"), old, prices), hidden("13.505"));
        assert_eq!(
            follow(hidden("46380.00"), Some("46380.00"), prices),
            hidden("46380.00")
        );
        let date = |lead| ask(Kind::Date, "46380.00", Some("2026-12-24"), lead);
        assert_eq!(follow(date(Choice::New), old, prices), date(Choice::Keep));
        assert_eq!(follow(date(Choice::Keep), old, prices), date(Choice::Keep));
    }

    #[test]
    fn it_always_ends() {
        let longer = |text: &str| ask(Kind::Zeros, text, Some(&format!("0{text}")), Choice::Form);
        assert_eq!(
            follow(longer("7"), None, longer),
            ask(Kind::Zeros, "7", Some("07"), Choice::Keep)
        );
    }
}
