//! Excel does what it can do, in any order and at any speed. Whatever that is: the last save is told, and the end, neither too early nor never.

use std::mem;
use std::ops::Range;

use super::*;

/// Numbers that nobody has chosen, and the same ones in every run.
struct Dice(u64);

impl Dice {
    /// 0 to `most`.
    fn up_to(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % (most + 1)
    }
    fn one_of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.up_to(all.len() as u64 - 1) as usize]
    }
}

/// A day with Excel, at any speed: what happens, and what we must have heard at the end.
struct Day {
    story: Story,
    now: u64,
    dice: Dice,
    is_silent: bool,
    saved: Vec<String>,
    visits: Vec<Visit>,
}

/// Somebody works with the workbook.
#[derive(Debug)]
struct Visit {
    from: u64,
    until: u64,
    ends_with_a_crash: bool,
}

impl Visit {
    /// When the end has to be told. In the middle of a slow save it looks as after a crash, so a crash in just that moment is told some seconds earlier.
    fn is_over(&self) -> Range<u64> {
        match self.ends_with_a_crash {
            true => self.until + 20_000..self.until + 43_000,
            false => self.until + 3_000..self.until + 6_000,
        }
    }
}

impl Day {
    fn any(number: u64) -> Day {
        let mut day = Day {
            story: Story::default(),
            now: 0,
            dice: Dice(number * 7_919 + 1),
            is_silent: false,
            saved: Vec::new(),
            visits: Vec::new(),
        };
        if day.dice.up_to(3) == 0 {
            day.is_silent = true;
            day.does(|folder| folder.is_silent = true);
        }
        for _ in 0..=day.dice.up_to(2) {
            day.visit();
        }
        day
    }

    fn does(&mut self, step: impl Fn(&mut Folder) + 'static) {
        self.story = mem::take(&mut self.story).at(self.now, step);
    }

    fn waits(&mut self, all: &[u64]) {
        let longest = self.dice.one_of(all);
        self.now += 1 + self.dice.up_to(longest);
    }

    /// Excel opens the workbook, saves it a few times and closes it, or it crashes. A visit can be as short as it likes, with two exceptions: where the
    /// folder says nothing, and where the owner file of a crash lies there already. Then the person stops to think at one place for longer than two seconds.
    fn visit(&mut self) {
        self.waits(&[100, 5_000, 20_000]);
        if self.dice.up_to(1) == 0 {
            self.now += 45_000; // so never in just the moment in which we give up waiting after a crash
        }
        let from = self.now;
        self.does(|folder| folder.held = Held::Yes);
        self.waits(&[1, 300, 1_900]);
        self.does(|folder| {
            folder.owner_file = true;
            folder.stir();
        });
        let saves = self.dice.up_to(4);
        let after_a_crash = self.visits.last().is_some_and(|one| one.ends_with_a_crash);
        let rests = self.is_silent || after_a_crash || self.dice.up_to(1) == 0;
        let rest = self.dice.up_to(saves);
        for number in 0..=saves {
            if rests && number == rest {
                self.now += 2_500;
            }
            self.waits(&[100, 3_000, 30_000]);
            if number < saves {
                self.saves();
            }
        }
        let ends_with_a_crash = self.dice.up_to(4) == 0;
        self.does(move |folder| match ends_with_a_crash {
            true => folder.held = Held::No,
            false => folder.close(),
        });
        self.visits.push(Visit {
            from,
            until: self.now,
            ends_with_a_crash,
        });
    }

    fn saves(&mut self) {
        let content = format!("save {}", self.saved.len());
        self.saved.push(content.clone());
        let pause = self.dice.one_of(&[1, 100, 700, 2_500]);
        self.does(|folder| {
            folder.held = Held::No;
            folder.stir();
        });
        match self.dice.up_to(3) {
            0 => {}
            1 => {
                self.does(|folder| folder.put(HALF));
                self.waits(&[pause]);
            }
            _ => {
                self.does(Folder::take_away);
                self.waits(&[pause]);
            }
        }
        self.does(move |folder| folder.put(&content));
        self.waits(&[pause]);
        self.does(|folder| {
            folder.held = Held::Yes;
            folder.stir();
        });
    }
}

#[test]
fn whatever_excel_does_the_last_save_and_the_end_are_told() {
    for number in 0..20_000 {
        let day = Day::any(number);
        let (saved, visits) = (day.saved, day.visits);
        let told = day.story.told(day.now + 60_000);
        let (ends, news): (Vec<_>, Vec<_>) = told.iter().partition(|(_, what)| what == "closed");

        let last = visits.last().unwrap().is_over();
        let is_told = ends.last().is_some_and(|(at, _)| last.contains(at));
        assert!(is_told, "day {number}: {visits:?}, {told:?}");
        for (at, _) in &ends {
            let visit = visits.iter().rfind(|visit| visit.from < *at).unwrap();
            let is_too_early = *at < visit.is_over().start;
            assert!(!is_too_early, "day {number}: {visits:?}, {told:?}");
        }

        let news: Vec<&String> = news.iter().map(|(_, what)| what).collect();
        assert_eq!(news.last().copied(), saved.last(), "day {number}");
        let is_in_order = news.is_sorted_by_key(|what| saved.iter().position(|one| one == *what));
        assert!(is_in_order, "day {number}: {told:?}");
    }
}
