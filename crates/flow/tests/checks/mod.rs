//! What every page must be, whoever has made it: complete, without a hole, and possible to use with the keyboard alone.
#![allow(dead_code)] // every test file uses other parts of it

use std::collections::HashSet;

use nomangle_flow::page::{NAMES, NOT_DRAWN, Page, RowKind, id};

pub fn check(what: &str, page: &Page) {
    let known = NAMES.contains(&page.name) || NOT_DRAWN.contains(&page.name);
    assert!(known, "{what}: no page is called {}", page.name);
    no_sentence_is_empty_or_has_a_hole(what, page);
    every_value_keeps_its_direction(what, page);
    every_number_stands_once(what, page);
    enter_and_escape_have_a_meaning(what, page);
    no_letter_for_alt_stands_twice(what, page);
    the_list_fits_its_columns(what, page);
}

/// The page that stands there while something lasts longer than a second. Nobody can press anything on it, and nothing on it points to a button that is gone.
pub fn check_busy(page: &Page) {
    let what = format!("{}, busy", page.name);
    no_sentence_is_empty_or_has_a_hole(&what, page);
    every_value_keeps_its_direction(&what, page);
    every_number_stands_once(&what, page);
    no_letter_for_alt_stands_twice(&what, page);
    the_list_fits_its_columns(&what, page);

    let mut buttons = page.buttons.iter().chain(&page.foot);
    let something = buttons.find(|button| button.enabled);
    assert_eq!(something, None, "{what}");
    let ids: Vec<u16> = page.buttons.iter().map(|button| button.id).collect();
    assert_eq!(controls(page).len(), ids.len() + page.foot.len(), "{what}");
    assert!(page.main.is_none_or(|main| ids.contains(&main)), "{what}");
    assert_eq!(page.close, id::HARMLESS, "{what}");
}

/// Everything on a page that a person can press, with its number.
fn controls(page: &Page) -> Vec<u16> {
    let buttons = page
        .buttons
        .iter()
        .chain(&page.foot)
        .map(|button| button.id);
    let links = page.lines.iter().chain(&page.small);
    buttons
        .chain(page.answers.iter().map(|answer| answer.id))
        .chain(page.tick.iter().map(|tick| tick.id))
        .chain(links.filter_map(|line| line.link.as_ref().map(|(id, _)| *id)))
        .collect()
}

fn sentences(page: &Page) -> Vec<&str> {
    let lines = page.lines.iter().chain(&page.small);
    let buttons = page.buttons.iter().chain(&page.foot);
    let mut all = vec![page.title.as_str(), page.headline.as_str()];
    all.extend(page.aloud.as_deref());
    all.extend(lines.map(|line| line.text.as_str()));
    all.extend(buttons.map(|button| button.text.as_str()));
    all.extend(page.answers.iter().map(|answer| answer.text.as_str()));
    all.extend(page.choices.iter().map(|choice| choice.text.as_str()));
    all.extend(page.tick.iter().map(|tick| tick.text.as_str()));
    all
}

pub fn no_sentence_is_empty_or_has_a_hole(what: &str, page: &Page) {
    for sentence in sentences(page) {
        assert!(!sentence.trim().is_empty(), "{what}: an empty sentence");
        for sign in ["{", "}", "<a>", "</a>"] {
            assert!(!sentence.contains(sign), "{what}: {sign} in {sentence}");
        }
    }
    for line in page.lines.iter().chain(&page.small) {
        if let Some((_, place)) = &line.link {
            let link = line.text.get(place.clone());
            assert!(
                link.is_some_and(|link| !link.is_empty()),
                "{what}: {line:?}"
            );
        }
    }
}

/// Each frame that is opened is closed in the same sentence. In a list there are none: the window puts them there when it draws.
pub fn every_value_keeps_its_direction(what: &str, page: &Page) {
    let signs = |text: &str| -> Vec<bool> {
        let signs = text.chars().filter_map(|sign| match sign {
            '\u{202a}' | '\u{202b}' => Some(true),
            '\u{202c}' => Some(false),
            _ => None,
        });
        signs.collect()
    };
    for sentence in sentences(page) {
        let mut open = 0;
        for sign in signs(sentence) {
            open += if sign { 1 } else { -1 };
            assert!(open >= 0, "{what}: closed and never opened in {sentence:?}");
        }
        assert_eq!(open, 0, "{what}: opened and never closed in {sentence:?}");
    }
    every_value_keeps_its_place(what, page);
    let rows = page.list.iter().flat_map(|list| &list.rows);
    for cell in rows.flat_map(|row| &row.cells) {
        let whole = cell.whole.as_deref().unwrap_or_default();
        assert!(
            signs(&cell.text).is_empty() && signs(whole).is_empty(),
            "{what}: {cell:?}"
        );
    }
}

/// Behind a value that is not alone stands the sign that keeps the next one from melting into it, and on one page it is always the same sign.
fn every_value_keeps_its_place(what: &str, page: &Page) {
    let mut seen = HashSet::new();
    for sentence in sentences(page) {
        let behind_a_value = sentence.split('\u{202c}').skip(1);
        for sign in behind_a_value.filter_map(|rest| rest.chars().next()) {
            assert!(
                "\u{200e}\u{200f}".contains(sign),
                "{what}: no sign behind a value in {sentence:?}"
            );
            seen.insert(sign);
        }
    }
    assert!(seen.len() < 2, "{what}: values in two directions");
}

pub fn every_number_stands_once(what: &str, page: &Page) {
    let controls = controls(page);
    let once: HashSet<&u16> = controls.iter().collect();
    assert_eq!(once.len(), controls.len(), "{what}: {controls:?}");
}

/// Only while Excel has the file and nothing is to be shown there is no button at all. And where nothing is suggested, Enter must not choose an answer.
pub fn enter_and_escape_have_a_meaning(what: &str, page: &Page) {
    assert_eq!(page.close, id::HARMLESS, "{what}");
    let ids: Vec<u16> = page.buttons.iter().map(|button| button.id).collect();
    match (page.main, page.name) {
        (Some(main), _) => assert!(controls(page).contains(&main), "{what}: nothing has {main}"),
        (None, "ask") => assert_eq!(ids, [id::HARMLESS], "{what}"),
        (None, name) => {
            let is_silent = ["waiting", "opening", "comparing"].contains(&name);
            assert!(is_silent && ids.is_empty(), "{what}: Enter does nothing");
        }
    }
}

pub fn no_letter_for_alt_stands_twice(what: &str, page: &Page) {
    let ticks = page.tick.iter().map(|tick| &tick.text);
    let mut seen = HashSet::new();
    for text in page.buttons.iter().map(|button| &button.text).chain(ticks) {
        let after = text.split('&').nth(1).and_then(|rest| rest.chars().next());
        if let Some(letter) = after {
            let new = seen.insert(letter.to_lowercase().to_string());
            assert!(new, "{what}: Alt+{letter} twice, in {text}");
        }
    }
}

pub fn the_list_fits_its_columns(what: &str, page: &Page) {
    if !page.choices.is_empty() {
        assert!(page.chosen < page.choices.len(), "{what}");
    }
    let Some(list) = &page.list else { return };
    let shares: u16 = list.columns.iter().map(|column| column.share).sum();
    assert_eq!(shares, 100, "{what}");
    for row in &list.rows {
        let cells = if row.kind == RowKind::Group {
            1
        } else {
            list.columns.len()
        };
        assert_eq!(row.cells.len(), cells, "{what}: {row:?}");
    }
    assert!(
        list.selected.is_none_or(|at| at < list.rows.len()),
        "{what}"
    );
}
