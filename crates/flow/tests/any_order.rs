//! Any clicks in any order, also those that come too late, while other programs and the power do what they want. The window is always complete, the CSV is
//! always a whole one, and whatever one of our programs has written over lies in a copy.
//!
//! `ROUNDS=20000 SEED=1 cargo test --release --test any_order` plays more of them. One seed is the same play on every PC.

#[allow(dead_code)] // every test file uses other parts of it
mod checks;
#[path = "../../core/tests/common/mod.rs"]
mod common;
#[allow(dead_code)]
mod fake;
#[allow(dead_code)]
mod window;
#[allow(dead_code)]
mod work;

use std::collections::BTreeSet;
use std::env;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

use common::Dice;
use fake::{Break, EXCEL, Hold, Pc, Program};
use nomangle_flow::folder::Place;
use nomangle_flow::home::Home;
use nomangle_flow::page::id;
use nomangle_flow::session::Event;
use nomangle_flow::world::{Lang, Trouble};
use window::Window;
use work::*;

const NORTH: &str = "C:/Users/Sara/Documents/north/products.csv";

/// So much is done in one window before its program is ended by force.
const EVENTS: usize = 40;

struct Play {
    pc: Pc,
    dice: Dice,
    /// The time of the clock, in minutes after 11:00.
    minutes: usize,
    /// What stood in the CSV when our program was the next to do something.
    before: Option<Vec<u8>>,
    /// What has happened, to be read when something is wrong.
    story: Vec<String>,
    /// The names of all pages that were shown.
    seen: BTreeSet<&'static str>,
}

impl Play {
    fn new(number: u64) -> Play {
        let pc = pc_with_versions();
        pc.write(NORTH, ONE);
        pc.run(|world| {
            start(&world, NORTH).unwrap();
            take(&world, CSV).unwrap().seen(&world, SAVED, true);
        });
        Play {
            pc,
            dice: Dice(number),
            minutes: 0,
            before: None,
            story: vec![],
            seen: BTreeSet::new(),
        }
    }

    fn one_of<T: Clone>(&mut self, all: &[T]) -> Option<T> {
        let at = self.dice.below(all.len().max(1));
        all.get(at).cloned()
    }

    /// Three times our program is started and ended or cut off, and then comes the next morning.
    fn whole_day(&mut self) {
        let pc = self.pc.clone();
        for _ in 0..3 {
            pc.run(|world| self.one_program(world));
            self.look();
            pc.switch_on();
        }
        let morning = Window::start(&pc);
        assert!(["first", "home"].contains(&morning.page.name));
        assert_ne!(pc.read(CSV), None, "the CSV has not come back");
        self.look();
    }

    fn one_program(&mut self, world: Program) {
        let lang = self.one_of(&[None, None, Some(Lang::En), Some(Lang::Ar)]);
        let mut window = Window::of(world, lang.flatten());
        for _ in 0..EVENTS {
            if window.end.is_some() {
                return;
            }
            if self.dice.below(5) == 0 {
                self.somebody_else();
            }
            self.before = self.pc.read(CSV);
            if let Some(event) = self.next_event(&window) {
                self.story.push(format!("{}: {event:?}", window.page.name));
                self.one_event(&mut window, event);
            }
        }
    }

    fn one_event(&mut self, window: &mut Window, event: Event) {
        let page = window.page.clone();
        let is_late = turn_of(&event).is_some_and(|turn| turn != page.turn);
        let busy = window.session.busy(&event);
        if let Some(page) = &busy {
            checks::check("busy", page);
        }
        window.on(event);
        self.seen.insert(window.page.name);
        self.look();
        let is_as_before = self.pc.read(CSV) == self.before;
        let was_lost = self.before.is_none(); // it may come home at any time
        let is_said = is_as_before || was_lost || busy.is_some();
        assert!(is_said, "the CSV is another one, and no window has said so");
        if is_late {
            assert!(is_as_before && busy.is_none() && window.acts.is_empty());
            assert_eq!((&window.page, window.end), (&page, None));
        }
        if ["first", "home"].contains(&window.page.name) {
            let other = self.pc.start();
            let taken = Home(&other).take(Path::new(CSV));
            assert!(!matches!(taken, Ok(None)), "nobody has given it back");
        }
    }

    /// Whatever happens, and wherever it breaks off.
    fn look(&self) {
        let now = self.pc.read(CSV);
        let is_whole = |data: &[u8]| [ONE, TWO, THREE, FOREIGN].contains(&data);
        assert!(now.as_deref().is_none_or(is_whole), "a part of a file");
        assert_eq!(self.pc.read(NORTH).unwrap(), ONE);
        let kept = |before: &Vec<u8>| is_somewhere(&self.pc, before);
        assert!(self.before.as_ref().is_none_or(kept), "it is gone");
    }

