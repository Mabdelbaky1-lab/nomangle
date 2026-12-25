//! What stands in each control of a page. Windows gives a meaning to an `&` and to an `<a>`; here every text gets the form in which it is seen as it is.

use nomangle_flow::page::{Page, Row, Text, Tone, id};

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
    /// What a screen reader says instead of the text.
    pub heard: Option<String>,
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
        (_, Kind::Link) => linked(&text),
        _ => text,
    };
    Wanted {
        part,
        kind,
        number: number_of(page, part),
        text,
        heard: heard(page, part),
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

/// The words of a part that can hold a value of the person, as the others see them. Windows would leave out an `&`, and the note of an answer.
fn heard(page: &Page, part: Part) -> Option<String> {
    match part {
        Part::Answer(at) => page.answers.get(at).map(|answer| match &*answer.note {
            "" => answer.text.clone(),
            note => format!("{}. {note}", answer.text),
        }),
        Part::Excerpt => Some(read_aloud(page)),
        _ if is_words(part) || matches!(part, Part::Choice(_)) => {
            text_of(page, part).map(|(_, text)| text)
        }
        _ => None,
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

/// Does the person need time to read this? What is ticked, marked or chosen is their own work.
pub fn is_news(old: &Page, new: &Page) -> bool {
    old.name != new.name
        || old.headline != new.headline
        || old.said() != new.said()
        || old.excerpt != new.excerpt
        || old.choices != new.choices
        || old.answers != new.answers
        || buttons_of(old) != buttons_of(new)
        || rows_of(old) != rows_of(new)
}

/// Whether a button can be pressed often follows from the line that is marked. It is news only for the one that writes.
fn buttons_of(page: &Page) -> Vec<(&str, bool)> {
    let buttons = page.buttons.iter();
    let as_read = buttons.map(|one| (&*one.text, one.enabled || one.id != id::MAIN));
    as_read.collect()
}

fn rows_of(page: &Page) -> &[Row] {
    page.list.as_ref().map_or(&[], |list| &list.rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::layout::{Ruler, Scale, lay_out};
    use nomangle_flow::page::{Button, NAMES};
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

    /// A choice is a line of the person's file, and a link can be the name of a file.
    #[test]
    fn a_choice_and_a_link_look_the_same_as_the_value_too() {
        let mut page = samples::page("alphabet", Lang::En).expect("a page");
        page.choices[1].text = "R&D".into();
        page.small = vec![Text {
            text: "R&D.csv".into(),
            link: Some((id::LINK, 0..7)),
            ..Text::default()
        }];
        let of = |part| all(&page).into_iter().find(|one| one.part == part);
        let (choice, link) = (of(Part::Choice(1)), of(Part::SmallLink(0)));
        let seen_and_heard = choice.map(|one| (one.text, one.heard));
        assert_eq!(seen_and_heard, Some(("R&&D".into(), Some("R&D".into()))));
        assert_eq!(link.map(|one| one.text), Some("<a>R&D.csv</a>".into())); // a link is told to leave every sign as it is
    }

    #[test]
    fn an_excerpt_is_heard_as_it_stands_in_the_file() {
        let mut page = samples::page("cannot-quote", Lang::En).expect("a page");
        page.excerpt.truncate(1);
        page.excerpt[0].text = "1041,\"R&D\"".into();
        let excerpt = all(&page).into_iter().find(|one| one.part == Part::Excerpt);
        let heard = excerpt.and_then(|one| one.heard);
        assert_eq!(heard.as_deref(), Some("1041  1041,\"R&D\""));
    }

    #[test]
    fn a_small_line_is_grey_below_a_list_and_as_the_flow_says_elsewhere() {
        let is_grey = |name, tone| {
            let mut page = samples::page(name, Lang::En).expect("a page");
            page.small[0].tone = tone;
            is_quiet(&page, Part::Small(0))
        };
        assert!(is_grey("changed-3", Tone::Plain));
        assert!(is_grey("alphabet", Tone::Quiet));
        assert!(!is_grey("alphabet", Tone::Plain));
    }

    #[test]
    fn whoever_hears_the_window_hears_what_the_others_see() {
        let hard = all(&samples::hard(Lang::En)).into_iter();
        let heard: Vec<String> = hard.filter_map(|one| one.heard).collect();
        let hears = |words: &str| heard.iter().filter(|text| text.contains(words)).count();
        assert_eq!(hears("R&D <a>x</a> {n}"), 2, "{heard:?}"); // the line and its answer
        assert_eq!(hears("&&5% \"a\\nb\""), 2, "{heard:?}");
        assert_eq!(hears("&&&"), 0, "{heard:?}");

        let page = samples::page("first", Lang::En).expect("a page");
        let mut all = all(&page).into_iter();
        let open = all.find(|one| one.number == id::OPEN);
        let heard = open.and_then(|one| one.heard).expect("words");
        let answer = &page.answers[0];
        assert!(heard.starts_with(&answer.text) && heard.ends_with(&answer.note));
        assert!(!answer.note.is_empty(), "this test cannot fail");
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
                id::MENU_ENTRY,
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

    /// Who goes through the files with the arrow keys and presses Enter does not wait for half a second, although the button for the earlier versions goes
    /// on and off on the way.
    #[test]
    fn what_the_person_marks_and_ticks_is_no_news() {
        let home = samples::page("home", Lang::En).expect("a page");
        let mut next = home.clone();
        next.turn += 1;
        next.list.as_mut().unwrap().selected = Some(1);
        next.tick.as_mut().unwrap().on ^= true;
        let undo = |button: &&mut Button| button.id == id::UNDO;
        next.buttons.iter_mut().find(undo).unwrap().enabled ^= true;
        assert!(!is_news(&home, &next));

        let undo = samples::page("undo", Lang::En).expect("a page");
        let chosen = undo.chosen + 1;
        assert!(!is_news(
            &undo,
            &Page {
                chosen,
                ..undo.clone()
            }
        ));
    }

    #[test]
    fn what_can_be_written_now_is_news_and_other_lines_are_too() {
        let grey = samples::page("back", Lang::En).expect("a page");
        let mut ready = grey.clone();
        let main = |button: &&mut Button| button.id == id::MAIN;
        ready.buttons.iter_mut().find(main).unwrap().enabled = true;
        assert!(is_news(&grey, &ready));

        type Change = fn(&mut Page);
        let changed = |name, change: Change| {
            let page = samples::page(name, Lang::En).expect("a page");
            let mut other = page.clone();
            change(&mut other);
            is_news(&page, &other)
        };
        assert!(!changed("changed-3", |page| page.turn += 1));
        let others: [(&str, Change); 8] = [
            ("changed-3", |page| page.name = "changed-300"),
            ("changed-3", |page| page.headline.push('.')),
            ("changed-3", |page| page.buttons[0].text.push('.')),
            ("changed-3", |page| {
                page.list.as_mut().unwrap().rows.pop();
            }),
            ("written", |page| page.lines[0].text.push('.')),
            ("ask", |page| page.answers[1].note.push('.')),
            ("undo", |page| page.choices[2].text.push('.')),
            ("cannot-quote", |page| page.excerpt[0].text.push('.')),
        ];
        for (at, (name, change)) in others.into_iter().enumerate() {
            assert!(changed(name, change), "{at}: {name}");
        }
    }

    /// The list puts one around each value when it draws it. In all other texts they stand already.
    #[test]
    fn no_cell_of_a_list_comes_with_a_frame() {
        for (lang, name) in Lang::ALL
            .into_iter()
            .flat_map(|lang| NAMES.map(|name| (lang, name)))
        {
            let page = samples::page(name, lang).unwrap();
            let rows = page.list.iter().flat_map(|list| &list.rows);
            let framed = rows
                .flat_map(|row| &row.cells)
                .find(|cell| cell.all().contains('\u{202c}') || cell.text.contains('\u{202c}'));
            assert_eq!(framed, None, "{name}, {}", lang.name());
        }
    }
}
