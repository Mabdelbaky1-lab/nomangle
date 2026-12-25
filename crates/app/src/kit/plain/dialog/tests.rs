//! The box of a real Windows. What goes from the session to it and back is tested in `run/desk/tests.rs`.

use std::cell::OnceCell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::PathBuf;
use std::rc::Weak;

use nomangle_flow::page::NAMES;
use nomangle_flow::samples;

use super::*;
use crate::kit::order::two_melt_into_one;
use crate::kit::win32::outer_style_of;
use crate::testing::{Screen, dropping};

type Step = Box<dyn Fn(&Plain)>;

/// What stood there before a step.
struct Seen {
    handle: HWND,
    since: Instant,
    sheet: Option<Sheet>,
}

/// How a box has ended, what the person did in it, and what stood there meanwhile.
struct Story {
    end: Result<()>,
    said: Vec<Event>,
    dropped: Vec<PathBuf>,
    seen: Vec<Seen>,
}

/// One step after the other, each as soon as the page before it stands there. After the last one the box is closed, and after one that falls too: Windows
/// calls the steps, and a panic that meets Windows on its way would end all the other tests as well.
fn plays(steps: Vec<Step>) -> Story {
    let _screen = Screen::mine(60);
    let itself: Rc<OnceCell<Weak<Plain>>> = Rc::default();
    let said: Rc<RefCell<Vec<Event>>> = Rc::default();
    let files: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let seen: Rc<RefCell<Vec<Seen>>> = Rc::default();
    let fallen: Rc<RefCell<Option<_>>> = Rc::default();
    let steps = RefCell::new(VecDeque::from(steps));
    let (known, hears, sees) = (itself.clone(), said.clone(), seen.clone());
    let (falls, takes) = (fallen.clone(), files.clone());
    let out = move |news| match news {
        Said::Event(event) => hears.borrow_mut().push(event),
        Said::Dropped(files) => takes.borrow_mut().extend(files),
        Said::Called => {
            let plain = known.get().and_then(Weak::upgrade);
            let Some(plain) = plain.filter(|plain| plain.is_ready()) else {
                return;
            };
            sees.borrow_mut().push(Seen {
                handle: plain.handle.get(),
                since: plain.shown_at.get(),
                sheet: (plain.shown.borrow().as_ref()).map(|shown| shown.sheet.clone()),
            });
            let next = steps.borrow_mut().pop_front();
            if let Some(step) = next {
                match catch_unwind(AssertUnwindSafe(|| step(&plain))) {
                    Ok(()) => return,
                    Err(mistake) => falls.replace(Some(mistake)),
                };
            }
            plain.close();
        }
        Said::Summoned => {}
    };
    let plain = Plain::new(Lang::En, out);
    itself.set(Rc::downgrade(&plain)).unwrap();
    let end = plain.run();
    if let Some(mistake) = fallen.take() {
        resume_unwind(mistake);
    }
    Story {
        end,
        said: said.take(),
        dropped: files.take(),
        seen: seen.take(),
    }
}

fn shows(page: &Page) -> Step {
    let page = Rc::new(page.clone());
    Box::new(move |plain| plain.show(page.clone()).unwrap())
}

fn presses(does: Does) -> Step {
    Box::new(move |plain| {
        let find = |shown: &Shown| shown.numbers(|push| push.does == does)[0];
        let number = plain.shown.borrow().as_deref().map(find).unwrap();
        send(
            plain.handle(),
            TDM_CLICK_BUTTON.0 as u32,
            number.cast_unsigned() as usize,
            0,
        );
    })
}

/// Windows draws the box to tick by itself: there is no window to click on.
fn ticks(on: bool) -> Step {
    Box::new(move |plain| {
        let click = TDM_CLICK_VERIFICATION.0 as u32;
        send(plain.handle(), click, on.into(), 0);
    })
}

fn sample(name: &str) -> Page {
    samples::page(name, Lang::En).unwrap()
}

#[test]
fn a_long_list_goes_on_in_the_same_box() {
    let mut page = sample("changed-3");
    let list = page.list.as_mut().unwrap();
    list.rows = list.rows.iter().cloned().cycle().take(30).collect();
    let story = plays(vec![
        shows(&page),
        presses(Does::GoTo(12)),
        presses(Does::GoTo(24)),
        presses(Does::Press(id::HARMLESS)),
    ]);
    story.end.unwrap();
    assert_eq!(story.said, [Event::Press(page.turn, id::HARMLESS)]);
    let boxes = &story.seen[1..];
    for (seen, from) in boxes.iter().zip([0, 12, 24]) {
        assert_eq!(seen.sheet, Some(Sheet::of(&page, Lang::En, from)));
        assert_eq!(seen.handle, boxes[0].handle);
    }
}