    fn next_event(&mut self, window: &Window) -> Option<Event> {
        let page = &window.page;
        let turn = match self.dice.below(10) {
            0 => page.turn.wrapping_sub(1),
            _ => page.turn,
        };
        Some(match self.dice.below(20) {
            0..=9 => self.press(turn, &window.controls())?,
            10 => Event::Press(turn, page.close),
            11 => self.press(turn, &(0..50).collect::<Vec<u16>>())?,
            12 | 13 => Event::Tick(turn, self.dice.below(2) == 0),
            14 => Event::Select(turn, self.dice.below(3)),
            15 => Event::Choose(turn, self.dice.below(4)),
            16 | 17 => Event::Look,
            18 => Event::Language(self.one_of(&Lang::ALL)?),
            _ => self.rare_event(turn)?,
        })
    }

    /// One of these, but no CSV is opened here.
    fn press(&mut self, turn: u32, ids: &[u16]) -> Option<Event> {
        let id = self.one_of(ids)?;
        let opens = [id::LIST, id::SAMPLE].contains(&id);
        (!opens).then_some(Event::Press(turn, id))
    }

    fn rare_event(&mut self, turn: u32) -> Option<Event> {
        let place = Place {
            left: self.dice.below(100) as i32,
            top: 0,
            width: 800,
            height: 600,
        };
        self.one_of(&[
            Event::Moved(place),
            Event::Search(turn, "soap".into()),
            Event::Saved(SAVED.into()),
            Event::Closed,
            Event::NoAnswer,
            Event::NotOpened(1155),
        ])
    }

    /// Excel, somebody with the mouse, a virus scanner, the clock, and the power.
    fn somebody_else(&mut self) {
        let pc = &self.pc;
        let is_there = |path| pc.read(path).is_some();
        let what = match self.dice.below(10) {
            0 if is_there(CSV) => {
                pc.open(CSV, EXCEL, Hold::Firm);
                "Excel opens the CSV".into()
            }
            1 if is_there(WORKBOOK) => {
                pc.open(WORKBOOK, EXCEL, Hold::Shut);
                "Excel opens the workbook".into()
            }
            2 if is_there(CSV) => {
                pc.write(CSV, FOREIGN);
                "another program writes the CSV".into()
            }
            3 if is_there(WORKBOOK) => {
                pc.write(WORKBOOK, "one more change");
                "somebody saves in Excel".into()
            }
            4 => {
                let step = 1 + self.dice.below(12);
                let way = Break::ALL[self.dice.below(Break::ALL.len())];
                pc.at(step, way);
                format!("{way:?} at step {step} from now")
            }
            5 => {
                pc.at("swap products.csv", Break::Lost);
                pc.at("place products.csv", Break::Error(Trouble::Network));
                "the next writing leaves no file with the name of the CSV".into()
            }
            6 => {
                pc.after("swap products.csv", |pc| pc.write(CSV, FOREIGN));
                "another program writes the CSV right behind us".into()
            }
            7 => {
                self.minutes += 1;
                let (hour, minute) = (11 + self.minutes / 60, self.minutes % 60);
                pc.clock(&format!("2026-12-26T{hour}:{minute:02}:00"));
                "a minute goes by".into()
            }
            _ => {
                pc.switch_on();
                "all the others close their files".into()
            }
        };
        self.story.push(what);
    }
}

fn turn_of(event: &Event) -> Option<u32> {
    match event {
        Event::Press(turn, _)
        | Event::Tick(turn, _)
        | Event::Search(turn, _)
        | Event::Select(turn, _)
        | Event::Choose(turn, _) => Some(*turn),
        _ => None,
    }
}

fn number_of(name: &str, usual: u64) -> u64 {
    env::var(name).map_or(usual, |number| number.parse().unwrap())
}

#[test]
fn any_clicks_in_any_order_leave_everything_right() {
    let seed = number_of("SEED", 1);
    let mut seen = BTreeSet::new();
    for round in 0..number_of("ROUNDS", 500) {
        let mut play = Play::new((seed << 32) + round);
        let played = panic::catch_unwind(AssertUnwindSafe(|| play.whole_day()));
        if let Err(why) = played {
            eprintln!("seed {seed}, round {round}:\n{}", play.story.join("\n"));
            panic::resume_unwind(why);
        }
        seen.extend(play.seen);
    }
    let all = [
        "check-after",
        "first",
        "forget",
        "home",
        "lost",
        "pc",
        "remove",
        "removed",
        "undo",
        "undone",
    ];
    assert_eq!(seen, all.into(), "every window comes in some of the rounds");
}
