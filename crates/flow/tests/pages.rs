//! Every window as data, in both languages: complete, without a hole, and possible to use with the keyboard alone.

use std::collections::HashSet;

use nomangle_flow::page::{NAMES, Page, RowKind, id};
use nomangle_flow::samples;
use nomangle_flow::world::Lang;

fn all() -> impl Iterator<Item = (String, Lang, Page)> {
    NAMES.iter().flat_map(|name| {
        Lang::ALL.map(|lang| {
            let page = samples::page(name, lang).unwrap_or_else(|| panic!("no page called {name}"));
            assert_eq!(page.name, *name);
            (format!("{name}, {}", lang.name()), lang, page)
        })
    })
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
    all.extend(lines.map(|line| line.text.as_str()));
    all.extend(buttons.map(|button| button.text.as_str()));
    all.extend(page.answers.iter().map(|answer| answer.text.as_str()));
    all.extend(page.choices.iter().map(|choice| choice.text.as_str()));
    all.extend(page.tick.iter().map(|tick| tick.text.as_str()));
    all
}

#[test]
fn no_sentence_is_empty_or_has_a_hole() {
    for (what, _, page) in all() {
        for sentence in sentences(&page) {
            assert!(!sentence.trim().is_empty(), "{what}: an empty sentence");
            for sign in ["{", "}", "<a>", "</a>"] {
                assert!(!sentence.contains(sign), "{what}: {sign} in {sentence}");
            }
        }
    }
}

#[test]
fn every_number_stands_once_and_enter_and_escape_have_a_meaning() {
    for (what, _, page) in all() {
        let controls = controls(&page);
        let once: HashSet<&u16> = controls.iter().collect();
        assert_eq!(once.len(), controls.len(), "{what}: {controls:?}");
        assert_eq!(page.close, id::HARMLESS, "{what}");
        match page.main {
            Some(main) => assert!(controls.contains(&main), "{what}: nothing has {main}"),
            None => assert_eq!(page.name, "waiting", "{what}: Enter does nothing"),
        }
        let grey = page.buttons.iter().any(|button| !button.enabled);
        assert_eq!(grey, page.name == "back", "{what}");
    }
}

#[test]
fn no_letter_for_alt_stands_twice_in_one_window() {
    for (what, _, page) in all() {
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
}

#[test]
fn lists_fit_their_columns() {
    for (what, _, page) in all() {
        let Some(list) = &page.list else { continue };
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
}

#[test]
fn a_value_is_never_taken_for_a_link_or_a_place() {
    for lang in Lang::ALL {
        let page = samples::hard(lang);
        assert!(page.lines.iter().all(|line| line.link.is_none()));
        assert!(page.lines[1].text.contains("R&D <a>x</a> {n}"));
        assert!(page.answers[0].text.contains("R&D <a>x</a> {n}"));
    }
}
