//! What stands in each control of a page. Windows gives a meaning to an `&` and to an `<a>`; here every text gets the form in which it is seen as it is.

use std::borrow::Cow;

use nomangle_flow::page::{Page, Text, Tone, id};
use nomangle_flow::texts::isolated;

use super::layout::{Font, Layout, Part, text_of};

/// Which control of Windows shows a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Label,
    Link,
    Button,
    Answer,
    Tick,
    Choice,
    Search,
    Language,
    Excerpt,
    List,
}

/// One control as it should be. The window compares it with the one that is there.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Wanted {
    pub part: Part,
    pub kind: Kind,
    pub number: u16,
    pub text: String,
    pub font: Font,
    pub enabled: bool,
}

pub fn wanted(page: &Page, layout: &Layout) -> Vec<Wanted> {
    layout
        .parts
        .iter()
        .map(|(part, _)| of(page, *part))
        .collect()
}

fn of(page: &Page, part: Part) -> Wanted {
    let kind = kind_of(page, part);
    let (font, text) = text_of(page, part).unwrap_or((Font::Body, String::new()));
    let text = match (part, kind) {
        (Part::Button(at), _) => page
            .buttons
            .get(at)
            .map_or(text, |button| button.text.clone()),
        (Part::Tick, _) => page.tick.as_ref().map_or(text, |tick| tick.text.clone()),
        (Part::Foot(at), Kind::Button) => {
            page.foot.get(at).map_or(text, |button| button.text.clone())
        }
        (Part::Foot(at), _) => page.foot.get(at).map_or(text, |link| linked(&link.text)),
        (Part::Answer(at), _) => page
            .answers
            .get(at)
            .map_or(text, |answer| exact(&answer.text)),
        (Part::Choice(_), _) => exact(&text),
        (Part::Excerpt, _) => read_aloud(page),
        (_, Kind::Link) => linked(&exact(&text)),
        _ => text,
    };
    Wanted {
        part,
        kind,
        number: number_of(page, part),
        text,
        font,
        enabled: is_enabled(page, part),
    }
}

fn kind_of(page: &Page, part: Part) -> Kind {
    match part {
        Part::Headline
        | Part::Line(_)
        | Part::Small(_)
        | Part::ChoiceNote(_)
        | Part::LanguageName => Kind::Label,
        Part::LineLink(_) | Part::SmallLink(_) => Kind::Link,
        Part::Foot(at)
            if page
                .foot
                .get(at)
                .is_some_and(|button| button.id == id::SHOW_IN_FOLDER) =>
        {
            Kind::Button
        }
        Part::Foot(_) => Kind::Link,
        Part::Button(_) => Kind::Button,
        Part::Answer(_) => Kind::Answer,
        Part::Tick => Kind::Tick,
        Part::Choice(_) => Kind::Choice,
        Part::Search => Kind::Search,
        Part::Language => Kind::Language,
        Part::Excerpt => Kind::Excerpt,
        Part::List | Part::Choices => Kind::List,
    }
}

/// The numbers of the contract where there is one. The others only have to be different from them.
fn number_of(page: &Page, part: Part) -> u16 {
    let of_link = |text: Option<&Text>| {
        text.and_then(|text| text.link.as_ref())
            .map_or(0, |link| link.0)
    };
    let small = |at: usize| at.min(49) as u16;
    match part {
        Part::Headline => id::HEADLINE,
        Part::LineLink(at) => of_link(page.lines.get(at)),
        Part::SmallLink(at) => of_link(page.small.get(at)),
        Part::Answer(at) => page.answers.get(at).map_or(0, |answer| answer.id),
        Part::Button(at) => page.buttons.get(at).map_or(0, |button| button.id),
        Part::Foot(at) => page.foot.get(at).map_or(0, |button| button.id),
        Part::Tick => page.tick.as_ref().map_or(id::TICK, |tick| tick.id),
        Part::Search => id::SEARCH,
        Part::List => id::LIST,
        Part::Language => id::LANGUAGE,
        Part::Line(at) => 100 + small(at),
        Part::Small(at) => 150 + small(at),
        Part::Choice(at) => 200 + small(at),
        Part::ChoiceNote(at) => 250 + small(at),
        Part::Choices => 300,
        Part::Excerpt => 301,
        Part::LanguageName => 302,
    }
}

