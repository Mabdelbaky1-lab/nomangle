//! A page as the plain window can show it: a headline, a text, round choices, one box to tick, and buttons one below the other. Everything that can be read or
//! pressed on the page is here too. A link is a button of its own, because Windows would take a `<a` in the name of a file for a link as well.

use nomangle_flow::page::{Cell, Excerpt, List, Page, Row, RowKind, Text, Tick, Tone};
use nomangle_flow::texts::{Words, isolated};
use nomangle_flow::world::Lang;

/// So many lines of a list fit above the buttons on a small screen.
const LINES: usize = 12;
/// Between two values of a line.
const BAR: &str = "  |  ";
const WARNING: char = '\u{26a0}';

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sheet {
    pub text: String,
    pub small: String,
    /// As the text of a [`Push`], because Windows makes buttons of them too.
    pub choices: Vec<String>,
    /// `None`: none of the ones that can be seen here.
    pub chosen: Option<usize>,
    pub tick: Option<(String, bool)>,
    pub buttons: Vec<Push>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Push {
    pub does: Does,
    /// With & before the letter for Alt. A line break begins the small text below it.
    pub text: String,
    pub enabled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    /// The same as the control with this number in our own window.
    Press(u16),
    Speak(Lang),
    /// The list is longer than this box, so it is shown in parts: the part that begins with this row.
    GoTo(usize),
    Minimise,
}

impl Sheet {
    /// `from`: the first row of the list that can be seen.
    pub fn of(page: &Page, lang: Lang, from: usize) -> Sheet {
        let rows = page.list.iter().flat_map(|list| &list.rows);
        let part: Vec<&Row> = rows.skip(from).take(LINES).collect();
        let selected = page.list.as_ref().and_then(|list| list.selected);
        let is_a_choice = selected.is_some() && part.iter().all(|row| row.kind != RowKind::Group);
        let titles = page.list.iter().map(titles_of);
        let rows = part.into_iter().map(line_of);
        let (table, choices, chosen): (Vec<String>, Vec<String>, _) = if is_a_choice {
            let chosen = selected.and_then(|row| row.checked_sub(from));
            let choices = rows.map(|line| as_it_is(&line));
            (titles.collect(), choices.collect(), chosen)
        } else {
            let choices = page.choices.iter();
            let choices = choices.map(|one| as_it_is(&below(&one.text, &one.note, "  ")));
            (
                titles.chain(rows).collect(),
                choices.collect(),
                Some(page.chosen),
            )
        };
        let help = page.tick.iter().map(|tick| tick.help.clone());
        Sheet {
            text: text_of(page, lang, table),
            small: in_lines(page.small.iter().map(sentence).chain(help), "\n"),
            chosen: chosen.filter(|chosen| *chosen < choices.len()),
            choices,
            tick: page
                .tick
                .as_ref()
                .map(|Tick { text, on, .. }| (text.clone(), *on)),
            buttons: buttons(page, Words(lang), from),
        }
    }
}

/// The sentences and the list. The lines of the file stand above the last sentence, as in our own window.
fn text_of(page: &Page, lang: Lang, table: Vec<String>) -> String {
    let (last, above) = match page.lines.split_last() {
        Some((last, above)) if !page.excerpt.is_empty() => (Some(last), above),
        _ => (None, page.lines.as_slice()),
    };
    let excerpt = page.excerpt.iter().map(|line| excerpt(line, lang));
    let parts = [
        in_lines(above.iter().map(sentence), "\n"),
        in_lines(excerpt, "\n"),
        last.map(sentence).unwrap_or_default(),
        in_lines(table, "\n"),
    ];
    in_lines(parts, "\n\n")
}

fn buttons(page: &Page, words: Words, from: usize) -> Vec<Push> {
    let push = |does, text: String| Push {
        does,
        text,
        enabled: true,
    };
    let answers = page.answers.iter().map(|answer| {
        let text = below(&answer.text, &answer.note, "\n");
        push(Does::Press(answer.id), as_it_is(&text))
    });
    let sentences = page.lines.iter().chain(&page.small);
    let links = sentences.filter_map(|line| {
        let (id, text) = link_of(line)?;
        Some(push(Does::Press(id), as_it_is(text)))
    });
    let mut all: Vec<Push> = parts_of_the_list(page, from).collect();
    all.extend(answers);
    for button in page.buttons.iter().chain(&page.foot) {
        all.push(Push {
            does: Does::Press(button.id),
            text: button.text.clone(),
            enabled: button.enabled,
        });
    }
    all.extend(links);
    if let Some((_, now)) = &page.language {
        let others = Lang::ALL.into_iter().filter(|lang| lang != now);
        all.extend(others.map(|lang| push(Does::Speak(lang), lang.name().into())));
    }
    if all.is_empty() {
        all.push(push(Does::Minimise, words.t("b.hide", &[]))); // Windows would put an "OK" there, and nobody knows what that does
    }
    all
}

/// `1–12 / 300` for the part before this one and for the one behind it.
fn parts_of_the_list(page: &Page, from: usize) -> impl Iterator<Item = Push> {
    let count = page.list.as_ref().map_or(0, |list| list.rows.len());
    let before = (from > 0).then(|| from.saturating_sub(LINES));
    let behind = Some(from + LINES).filter(|next| *next < count);
    before.into_iter().chain(behind).map(move |first| {
        let last = (first + LINES).min(count);
        Push {
            does: Does::GoTo(first),
            text: isolated(&format!("{}\u{2013}{last} / {count}", first + 1)),
            enabled: true,
        }
    })
}

fn link_of(line: &Text) -> Option<(u16, &str)> {
    let (id, place) = line.link.clone()?;
    Some((id, line.text.get(place)?))
}

/// The words of a link stand on its button. Only a sentence that goes on behind them keeps them too.
fn sentence(line: &Text) -> String {
    let link = line.link.as_ref().map(|(_, place)| place);
    let words = link
        .filter(|place| place.end == line.text.len())
        .and_then(|place| line.text.get(..place.start))
        .map_or(&*line.text, str::trim_end);
    match line.tone {
        Tone::Warning if !words.is_empty() => format!("{WARNING} {words}"),
        _ => words.into(),
    }
}

/// One below the other, without the empty ones.
fn in_lines(texts: impl IntoIterator<Item = String>, end: &str) -> String {
    let texts = texts.into_iter().filter(|text| !text.is_empty());
    texts.collect::<Vec<_>>().join(end)
}

fn titles_of(list: &List) -> String {
    let titles: Vec<&str> = list.columns.iter().map(|column| &*column.title).collect();
    titles.join(BAR)
}

fn line_of(row: &Row) -> String {
    let last = row.cells.iter().rposition(|cell| !cell.text.is_empty());
    let cells = row.cells.iter().take(last.map_or(0, |last| last + 1));
    let cells: Vec<String> = cells.map(shown).collect();
    let line = cells.join(BAR);
    match row.kind {
        RowKind::Group => format!("\n{line}"),
        RowKind::Unclear => format!("{WARNING} {line}"),
        RowKind::Look | RowKind::Plain | RowKind::Summary => line,
    }
}

fn shown(cell: &Cell) -> String {
    match cell.ours {
        true => cell.text.clone(),
        false => isolated(&cell.text),
    }
}

/// The line, and the wrong part of it once more: there are no colours here.
fn excerpt(line: &Excerpt, lang: Lang) -> String {
    let arrow = match lang {
        Lang::En => '\u{2192}',
        Lang::Ar => '\u{2190}',
    };
    let mark = line.mark.clone().and_then(|place| line.text.get(place));
    let mark = mark.map(|wrong| format!("  {arrow}  {}", isolated(wrong)));
    let (number, text) = (isolated(&line.line.to_string()), isolated(&line.text));
    format!("{number}  {text}{}", mark.unwrap_or_default())
}

fn below(text: &str, note: &str, between: &str) -> String {
    match note.is_empty() {
        true => text.into(),
        false => format!("{text}{between}{note}"),
    }
}

/// Two of them are one on a button. A single one would be the sign for the Alt key.
fn as_it_is(text: &str) -> String {
    text.replace('&', "&&")
}

#[cfg(test)]
mod tests {
    use nomangle_flow::page::{Answer, NAMES};
    use nomangle_flow::{pages, samples};

    use super::*;

    fn all_pages() -> impl Iterator<Item = (Page, Lang)> {
        Lang::ALL.into_iter().flat_map(|lang| {
            let words = Words(lang);
            let drawn = NAMES.map(|name| samples::page(name, lang).unwrap());
            let others = [
                samples::hard(lang),
                pages::opening(words, "list.csv", true),
                pages::comparing(words, "list.csv"),
            ];
            drawn
                .into_iter()
                .chain(others)
                .map(move |page| (page, lang))
        })
    }

    /// Before its link, in it, and behind it.
    fn words_of(line: &Text) -> [&str; 3] {
        let link = line.link.clone().map_or(0..0, |(_, place)| place);
        let (before, behind) = (&line.text[..link.start], &line.text[link.end..]);
        [before.trim_end(), &line.text[link], behind]
    }

    /// Everything that can be read in the box, in all parts of its list.
    fn read(page: &Page, lang: Lang) -> String {
        let count = page.list.as_ref().map_or(1, |list| list.rows.len().max(1));
        let parts = (0..count).step_by(LINES);
        let parts = parts.map(|from| {
            let sheet = Sheet::of(page, lang, from);
            let buttons: Vec<String> = (sheet.buttons.iter())
                .map(|button| button.text.replace("&&", "&"))
                .collect();
            let choices = sheet.choices.join("\n").replace("&&", "&");
            let tick = sheet.tick.map(|(text, _)| text).unwrap_or_default();
            [sheet.text, sheet.small, choices, tick, buttons.join("\n")].join("\n")
        });
        parts.collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn nothing_that_can_be_read_on_a_page_is_lost() {
        for (page, lang) in all_pages() {
            let read = read(&page, lang);
            let mut wanted: Vec<&str> = Vec::new();
            wanted.extend(page.lines.iter().chain(&page.small).flat_map(words_of));
            wanted.extend(page.excerpt.iter().map(|line| &*line.text));
            wanted.extend(page.choices.iter().flat_map(|one| [&*one.text, &one.note]));
            wanted.extend(page.answers.iter().flat_map(|one| [&*one.text, &one.note]));
            wanted.extend((page.buttons.iter().chain(&page.foot)).map(|button| &*button.text));
            wanted.extend(page.tick.iter().flat_map(|tick| [&*tick.text, &tick.help]));
            let rows = page.list.iter().flat_map(|list| &list.rows);
            wanted.extend(rows.flat_map(|row| &row.cells).map(|cell| &*cell.text));
            for text in wanted {
                assert!(read.contains(text), "{} {lang:?}: {text}", page.name);
            }
        }
    }

    #[test]
    fn a_link_stands_there_only_once() {
        for (page, lang) in all_pages() {
            let sheet = Sheet::of(&page, lang, 0);
            let buttons = sheet.buttons.iter().map(|button| button.text.as_str());
            let all: Vec<&str> = [&*sheet.text, &sheet.small]
                .into_iter()
                .chain(buttons)
                .collect();
            for line in page.lines.iter().chain(&page.small) {
                let [_, link, _] = words_of(line);
                if !link.is_empty() {
                    let count = all.join("\n").matches(link).count();
                    assert_eq!(count, 1, "{} {lang:?}: {link}", page.name);
                }
            }
        }
        let mut page = pages::comparing(Words(Lang::En), "list.csv");
        let (text, link) = ("Read this first.".to_string(), Some((40, 5..9)));
        page.small = vec![Text {
            text,
            link,
            ..Text::default()
        }];
        let small = Sheet::of(&page, Lang::En, 0).small;
        assert_eq!(small, "Read this first.", "nobody reads half a sentence");
    }

    /// The part of the text below the last empty line.
    fn table(sheet: &Sheet) -> Vec<&str> {
        let table = sheet.text.rsplit("\n\n").next().unwrap();
        table.lines().collect()
    }

    #[test]
    fn an_empty_line_parts_the_sentences_from_what_stands_below_them() {
        for (name, count) in [("changed-3", 4), ("home", 1)] {
            for lang in Lang::ALL {
                let page = samples::page(name, lang).unwrap();
                let sheet = Sheet::of(&page, lang, 0);
                assert_eq!(
                    table(&sheet).len(),
                    count,
                    "{name} {lang:?}: {}",
                    sheet.text
                );
            }
        }
        for (page, lang) in all_pages() {
            let text = Sheet::of(&page, lang, 0).text;
            assert!(
                !text.contains("\n\n\n") && !text.starts_with('\n'),
                "{text}"
            );
        }
    }

    #[test]
    fn the_lines_of_the_file_stand_above_the_last_sentence() {
        for lang in Lang::ALL {
            let page = samples::page("cannot-quote", lang).unwrap();
            let text = Sheet::of(&page, lang, 0).text;
            let parts: Vec<&str> = text.split("\n\n").collect();
            let last = page.lines.last().map(|line| line.text.as_str());
            assert_eq!((parts.len(), parts.last().copied()), (3, last), "{text}");
            assert!(parts[1].contains(&page.excerpt[0].text), "{text}");
        }
    }

    #[test]
    fn a_sentence_that_warns_has_its_sign() {
        let mut page = samples::page("same", Lang::En).unwrap();
        page.lines[0].tone = Tone::Warning;
        let text = Sheet::of(&page, Lang::En, 0).text;
        assert_eq!(text, format!("\u{26a0} {}", page.lines[0].text));
    }

    /// Without them nobody knows which of two values is the new one.
    #[test]
    fn the_titles_stand_above_every_part_of_a_list() {
        let mut page = samples::page("changed-3", Lang::En).unwrap();
        let list = page.list.as_mut().unwrap();
        list.rows = list.rows.iter().cloned().cycle().take(30).collect();
        for from in [0, 12, 24] {
            let sheet = Sheet::of(&page, Lang::En, from);
            let titles = "Row  |  Name  |  Column  |  In the file  |  New";
            assert_eq!(table(&sheet).first(), Some(&titles));
        }
        let home = samples::page("home", Lang::Ar).unwrap();
        let sheet = Sheet::of(&home, Lang::Ar, 0);
        let titles = table(&sheet)[0].split(BAR);
        let columns = &home.list.as_ref().unwrap().columns;
        assert!(titles.eq(columns.iter().map(|column| &*column.title)));
    }

    #[test]
    fn everything_that_can_be_pressed_on_a_page_can_be_pressed_here() {
        for (page, lang) in all_pages() {
            let sheet = Sheet::of(&page, lang, 0);
            let mut wanted: Vec<(u16, bool)> =
                page.answers.iter().map(|one| (one.id, true)).collect();
            let buttons = page.buttons.iter().chain(&page.foot);
            wanted.extend(buttons.map(|button| (button.id, button.enabled)));
            let links = page.lines.iter().chain(&page.small);
            wanted.extend(links.filter_map(|line| line.link.as_ref().map(|link| (link.0, true))));
            let mut found: Vec<(u16, bool)> = (sheet.buttons.iter())
                .filter_map(|button| match button.does {
                    Does::Press(id) => Some((id, button.enabled)),
                    _ => None,
                })
                .collect();
            wanted.sort_unstable();
            found.sort_unstable();
            assert_eq!(found, wanted, "{} {lang:?}", page.name);
            let speaks = sheet.buttons.iter().map(|button| button.does);
            let speaks: Vec<Does> = speaks
                .filter(|does| matches!(does, Does::Speak(_)))
                .collect();
            let others = Lang::ALL.into_iter().filter(|other| *other != lang);
            let others: Vec<Does> = match page.language {
                Some(_) => others.map(Does::Speak).collect(),
                None => vec![],
            };
            assert_eq!(speaks, others, "{} {lang:?}", page.name);
        }
    }

    #[test]
    fn a_long_list_comes_in_parts() {
        let mut page = samples::page("changed-3", Lang::En).unwrap();
        let list = page.list.as_mut().unwrap();
        list.rows = list.rows.iter().cloned().cycle().take(30).collect();
        let parts = |from: usize| -> Vec<Push> {
            let mut buttons = Sheet::of(&page, Lang::En, from).buttons;
            buttons.retain(|button| matches!(button.does, Does::GoTo(_)));
            buttons
        };
        let does = |parts: Vec<Push>| -> Vec<Does> { parts.iter().map(|part| part.does).collect() };
        assert_eq!(does(parts(0)), [Does::GoTo(12)]);
        assert_eq!(does(parts(12)), [Does::GoTo(0), Does::GoTo(24)]);
        assert_eq!(does(parts(24)), [Does::GoTo(12)]);
        assert!(parts(0)[0].text.contains("13\u{2013}24 / 30"));
        assert!(parts(12)[1].text.contains("25\u{2013}30 / 30"));
        let lines = |from| table(&Sheet::of(&page, Lang::En, from)).len() - 1; // the titles
        assert_eq!((lines(0), lines(24)), (12, 6));
        page.list.as_mut().unwrap().rows.truncate(24);
        assert_eq!(
            does(parts_of_the_list(&page, 12).collect()),
            [Does::GoTo(0)]
        );
    }

    #[test]
    fn the_file_in_the_list_of_the_first_window_can_be_chosen() {
        let page = samples::page("home", Lang::En).unwrap();
        let rows = &page.list.as_ref().unwrap().rows;
        let sheet = Sheet::of(&page, Lang::En, 0);
        assert_eq!((sheet.choices.len(), sheet.chosen), (rows.len(), Some(0)));
        assert!(!sheet.text.contains(&rows[0].cells[0].text), "only once");
        let alphabet = Sheet::of(&samples::page("alphabet", Lang::En).unwrap(), Lang::En, 0);
        assert_eq!((alphabet.choices.len(), alphabet.chosen), (3, Some(0)));
    }

    #[test]
    fn the_chosen_file_is_marked_only_in_its_part_of_the_list() {
        let mut page = samples::page("home", Lang::En).unwrap();
        let list = page.list.as_mut().unwrap();
        list.rows = list.rows.iter().cloned().cycle().take(30).collect();
        list.selected = Some(14);
        let chosen = |from| Sheet::of(&page, Lang::En, from).chosen;
        assert_eq!([chosen(0), chosen(12), chosen(24)], [None, Some(2), None]);
    }

    #[test]
    fn a_title_in_the_list_cannot_be_chosen() {
        let page = samples::page("unclear", Lang::En).unwrap();
        let list = page.list.as_ref().unwrap();
        assert!(list.selected.is_some() && list.rows[0].kind == RowKind::Group);
        let sheet = Sheet::of(&page, Lang::En, 0);
        assert_eq!((sheet.choices.len(), sheet.chosen), (0, None));
    }

    #[test]
    fn a_line_shows_that_it_is_not_clear_and_where_a_value_ends() {
        let line = |kind| {
            let cells = vec![Cell::value("14-5"), Cell::ours("(empty)")];
            line_of(&Row { kind, cells })
        };
        let usual = format!("{}  |  (empty)", isolated("14-5"));
        assert_eq!(line(RowKind::Plain), usual);
        assert_eq!(line(RowKind::Unclear), format!("\u{26a0} {usual}"));
        assert_ne!(isolated("14-5"), "14-5", "this test cannot fail");
    }

    #[test]
    fn a_line_ends_with_the_last_cell_that_says_something() {
        let cells = ["", "5", "", "14.00", "", ""].map(Cell::ours).into();
        let line = line_of(&Row::new(RowKind::Plain, cells));
        assert_eq!(line, "  |  5  |    |  14.00");
    }

    #[test]
    fn a_value_is_never_a_sign_for_the_keyboard() {
        let mut page = samples::page("ask", Lang::En).unwrap();
        page.answers = vec![Answer {
            id: 30,
            text: "Keep A&B".into(),
            note: "R&D".into(),
        }];
        let sheet = Sheet::of(&page, Lang::En, 0);
        assert_eq!(sheet.buttons[0].text, "Keep A&&B\nR&&D");
        let mut home = samples::page("home", Lang::En).unwrap();
        home.list.as_mut().unwrap().rows[0].cells[0] = Cell::value("R&D.csv");
        let mut alphabet = samples::page("alphabet", Lang::En).unwrap();
        alphabet.choices[0].text = "R&D;007".into();
        for page in [home, alphabet] {
            let choice = &Sheet::of(&page, Lang::En, 0).choices[0];
            assert!(choice.contains("R&&D"), "{choice}"); // a round choice is a button too
        }
    }

    #[test]
    fn a_page_without_a_button_gets_one_that_does_no_harm() {
        let page = pages::comparing(Words(Lang::En), "list.csv");
        let does: Vec<Does> = (Sheet::of(&page, Lang::En, 0).buttons.iter())
            .map(|button| button.does)
            .collect();
        assert_eq!(does, [Does::Minimise]);
    }
}
