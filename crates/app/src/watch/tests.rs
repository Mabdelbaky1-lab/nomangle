//! A folder in memory in which Excel saves the way it does, and a clock that is set by hand.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::*;

mod any_day;

const FIRST: &str = "the workbook that we have made";
/// A file that somebody is still writing begins like this.
const HALF: &str = "half";

/// The folder with the workbook, as other programs change it.
struct Folder {
    file: Option<(String, u128)>,
    files_made: u128,
    is_locked: bool,
    owner_file: bool,
    held: Held,
    /// Windows says nothing about what happens here.
    is_silent: bool,
    is_stirred: bool,
    /// Somebody writes this into the file while we are reading it.
    written_meanwhile: Option<&'static str>,
    times_read: usize,
    times_asked: usize,
}

impl Folder {
    fn new() -> Folder {
        Folder {
            file: Some((FIRST.into(), 0)),
            files_made: 0,
            is_locked: false,
            owner_file: false,
            held: Held::No,
            is_silent: false,
            is_stirred: false,
            written_meanwhile: None,
            times_read: 0,
            times_asked: 0,
        }
    }
    fn stir(&mut self) {
        self.is_stirred = !self.is_silent;
    }
    fn put(&mut self, content: &str) {
        self.files_made += 1;
        self.file = Some((content.into(), self.files_made));
        self.stir();
    }
    fn take_away(&mut self) {
        self.file = None;
        self.stir();
    }
    fn open(&mut self) {
        (self.owner_file, self.held) = (true, Held::Yes);
        self.stir();
    }
    fn close(&mut self) {
        (self.owner_file, self.held) = (false, Held::No);
        self.stir();
    }
}

impl Eyes for RefCell<Folder> {
    fn outline(&self) -> Option<Outline> {
        let folder = self.borrow();
        let (content, number) = folder.file.as_ref()?;
        Some(Outline {
            size: content.len() as u64,
            changed: 0,
            number: *number,
        })
    }
    fn read(&self) -> io::Result<Vec<u8>> {
        let mut folder = self.borrow_mut();
        folder.times_read += 1;
        let read = match &folder.file {
            Some((content, _)) if !folder.is_locked => Ok(content.clone().into_bytes()),
            _ => Err(io::ErrorKind::PermissionDenied.into()),
        };
        if let Some(content) = folder.written_meanwhile.take() {
            folder.put(content);
        }
        read
    }
    fn is_whole(&self, data: &[u8]) -> bool {
        !data.starts_with(HALF.as_bytes())
    }
    fn owner_file(&self) -> bool {
        self.borrow().owner_file
    }
    fn held(&self) -> Held {
        let mut folder = self.borrow_mut();
        folder.times_asked += 1;
        folder.held
    }
}

type Step = Box<dyn Fn(&mut Folder)>;

/// What happens at which millisecond.
#[derive(Default)]
struct Story(BTreeMap<u64, Vec<Step>>);

impl Story {
    fn at(mut self, millisecond: u64, step: impl Fn(&mut Folder) + 'static) -> Story {
        self.0.entry(millisecond).or_default().push(Box::new(step));
        self
    }
    fn saved(self, millisecond: u64, content: &'static str) -> Story {
        self.at(millisecond, move |folder| folder.put(content))
    }

    /// Plays it until this millisecond. -> what was told, and when.
    fn told(self, until: u64) -> Vec<(u64, String)> {
        self.watched(Some(Content::of(FIRST.as_bytes())), until).0
    }

    fn watched(self, known: Option<Content>, until: u64) -> (Vec<(u64, String)>, Folder) {
        let folder = RefCell::new(Folder::new());
        let mut watch = Watch::new(Duration::ZERO, known);
        let mut steps = self.0.into_iter().peekable();
        let mut told = Vec::new();
        loop {
            let next = watch.next().as_millis() as u64;
            if let Some((at, now)) = steps.next_if(|(at, _)| *at <= next) {
                now.iter().for_each(|step| step(&mut folder.borrow_mut()));
                let mut folder = folder.borrow_mut();
                if std::mem::take(&mut folder.is_stirred) {
                    watch.stir(Duration::from_millis(at), folder.owner_file);
                }
                continue;
            }
            if next > until {
                return (told, folder.into_inner());
            }
            match watch.look(Duration::from_millis(next), &folder) {
                Some(News::Saved(data)) => told.push((next, String::from_utf8(data).unwrap())),
                Some(News::Closed) => told.push((next, "closed".into())),
                None => {}
            }
        }
    }
}

