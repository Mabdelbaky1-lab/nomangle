//! Shows every window with invented data, for the test that takes their pictures (`tests/windows/pictures.py`). It is not in the download.
//!
//! ```text
//! nomangle-pictures --list                                             the names of all windows
//! nomangle-pictures --check                                            does every text fit, in both languages and at every scale?
//! nomangle-pictures changed-3 --lang ar --theme dark --scale 150       shows one window until it is closed
//! nomangle-pictures changed-3 --lang ar --plain                        the same page in the plain window. Its colours and its size come from Windows
//! ```

#[cfg(not(windows))]
fn main() {
    eprintln!("The windows can only be drawn on Windows.");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    match on_windows::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
mod on_windows {
    use std::cell::OnceCell;
    use std::error::Error;
    use std::rc::{Rc, Weak};

    use lexopt::prelude::*;
    use nomangle_app::kit::face::{Face, Said};
    use nomangle_app::kit::layout::{Scale, lay_out, problems};
    use nomangle_app::kit::look::Look;
    use nomangle_app::kit::plain::Plain;
    use nomangle_app::kit::theme::Theme;
    use nomangle_app::kit::window::{self, Fixed, Window};
    use nomangle_flow::page::{Cell, NAMES, Page};
    use nomangle_flow::samples;
    use nomangle_flow::session::Event;
    use nomangle_flow::world::Lang;

    type Answer = Result<(), Box<dyn Error>>;

    /// The question, and the list of files, with values that Windows would like to understand.
    const HARD: [&str; 2] = ["hard", "hard-list"];
    const PERCENTS: [i32; 4] = [100, 125, 150, 200];

    pub fn run() -> Answer {
        let mut given = lexopt::Parser::from_env();
        let (mut name, mut lang, mut is_plain) = (None, Lang::En, false);
        let mut fixed = Fixed {
            theme: Some(Theme::Light),
            scale: Some(Scale(96)),
        };
        while let Some(word) = given.next()? {
            match word {
                Long("list") => return list(),
                Long("check") => return check(),
                Long("lang") => lang = given.value()?.parse_with(lang_of)?,
                Long("theme") => fixed.theme = Some(given.value()?.parse_with(theme_of)?),
                Long("scale") => fixed.scale = Some(scale_of(given.value()?.parse()?)),
                Long("plain") => is_plain = true,
                Value(word) if name.is_none() => name = Some(word.string()?),
                other => return Err(other.unexpected().into()),
            }
        }
        let name = name.ok_or("Which window? --list says their names.")?;
        let page = page_of(&name, lang).ok_or("There is no window with this name.")?;
        match is_plain {
            true => show_in_the_plain_window(page, lang),
            false => show(page, lang, fixed),
        }
    }

    fn lang_of(word: &str) -> Result<Lang, &'static str> {
        match word {
            "en" => Ok(Lang::En),
            "ar" => Ok(Lang::Ar),
            _ => Err("en or ar"),
        }
    }

    fn theme_of(word: &str) -> Result<Theme, &'static str> {
        match word {
            "light" => Ok(Theme::Light),
            "dark" => Ok(Theme::Dark),
            "contrast" => Ok(Theme::Contrast),
            _ => Err("light, dark or contrast"),
        }
    }

    fn scale_of(percent: i32) -> Scale {
        Scale(percent * 96 / 100)
    }

    fn page_of(name: &str, lang: Lang) -> Option<Page> {
        match name {
            "hard" => Some(samples::hard(lang)),
            "hard-list" => samples::page("home", lang).map(with_hard_names),
            _ => samples::page(name, lang).or_else(|| samples::more(name, lang)),
        }
    }

    /// Windows allows all of them.
    fn with_hard_names(mut home: Page) -> Page {
        let names = ["R&D.csv", "&&5% a.csv", "{n} (2).csv", "قهوة & شاي.csv"];
        home.headline = names[0].into();
        home.title = names[0].into();
        for (row, name) in home
            .list
            .iter_mut()
            .flat_map(|list| &mut list.rows)
            .zip(names)
        {
            if let Some(cell) = row.cells.first_mut() {
                *cell = Cell::value(name);
            }
        }
        home
    }

    fn list() -> Answer {
        all_names().for_each(|name| println!("{name}"));
        Ok(())
    }

    fn all_names() -> impl Iterator<Item = &'static str> {
        NAMES.into_iter().chain(samples::MORE).chain(HARD)
    }

    /// With the fonts of this Windows, and without showing anything.
    fn check() -> Answer {
        let (mut looked, mut found) = (0, 0);
        for scale in PERCENTS.map(scale_of) {
            let look = Look::new(Theme::Light, scale)?;
            for (name, lang) in all_names().flat_map(|name| Lang::ALL.map(|lang| (name, lang))) {
                let page = page_of(name, lang).ok_or("a name without a window")?;
                let layout = lay_out(&page, &look.ruler, scale, None);
                looked += 1;
                for problem in problems(&page, &layout, &look.ruler, scale) {
                    found += 1;
                    println!(
                        "{name}, {}, {} percent: {problem}",
                        lang.name(),
                        scale.0 * 100 / 96
                    );
                }
            }
        }
        println!("{looked} windows looked at, {found} texts that do not fit");
        if found == 0 {
            Ok(())
        } else {
            Err("Somebody could not read everything.".into())
        }
    }

    fn show(page: Page, lang: Lang, fixed: Fixed) -> Answer {
        let closed = Said::Event(Event::Press(page.turn, page.close));
        let window = Window::open(lang, fixed, move |said| {
            if said == closed {
                window::quit();
            }
        })?;
        window.show(page.into())?;
        window.run();
        window.close();
        Ok(())
    }

    fn show_in_the_plain_window(page: Page, lang: Lang) -> Answer {
        let closed = Said::Event(Event::Press(page.turn, page.close));
        let known: Rc<OnceCell<Weak<Plain>>> = Rc::default();
        let itself = known.clone();
        let window = Plain::new(lang, move |said| {
            if said == closed
                && let Some(window) = known.get().and_then(Weak::upgrade)
            {
                window.close();
            }
        });
        let _ = itself.set(Rc::downgrade(&window)); // it is empty until here
        window.show(page.into())?;
        Ok(window.run()?)
    }
}