#[test]
fn a_choice_of_the_person_leaves_the_box_as_it_is() {
    let page = sample("undo");
    let chosen = |turn, chosen| Page {
        turn,
        chosen,
        ..page.clone()
    };
    let story = plays(vec![
        shows(&chosen(1, 0)),
        Box::new(|plain| {
            let third = CHOICE as usize + 2;
            send(plain.handle(), TDM_CLICK_RADIO_BUTTON.0 as u32, third, 0);
        }),
        shows(&chosen(2, 2)),
        shows(&chosen(3, 0)), // the session says no
        presses(Does::Press(id::HARMLESS)),
    ]);
    story.end.unwrap();
    let said = [Event::Choose(1, 2), Event::Press(3, id::HARMLESS)];
    assert_eq!(story.said, said);
    let since: Vec<Instant> = story.seen[1..].iter().map(|seen| seen.since).collect();
    assert_eq!((since[1], since[2]), (since[0], since[0]));
    assert!(since[3] > since[0]);
}

/// Also when the box has begun with a page that has nothing to tick, as it does in the program.
#[test]
fn a_tick_of_the_person_leaves_the_box_as_it_is() {
    let page = sample("changed-3");
    let mut ticked = page.clone();
    let on = !page.tick.as_ref().unwrap().on;
    ticked.turn += 1;
    ticked.tick.as_mut().unwrap().on = on;
    let without = sample("waiting");
    assert!(without.tick.is_none());
    for before in [None, Some(&without)] {
        let mut steps: Vec<Step> = before.map(shows).into_iter().collect();
        steps.extend([
            shows(&page),
            ticks(on),
            shows(&ticked),
            presses(Does::Press(id::HARMLESS)),
        ]);
        let story = plays(steps);
        story.end.unwrap();
        let said = [
            Event::Tick(page.turn, on),
            Event::Press(ticked.turn, id::HARMLESS),
        ];
        assert_eq!(story.said, said);
        let [.., at_the_tick, _, at_the_press, _] = &story.seen[..] else {
            panic!("a step is missing");
        };
        assert_eq!(at_the_tick.since, at_the_press.since);
    }
}

/// Also when another page has taken the place of the first one.
#[test]
fn files_can_be_dropped_on_the_box() {
    fn drops(file: &'static str) -> Step {
        Box::new(move |plain| {
            assert_ne!(outer_style_of(plain.handle()) & WS_EX_ACCEPTFILES.0, 0);
            send(plain.handle(), WM_DROPFILES, dropping(&[file]).0, 0);
        })
    }
    let (first, second) = (r"C:\one.csv", r"C:\two.csv");
    let story = plays(vec![
        shows(&sample("first")),
        drops(first),
        shows(&sample("home")),
        drops(second),
    ]);
    story.end.unwrap();
    assert_eq!(story.dropped, [first, second].map(PathBuf::from));
}

/// The box puts the cells of a line side by side by itself, with nothing but bars between them. In an Arabic line the old value would stand below the title of
/// the new one.
#[test]
fn values_that_stand_side_by_side_stay_apart_on_their_way_to_windows() {
    let plain = Plain::new(Lang::Ar, |_| {});
    let mut pages_at_risk = 0;
    for name in NAMES {
        for lang in Lang::ALL {
            let page = samples::page(name, lang).unwrap();
            let sheet = Sheet::of(&page, lang, 0);
            pages_at_risk += usize::from(sheet.text.lines().any(two_melt_into_one));
            let shown = Shown::new(Rc::new(page), sheet, lang, &plain);
            for text in shown._texts.iter().map(HSTRING::to_string_lossy) {
                assert!(!two_melt_into_one(&text), "{name}, {lang:?}: {text}");
            }
        }
    }
    assert!(pages_at_risk > 0, "this test cannot fail");
}

/// Else the program would open one box after the other, without an end.
#[test]
fn a_box_that_windows_has_closed_does_not_come_again() {
    let story = plays(vec![
        shows(&sample("ask")),
        // SAFETY: a number for the loop of this thread
        Box::new(|_| unsafe { PostQuitMessage(0) }),
    ]);
    assert!(story.end.is_err());
    assert_eq!(story.said, []);
}