fn opened() -> Story {
    Story::default().at(1_000, Folder::open)
}

#[track_caller]
fn is_told(story: Story, until: u64, expected: &[(u64, &str)]) {
    let told = story.told(until);
    let expected: Vec<(u64, String)> = expected
        .iter()
        .map(|(at, what)| (*at, (*what).into()))
        .collect();
    assert_eq!(told, expected);
}

#[test]
fn a_save_is_told_once_and_soon() {
    is_told(opened().saved(10_100, "one"), 60_000, &[(10_500, "one")]);
}

#[test]
fn every_way_in_which_excel_saves_is_one_save() {
    let slow = |step: u64| {
        opened()
            .at(10_000, Folder::stir) // a new file with a strange name
            .at(10_000 + step, Folder::take_away)
            .at(10_000 + 2 * step, |folder| folder.put("one"))
            .at(10_000 + 3 * step, Folder::stir) // the old one is deleted
    };
    for step in [0, 10, 390, 700, 1_900, 2_600] {
        let told = slow(step).told(60_000);
        assert_eq!(told.len(), 1, "{step} ms: {told:?}");
        let (at, content) = &told[0];
        let latest = 10_000 + 2 * step + 1_000;
        assert!(content == "one" && *at <= latest, "{step} ms: {told:?}");
    }
}

#[test]
fn a_save_without_any_news_from_the_folder_is_seen_too() {
    let silent = opened().at(0, |folder| folder.is_silent = true);
    let told = silent
        .saved(10_100, "one")
        .saved(20_100, "two")
        .told(60_000);
    assert_eq!(told.len(), 2);
    assert!(told[0].0 <= 12_100 && told[1].0 <= 22_100, "{told:?}");
}

#[test]
fn a_folder_that_is_never_quiet_does_not_hide_a_save() {
    let busy = (0..200).fold(opened(), |story, n| {
        story.at(10_000 + n * 300, Folder::stir)
    });
    let told = busy.saved(10_050, "one").told(60_000);
    assert_eq!(told.len(), 1);
    assert!(told[0].0 <= 15_100, "{told:?}");
}

#[test]
fn the_same_content_is_no_news() {
    let told = opened()
        .saved(10_000, "one")
        .saved(20_000, "one")
        .saved(30_000, FIRST);
    is_told(told, 60_000, &[(10_400, "one"), (30_400, FIRST)]);
}

#[test]
fn what_was_saved_before_we_looked_is_told_at_once() {
    let early = Story::default().saved(0, "saved while the session was still reading");
    let told = early.told(60_000);
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, 400);
    let unknown = Story::default().saved(0, "one").watched(None, 60_000).0;
    assert_eq!(unknown, [], "nobody can say that this is new");
}

#[test]
fn a_file_that_is_not_whole_is_read_again_until_it_is() {
    let slow = opened().saved(10_000, HALF).at(10_900, |folder| {
        folder.is_silent = true;
        folder.put("one");
    });
    let told = slow.told(60_000);
    assert_eq!(told.len(), 1);
    assert!(told[0].1 == "one" && told[0].0 <= 11_400, "{told:?}");
}

#[test]
fn a_file_that_changes_while_it_is_read_is_read_again() {
    let twice = opened().at(10_000, |folder| {
        folder.put("the first half of one save and the second half of the next");
        folder.written_meanwhile = Some("one");
    });
    let told = twice.told(60_000);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].1 == "one" && told[0].0 <= 11_000, "{told:?}");
}

#[test]
fn a_save_that_has_failed_leaves_nothing_behind() {
    let failed = opened()
        .saved(10_000, HALF)
        .at(10_900, |folder| {
            folder.file = Some((FIRST.into(), 0)); // Excel gives the old file its name back
            folder.stir();
        })
        .at(20_000, Folder::close);
    is_told(failed, 90_000, &[(23_400, "closed")]);
}

#[test]
fn a_file_that_stays_broken_is_told_after_ten_seconds() {
    let broken = opened().saved(10_000, HALF).saved(40_000, "one");
    let told = broken.told(60_000);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(
        told[0].1 == HALF && (20_400..21_000).contains(&told[0].0),
        "{told:?}"
    );
    assert_eq!(told[1], (40_400, "one".into()));
}