fn is_enabled(page: &Page, part: Part) -> bool {
    match part {
        Part::Button(at) => page.buttons.get(at).is_none_or(|button| button.enabled),
        Part::Foot(at) => page.foot.get(at).is_none_or(|button| button.enabled),
        _ => true,
    }
}

/// Words without a ground of their own.
pub fn is_words(part: Part) -> bool {
    matches!(
        part,
        Part::Headline | Part::Line(_) | Part::Small(_) | Part::ChoiceNote(_) | Part::LanguageName
    )
}

/// Small grey text: nobody misses anything who does not read it.
pub fn is_quiet(page: &Page, part: Part) -> bool {
    match part {
        Part::Line(at) => page
            .lines
            .get(at)
            .is_some_and(|line| line.tone == Tone::Quiet),
        Part::Small(at) => {
            page.list.is_some()
                || page
                    .small
                    .get(at)
                    .is_some_and(|line| line.tone == Tone::Quiet)
        }
        Part::ChoiceNote(_) => true,
        _ => false,
    }
}

/// A control draws the letter behind an `&` with a line below it and drops the `&`. Two of them are one that is seen.
fn exact(text: &str) -> String {
    text.replace('&', "&&")
}

fn linked(text: &str) -> String {
    format!("<a>{text}</a>")
}

fn read_aloud(page: &Page) -> String {
    let lines = page
        .excerpt
        .iter()
        .map(|line| format!("{}  {}", line.line, line.text));
    lines.collect::<Vec<_>>().join("\r\n")
}

/// A value with its frame for the direction. When there is one already, the flow has put it there: the core makes every such sign of a file visible.
/// (asks/windows.md, 2: the cells of `home` and the lines of `alphabet` do not say it in the same way.)
pub fn framed(text: &str) -> Cow<'_, str> {
    if text.contains('\u{202c}') {
        text.into()
    } else {
        isolated(text).into()
    }
}

