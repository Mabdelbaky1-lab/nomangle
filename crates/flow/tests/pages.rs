//! Every window as data, in both languages: complete, without a hole, and possible to use with the keyboard alone.

mod checks;

use nomangle_flow::page::{NAMES, Page};
use nomangle_flow::samples;
use nomangle_flow::world::Lang;

fn all() -> impl Iterator<Item = (String, Page)> {
    NAMES.iter().chain(&samples::MORE).flat_map(|name| {
        Lang::ALL.map(|lang| {
            let page = samples::page(name, lang).or_else(|| samples::more(name, lang));
            let page = page.unwrap_or_else(|| panic!("no page called {name}"));
            assert!(name.starts_with(page.name), "{name}: {}", page.name);
            (format!("{name}, {}", lang.name()), page)
        })
    })
}

#[test]
fn no_sentence_is_empty_or_has_a_hole() {
    all().for_each(|(what, page)| checks::no_sentence_is_empty_or_has_a_hole(&what, &page));
}

#[test]
fn every_value_keeps_its_direction() {
    all().for_each(|(what, page)| checks::every_value_keeps_its_direction(&what, &page));
}

#[test]
fn every_number_stands_once_and_enter_and_escape_have_a_meaning() {
    for (what, page) in all() {
        checks::every_number_stands_once(&what, &page);
        checks::enter_and_escape_have_a_meaning(&what, &page);
        let grey = page.buttons.iter().any(|button| !button.enabled);
        assert_eq!(grey, page.name == "back", "{what}");
    }
}

#[test]
fn no_letter_for_alt_stands_twice_in_one_window() {
    all().for_each(|(what, page)| checks::no_letter_for_alt_stands_twice(&what, &page));
}

#[test]
fn lists_fit_their_columns() {
    all().for_each(|(what, page)| checks::the_list_fits_its_columns(&what, &page));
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