#[test]
fn a_file_that_grows_for_half_a_minute_is_told_as_a_broken_one_only_once() {
    let slow = (0..30).fold(opened(), |story, second| {
        story.at(10_000 + second * 1_000, move |folder| {
            folder.put(&format!("{HALF} and {second} more"));
        })
    });
    let told = slow.saved(40_000, "one").told(60_000);
    assert_eq!(told.len(), 2, "{told:?}");
    assert!(told[0].1.starts_with(HALF), "{told:?}");
    assert_eq!(told[1], (40_400, "one".into()));
}

#[test]
fn a_file_that_nobody_can_read_is_told_as_an_empty_one() {
    let lock = |is_locked| move |folder: &mut Folder| folder.is_locked = is_locked;
    let locked = |until| {
        opened()
            .at(9_000, lock(true))
            .saved(10_000, "one")
            .at(until, lock(false))
    };
    let short = locked(13_000).told(60_000);
    assert_eq!(short.len(), 1, "{short:?}");
    assert!(short[0].1 == "one" && short[0].0 <= 13_600, "{short:?}");
    let long = locked(30_000).told(60_000);
    assert_eq!(long.len(), 2, "{long:?}");
    assert!(long[0].1.is_empty() && long[1].1 == "one", "{long:?}");
}

/// The person closes Excel and deletes the workbook in the moment in which we read it.
#[test]
fn a_workbook_that_goes_away_while_it_is_read_is_closed_too() {
    let deleted = opened()
        .saved(10_000, HALF)
        .at(10_450, Folder::take_away)
        .at(10_460, Folder::close);
    let told = deleted.told(60_000);
    assert!(
        matches!(&told[..], [(13_460..=14_500, what)] if what == "closed"),
        "{told:?}"
    );
}

#[test]
fn closed_means_that_nobody_has_it_for_three_seconds() {
    is_told(
        opened().at(20_000, Folder::close),
        90_000,
        &[(23_400, "closed")],
    );
}

#[test]
fn a_short_moment_without_excel_is_not_the_end() {
    let again = opened().at(20_000, Folder::close).at(22_900, Folder::open);
    is_told(again, 90_000, &[]);
}

#[test]
fn a_workbook_that_nobody_has_opened_yet_is_not_closed() {
    is_told(Story::default(), 600_000, &[]);
    let held = |held| move |folder: &mut Folder| folder.held = held;
    let scanner = Story::default()
        .at(0, held(Held::Yes))
        .at(500, held(Held::No));
    is_told(scanner, 600_000, &[]); // Excel needs a minute on this PC, and the virus scanner was faster
    let unsure = Story::default()
        .at(0, held(Held::Unknown))
        .at(9_000, held(Held::No));
    is_told(unsure, 600_000, &[]);
}

#[test]
fn an_owner_file_of_yesterday_opens_nothing() {
    let old = || Story::default().at(0, |folder| folder.owner_file = true);
    is_told(old(), 600_000, &[]);
    is_told(old().at(10_000, Folder::close), 600_000, &[]); // somebody has cleaned up
}

#[test]
fn a_program_without_an_owner_file_counts_too() {
    let held = |held| move |folder: &mut Folder| folder.held = held;
    let other = Story::default()
        .at(1_000, held(Held::Yes))
        .at(30_000, held(Held::No));
    let told = other.told(90_000);
    assert_eq!(told.len(), 1);
    assert!((33_000..=35_500).contains(&told[0].0), "{told:?}");
}

/// Excel has the workbook for a moment before its owner file is there, and in just that moment we look.
#[test]
fn a_workbook_that_was_open_only_for_a_short_time_is_closed_too() {
    let short = |held| {
        Story::default()
            .at(3_900, |folder| folder.held = Held::Yes)
            .at(4_100, move |folder| {
                (folder.owner_file, folder.held) = (true, held);
                folder.stir();
            })
            .at(6_000, Folder::open)
            .at(9_000, Folder::close)
    };
    is_told(short(Held::Yes), 90_000, &[(12_400, "closed")]);
    is_told(short(Held::Unknown), 90_000, &[(12_400, "closed")]);
}