/// Inside of a line of the other direction Windows turns the first sign of a value around when it is neither a letter nor a digit: `-0.50` reads 0.50- there.
/// One sign more behind the opening one of the frame holds it in its place (asks/windows.md, 1).
pub fn held(text: &str) -> Cow<'_, str> {
    const SIGNS: [(char, char); 2] = [('\u{202a}', '\u{200e}'), ('\u{202b}', '\u{200f}')];
    let mut held = Cow::from(text);
    for (open, side) in SIGNS {
        if held.contains(open) {
            let (alone, both) = (open.to_string(), format!("{open}{side}"));
            held = held.replace(&both, &alone).replace(&alone, &both).into(); // never twice, when the flow says it by itself one day
        }
    }
    held
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::layout::{Ruler, Scale, lay_out};
    use nomangle_flow::page::NAMES;
    use nomangle_flow::samples;
    use nomangle_flow::world::Lang;

    struct Same;

    impl Ruler for Same {
        fn measure(&self, _: Font, text: &str, _: i32) -> (i32, i32) {
            (text.chars().count() as i32, 10)
        }
    }

    fn all(page: &Page) -> Vec<Wanted> {
        wanted(page, &lay_out(page, &Same, Scale(96), None))
    }

    #[test]
    fn a_value_looks_the_same_in_every_control() {
        let page = samples::hard(Lang::En);
        let answers: Vec<String> = all(&page)
            .into_iter()
            .filter(|one| one.kind == Kind::Answer)
            .map(|one| one.text)
            .collect();
        assert!(answers[0].contains("R&&D <a>x</a> {n}"), "{answers:?}");
        assert!(answers[1].contains("&&&&5% \"a\\nb\""), "{answers:?}");
        let old = all(&page)
            .into_iter()
            .find(|one| one.kind == Kind::Label && one.text.contains("<a>x</a>"));
        assert!(old.is_some_and(|label| label.text.contains("R&D <a>x</a> {n}"))); // a label is told to leave every sign as it is
    }

    #[test]
    fn the_letters_for_alt_stay_where_the_flow_has_put_them() {
        let mut page = samples::page("changed-3", Lang::En).expect("a page");
        page.buttons[1].text = "Not &now".into();
        page.foot = vec![nomangle_flow::page::Button {
            id: id::LICENCES,
            text: "&Licences".into(),
            enabled: true,
        }];
        let texts: Vec<String> = all(&page).into_iter().map(|one| one.text).collect();
        assert!(
            texts.contains(&"Not &now".to_owned())
                && texts.contains(&"<a>&Licences</a>".to_owned()),
            "{texts:?}"
        );
    }

    #[test]
    fn no_page_has_two_controls_with_one_number() {
        for lang in Lang::ALL {
            for name in NAMES {
                let page = samples::page(name, lang).expect("a page");
                let mut numbers: Vec<u16> = all(&page).iter().map(|one| one.number).collect();
                let count = numbers.len();
                numbers.sort_unstable();
                numbers.dedup();
                assert_eq!(
                    (numbers.len(), numbers.contains(&0)),
                    (count, false),
                    "{name}: {numbers:?}"
                );
            }
        }
    }

    #[test]
    fn everything_that_the_scripts_press_is_there() {
        let numbers = |name| {
            all(&samples::page(name, Lang::En).expect("a page"))
                .iter()
                .map(|one| one.number)
                .collect::<Vec<_>>()
        };
        assert!(
            [
                id::MAIN,
                id::HARMLESS,
                id::HEADLINE,
                id::LIST,
                id::COPY,
                id::TICK
            ]
            .iter()
            .all(|id| numbers("changed-3").contains(id))
        );
        assert!(
            [
                id::OPEN,
                id::SAMPLE,
                id::OPEN_WITH,
                id::LANGUAGE,
                id::WHAT_CHANGES
            ]
            .iter()
            .all(|id| numbers("first").contains(id))
        );
        assert!(
            [id::ANSWER, id::ANSWER + 1, id::ANSWER + 2]
                .iter()
                .all(|id| numbers("ask").contains(id))
        );
        assert!(
            [id::UNDO, id::SHOW_IN_FOLDER, id::MINIMISE]
                .iter()
                .all(|id| numbers("written").contains(id))
        );
        assert!(numbers("changed-300").contains(&id::SEARCH));
    }

    #[test]
    fn only_the_grey_button_cannot_be_pressed() {
        for name in NAMES {
            let page = samples::page(name, Lang::En).expect("a page");
            let grey: Vec<u16> = all(&page)
                .iter()
                .filter(|one| !one.enabled)
                .map(|one| one.number)
                .collect();
            assert_eq!(
                grey,
                if name == "back" {
                    vec![id::MAIN]
                } else {
                    vec![]
                },
                "{name}"
            );
        }
    }

    #[test]
    fn a_value_gets_one_frame_and_no_second_one() {
        assert_eq!(framed("14-5"), "\u{202a}14-5\u{202c}");
        assert_eq!(framed(&framed("14-5")), "\u{202a}14-5\u{202c}");
        assert_eq!(framed("a\u{202e}b"), "\u{202a}a<U+202E>b\u{202c}");
    }

    #[test]
    fn a_value_that_begins_with_a_sign_is_held_in_its_place() {
        assert_eq!(
            held("من \u{202a}-0.50\u{202c} إلى \u{202a}+5%\u{202c}"),
            "من \u{202a}\u{200e}-0.50\u{202c} إلى \u{202a}\u{200e}+5%\u{202c}"
        );
        assert_eq!(
            held("From \u{202b}(قهوة)\u{202c}"),
            "From \u{202b}\u{200f}(قهوة)\u{202c}"
        );
        let once = held("\u{202a}+5%\u{202c}").into_owned();
        assert_eq!(held(&once), once);
        assert_eq!(held("+5%"), "+5%");
    }
}