/// Somebody opens the workbook, sees what he wants to know and closes it again. When it is quiet and we look, nobody is there any more.
#[test]
fn a_visit_that_is_over_before_we_look_counts_too() {
    for lasts in [10, 390, 1_000] {
        let short = Story::default()
            .at(4_100, Folder::open)
            .at(4_100 + lasts, Folder::close)
            .at(20_000, Folder::open)
            .at(20_000 + lasts, Folder::close);
        let ends = [(7_500 + lasts, "closed"), (23_400 + lasts, "closed")];
        is_told(short, 90_000, &ends);
    }
}

/// The owner file can be from yesterday, so only Windows can say that somebody has the workbook. It has no answer the first time.
#[test]
fn windows_is_asked_again_as_long_as_nobody_was_seen() {
    let unsure = Story::default()
        .at(0, |folder| {
            (folder.owner_file, folder.held) = (true, Held::Unknown);
        })
        .at(1_000, |folder| folder.held = Held::Yes)
        .at(9_000, Folder::close);
    is_told(unsure, 90_000, &[(12_400, "closed")]);
}

#[test]
fn in_doubt_we_stay() {
    let unsure = opened().at(20_000, |folder| {
        (folder.owner_file, folder.held) = (false, Held::Unknown);
    });
    is_told(unsure, 600_000, &[]);
}

#[test]
fn after_a_crash_the_owner_file_stays_and_we_wait_longer() {
    let told = opened()
        .at(20_000, |folder| folder.held = Held::No)
        .told(90_000);
    assert_eq!(told.len(), 1);
    assert!((50_000..=62_500).contains(&told[0].0), "{told:?}");
}

#[test]
fn saved_and_closed_in_one_go() {
    let both = opened().at(20_000, |folder| {
        folder.put("one");
        folder.close();
    });
    is_told(both, 90_000, &[(20_400, "one"), (23_400, "closed")]);
}

#[test]
fn a_save_that_shows_only_in_the_bytes_is_found_at_the_end() {
    let quiet = opened().at(20_000, |folder| {
        let number = folder.file.as_ref().unwrap().1;
        folder.file = Some(("the workbook that we have MADE".into(), number)); // the same size, time and number
        folder.close();
    });
    let told = quiet.told(90_000);
    let what: Vec<&str> = told.iter().map(|(_, what)| what.as_str()).collect();
    assert_eq!(what, ["the workbook that we have MADE", "closed"]);
}

#[test]
fn a_broken_file_is_not_closed_before_it_was_told() {
    let broken = opened().at(20_000, |folder| {
        folder.put(HALF);
        folder.close();
    });
    let told = broken.told(90_000);
    let what: Vec<&str> = told.iter().map(|(_, what)| what.as_str()).collect();
    assert_eq!(what, [HALF, "closed"]);
}

#[test]
fn opened_again_after_the_end() {
    let again = opened()
        .at(20_000, Folder::close)
        .at(40_000, Folder::open)
        .saved(45_000, "two")
        .at(50_000, Folder::close);
    is_told(
        again,
        90_000,
        &[(23_400, "closed"), (45_400, "two"), (53_400, "closed")],
    );
}

#[test]
fn a_file_that_nobody_touches_is_not_read_all_the_time() {
    let (_, folder) = opened().watched(Some(Content::of(FIRST.as_bytes())), 3_600_000);
    assert_eq!(
        folder.times_read, 1,
        "once at the beginning, then only its outline is asked"
    );
}

#[test]
fn windows_is_not_asked_who_has_a_file_that_is_being_written() {
    let slow = opened().at(20_000, |folder| {
        folder.put(HALF);
        folder.close();
    });
    let (_, folder) = slow.watched(Some(Content::of(FIRST.as_bytes())), 29_000);
    assert!(folder.times_read > 10, "{} times read", folder.times_read);
    assert!(
        folder.times_asked <= 3,
        "{} times asked",
        folder.times_asked
    );
}

#[test]
fn both_programs_put_their_file_beside_the_workbook() {
    let [excel, other] = owner_files(Path::new(
        "work/\u{642}\u{627}\u{626}\u{645}\u{629} $.csv.xlsx",
    ));
    assert_eq!(
        excel,
        Path::new("work/~$\u{642}\u{627}\u{626}\u{645}\u{629} $.csv.xlsx")
    );
    assert_eq!(
        other,
        Path::new("work/.~lock.\u{642}\u{627}\u{626}\u{645}\u{629} $.csv.xlsx#")
    );
}
