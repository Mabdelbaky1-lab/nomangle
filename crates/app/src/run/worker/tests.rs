//! A session that does what the test says, a workbook in memory, and a thread that works with both.

use std::sync::Mutex;
use std::thread::sleep;

use nomangle_flow::page::id;
use nomangle_flow::samples;
use nomangle_flow::world::{Held, Lang};

use super::*;
use crate::watch::Outline;

const PACE: Pace = Pace {
    busy: Duration::from_millis(100),
    silent: Duration::from_millis(100),
    look: Duration::from_millis(200),
};

fn page(name: &str, turn: u32) -> Act {
    let page = samples::page(name, Lang::En).unwrap();
    Act::Show(Box::new(Page { turn, ..page }))
}

fn milliseconds(number: u64) -> Duration {
    Duration::from_millis(number)
}

/// The workbook as the session has made it.
const OURS: &[u8] = b"ours";

type Answer = Box<dyn FnMut(&Event) -> Vec<Act> + Send>;

struct Play {
    answer: Answer,
    heard: Arc<Mutex<Vec<Event>>>,
}

impl Mind for Play {
    fn start(&mut self) -> Vec<Act> {
        vec![Act::Language(Lang::Ar), page("first", 1)]
    }
    fn on(&mut self, event: Event) -> Vec<Act> {
        self.heard.lock().unwrap().push(event.clone());
        (self.answer)(&event)
    }
    fn busy(&self, event: &Event) -> Option<Page> {
        let name = match event {
            Event::Open(_) => "opening",
            Event::Saved(_) => "comparing",
            _ => return None,
        };
        Some(Page {
            name,
            ..Page::default()
        })
    }
    fn known(&self, _: &Path) -> Option<Content> {
        Some(Content::of(OURS))
    }
}

/// The workbook, and what was done on this PC.
struct Pc {
    saved: Vec<u8>,
    saves: u128,
    /// So long it takes only to read it.
    reading: Duration,
    /// Excel has it, and its owner file lies beside it.
    is_open: bool,
    /// So long Windows needs to say who has it.
    asking: Duration,
    done: Vec<String>,
    tell: Option<Box<dyn Fn(bool) + Send>>,
    /// So long the program for the workbook needs, and what comes of it.
    opening: Option<(Duration, Option<i32>)>,
    has_another_window: bool,
}

impl Pc {
    fn stir(&self) {
        if let Some(tell) = &self.tell {
            tell(self.is_open);
        }
    }
}

#[derive(Clone)]
struct Shared(Arc<Mutex<Pc>>);

impl Shared {
    fn new() -> Shared {
        Shared(Arc::new(Mutex::new(Pc {
            saved: OURS.into(),
            saves: 0,
            reading: Duration::ZERO,
            is_open: true,
            asking: Duration::ZERO,
            done: vec![],
            tell: None,
            opening: None,
            has_another_window: false,
        })))
    }
    fn done(&self, what: String) {
        self.0.lock().unwrap().done.push(what);
    }
    fn set_open(&self, is_open: bool) {
        let mut pc = self.0.lock().unwrap();
        pc.is_open = is_open;
        pc.stir();
    }
    fn save(&self, data: &str) {
        let mut pc = self.0.lock().unwrap();
        pc.saved = data.into();
        pc.saves += 1;
        pc.stir();
    }
}

impl Eyes for Shared {
    fn outline(&self) -> Option<Outline> {
        let pc = self.0.lock().unwrap();
        Some(Outline {
            size: pc.saved.len() as u64,
            changed: 0,
            number: pc.saves,
        })
    }
    fn read(&self) -> io::Result<Vec<u8>> {
        let (saved, time) = {
            let pc = self.0.lock().unwrap();
            (pc.saved.clone(), pc.reading)
        };
        sleep(time);
        Ok(saved)
    }
    fn is_whole(&self, _: &[u8]) -> bool {
        true
    }
    fn owner_file(&self) -> bool {
        self.0.lock().unwrap().is_open
    }
    fn held(&self) -> Held {
        let time = self.0.lock().unwrap().asking;
        sleep(time);
        match self.0.lock().unwrap().is_open {
            true => Held::Yes,
            false => Held::No,
        }
    }
}

impl Hands for Shared {
    type Eyes = Shared;
    type Ear = ();
    fn resolved(&self, file: PathBuf) -> PathBuf {
        Path::new("resolved").join(file)
    }
    fn eyes(&self, _: &Path) -> Shared {
        self.clone()
    }
    fn ear(&self, _: &Path, tell: Box<dyn Fn(bool) + Send>) -> Option<()> {
        self.0.lock().unwrap().tell = Some(tell);
        Some(())
    }
    fn open(&self) -> Arc<dyn Fn(Opened) -> io::Result<()> + Send + Sync> {
        let pc = self.clone();
        Arc::new(move |what| {
            let (time, error) = pc.0.lock().unwrap().opening.unwrap_or_default();
            sleep(time);
            pc.done(format!("{what:?}"));
            error.map_or(Ok(()), |number| Err(io::Error::from_raw_os_error(number)))
        })
    }
    fn call_the_other(&self, csv: &Path) -> bool {
        self.done(format!("call {}", csv.display()));
        self.0.lock().unwrap().has_another_window
    }
    fn bring_to_the_front(&self, workbook: &Path) {
        self.done(format!("bring {}", workbook.display()));
    }
}

/// The program from the side of the window.
struct Running {
    pc: Shared,
    mail: Sender<Mail>,
    orders: Receiver<Order>,
    heard: Arc<Mutex<Vec<Event>>>,
}

impl Running {
    fn new(
        pc: Shared,
        file: Option<&str>,
        answer: impl FnMut(&Event) -> Vec<Act> + Send + 'static,
    ) -> Running {
        let (mail, mailbox) = mpsc::channel();
        let (out, orders) = mpsc::channel();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let mind = Play {
            answer: Box::new(answer),
            heard: heard.clone(),
        };
        let front: Front = Arc::new(move |order| drop(out.send(order)));
        let (file, both, hands) = (file.map(PathBuf::from), (mail.clone(), mailbox), pc.clone());
        thread::spawn(move || Worker::new(mind, hands, front, both, PACE).run(file));
        Running {
            pc,
            mail,
            orders,
            heard,
        }
    }

    fn tell(&self, event: Event) {
        self.mail.send(Mail::Event(event)).unwrap();
    }

    /// The next order in short: the name of a page, else the order itself.
    fn next(&self) -> String {
        match self.orders.recv_timeout(Duration::from_secs(10)) {
            Ok(Order::Show(page)) => page.name.into(),
            Ok(Order::Busy(page)) => format!("busy {}", page.name),
            Ok(order) => format!("{order:?}"),
            Err(error) => error.to_string(),
        }
    }

    fn all(&self) -> Vec<String> {
        let mut all = vec![self.next()];
        while !all.last().is_some_and(|last| last.starts_with("End")) {
            assert!(all.len() < 20, "{all:?}");
            all.push(self.next());
        }
        all
    }

    /// Without the looks, which come by the clock.
    fn heard(&self) -> Vec<Event> {
        let heard = self.heard.lock().unwrap().clone();
        heard
            .into_iter()
            .filter(|event| *event != Event::Look)
            .collect()
    }

    fn done(&self) -> Vec<String> {
        self.pc.0.lock().unwrap().done.clone()
    }
}

fn press(turn: u32, id: u16) -> Event {
    Event::Press(turn, id)
}

#[test]
fn the_window_gets_every_act_in_its_order() {
    let place = nomangle_flow::folder::Place {
        left: 1,
        top: 2,
        width: 3,
        height: 4,
    };
    let running = Running::new(Shared::new(), None, move |_| {
        vec![
            page("waiting", 2),
            Act::Appear,
            Act::BackToExcel,
            Act::Copy("a\tb".into()),
            Act::MoveTo(place),
            Act::Minimise,
            Act::PickFile,
            Act::End(4),
        ]
    });
    assert_eq!(running.next(), "Language(Ar)");
    assert_eq!(running.next(), "first");
    running.tell(press(1, id::SAMPLE));
    let moved = format!("MoveTo({place:?})");
    let expected = [
        "waiting",
        "Appear",
        "BackToExcel",
        "Copy(\"a\\tb\")",
        &moved,
        "Minimise",
        "PickFile",
        "End(4)",
    ];
    assert_eq!(running.all(), expected);
    assert_eq!(running.heard(), [press(1, id::SAMPLE)]);
}

#[test]
fn only_work_that_takes_long_is_named() {
    for (time, expected) in [
        (0, &["waiting", "End(0)"][..]),
        (400, &["busy opening", "waiting", "End(0)"]),
    ] {
        let running = Running::new(Shared::new(), Some("list.csv"), move |_| {
            sleep(milliseconds(time));
            vec![page("waiting", 1), Act::End(0)]
        });
        assert_eq!(running.all(), expected, "{time} ms");
        assert_eq!(running.heard(), [Event::Open("resolved/list.csv".into())]);
    }
}

#[test]
fn whoever_waits_for_a_large_workbook_does_not_care_what_takes_so_long() {
    let running = Running::new(Shared::new(), Some("list.csv"), |event| match event {
        Event::Open(_) => vec![Act::Watch("list.csv.xlsx".into())],
        Event::Saved(_) => {
            sleep(milliseconds(50)); // alone this would not be worth a word
            vec![page("changed-3", 1), Act::End(0)]
        }
        _ => vec![],
    });
    sleep(milliseconds(100));
    running.pc.0.lock().unwrap().reading = milliseconds(150);
    running.pc.save("new");
    assert_eq!(running.all(), ["busy comparing", "changed-3", "End(0)"]);
}

/// Excel has the file, and a comparison takes long.
fn slow_comparison(end: bool) -> Running {
    let running = Running::new(Shared::new(), Some("list.csv"), move |event| match event {
        Event::Open(_) => vec![page("waiting", 1), Act::Watch("list.csv.xlsx".into())],
        Event::Saved(_) => {
            sleep(milliseconds(400));
            vec![page("changed-3", 2), Act::Appear]
        }
        Event::Press(2, id::HARMLESS) if end => vec![Act::End(0)],
        Event::Press(2, id::HARMLESS) => vec![page("waiting", 3), Act::BackToExcel],
        Event::Press(3, id::HARMLESS) => vec![page("close-early", 4)],
        Event::Press(4, id::ANSWER) => vec![Act::End(4)],
        _ => vec![],
    });
    assert_eq!(running.next(), "waiting");
    sleep(milliseconds(100)); // now it knows the workbook as it is
    running.pc.save("new");
    assert_eq!(running.next(), "busy comparing");
    running
}

#[test]
fn a_window_that_is_closed_in_the_middle_asks_its_question_afterwards() {
    let running = slow_comparison(false);
    running.mail.send(Mail::Close).unwrap();
    assert_eq!(running.next(), "BackToExcel");
    assert_eq!(
        running.next(),
        "close-early",
        "and never the list before it"
    );
    assert_eq!(running.next(), "Appear", "the window was hidden");
    running.mail.send(Mail::Close).unwrap(); // the person has clicked twice
    running.tell(press(4, id::ANSWER));
    assert_eq!(running.all(), ["Appear", "End(4)"]);
    let answers = running.heard();
    assert!(!answers.contains(&press(4, id::HARMLESS)), "{answers:?}"); // a question waits for the person
}

#[test]
fn a_window_that_is_closed_in_the_middle_can_simply_end() {
    let running = slow_comparison(true);
    running.mail.send(Mail::Close).unwrap();
    assert_eq!(running.all(), ["End(0)"]);
}

#[test]
fn a_wish_to_close_that_comes_too_late_counts_too() {
    let running = slow_comparison(false);
    assert_eq!(running.next(), "changed-3");
    assert_eq!(running.next(), "Appear");
    running.mail.send(Mail::Close).unwrap();
    assert_eq!(running.next(), "BackToExcel");
    assert_eq!(running.next(), "close-early");
}

#[test]
fn a_save_comes_before_a_click_on_the_old_list() {
    let running = slow_comparison(false);
    // while the session compares, the person saves once more and clicks on what stands there
    running.pc.save("newer");
    running.tell(press(1, id::MAIN));
    assert_eq!(running.next(), "changed-3");
    assert_eq!(running.next(), "Appear");
    assert_eq!(running.next(), "busy comparing");
    assert_eq!(running.next(), "changed-3");
    sleep(milliseconds(100));
    let saved = |data: &str| Event::Saved(data.into());
    let heard = running.heard();
    assert_eq!(
        heard[1..],
        [saved("new"), saved("newer"), press(1, id::MAIN)]
    );
}

#[test]
fn what_the_person_does_in_the_middle_of_the_work_is_heard_afterwards_in_its_order() {
    let running = slow_comparison(false);
    let done = [
        Event::Tick(1, true),
        Event::Select(1, 2),
        press(1, id::COPY),
    ];
    for event in done.clone() {
        running.tell(event);
    }
    assert_eq!(running.next(), "changed-3");
    sleep(milliseconds(100));
    assert_eq!(running.heard()[2..], done);
}

#[test]
fn a_save_that_was_faster_than_our_first_look_is_a_save_too() {
    let pc = Shared::new();
    pc.save("new");
    let running = Running::new(pc, Some("list.csv"), |event| match event {
        Event::Open(_) => vec![Act::Watch("list.csv.xlsx".into())],
        Event::Saved(_) => vec![page("changed-3", 1), Act::End(0)],
        _ => vec![],
    });
    assert_eq!(running.all(), ["changed-3", "End(0)"]);
}

/// On a PC without a free processor Windows needs seconds to say who has the workbook. In this time somebody opens it and closes it again.
#[test]
fn a_visit_that_is_over_before_windows_has_answered_counts_too() {
    let pc = Shared::new();
    pc.set_open(false);
    pc.0.lock().unwrap().asking = milliseconds(300);
    let running = Running::new(pc, Some("list.csv"), |event| match event {
        Event::Open(_) => vec![Act::Watch("list.csv.xlsx".into())],
        Event::Closed => vec![Act::End(0)],
        _ => vec![],
    });
    sleep(milliseconds(100));
    running.pc.set_open(true);
    sleep(milliseconds(50));
    running.pc.set_open(false);
    assert_eq!(running.next(), "End(0)");
}

#[test]
fn the_person_is_heard_however_long_windows_needs_for_its_answers() {
    let pc = Shared::new();
    pc.set_open(false);
    pc.0.lock().unwrap().asking = milliseconds(2200); // longer than from one look to the next
    let running = Running::new(pc, Some("list.csv"), |event| match event {
        Event::Open(_) => vec![Act::Watch("list.csv.xlsx".into())],
        Event::Press(1, id::HARMLESS) => vec![Act::End(4)],
        _ => vec![],
    });
    sleep(milliseconds(100));
    running.tell(press(1, id::HARMLESS));
    assert_eq!(running.next(), "End(4)");
}

#[test]
fn the_csv_is_looked_at_as_long_as_the_workbook_is_open() {
    let looks = Arc::new(Mutex::new(0));
    let counted = looks.clone();
    let running = Running::new(Shared::new(), Some("list.csv"), move |event| match event {
        Event::Open(_) => vec![Act::Watch("list.csv.xlsx".into())],
        Event::Look => {
            *counted.lock().unwrap() += 1;
            vec![]
        }
        _ => vec![Act::Forget, page("home", 2)],
    });
    sleep(milliseconds(1_100));
    running.tell(Event::Closed);
    assert_eq!(running.next(), "home");
    let count = *looks.lock().unwrap();
    assert!((3..=5).contains(&count), "{count} in five times 200 ms");
    sleep(milliseconds(500));
    assert_eq!(*looks.lock().unwrap(), count);
}

/// What the session hears after it has asked for Excel, in 400 ms.
fn after_opening(time: u64, error: Option<i32>) -> Vec<Event> {
    let pc = Shared::new();
    pc.0.lock().unwrap().opening = Some((milliseconds(time), error));
    let running = Running::new(pc, Some("list.csv"), |event| match event {
        Event::Open(_) => vec![Act::OpenInExcel("list.csv.xlsx".into())],
        _ => vec![],
    });
    sleep(milliseconds(400));
    assert_eq!(running.done(), ["Workbook(\"list.csv.xlsx\")"]);
    running.heard()[1..].to_vec()
}

#[test]
fn excel_may_be_slow_or_silent_or_not_there() {
    assert_eq!(after_opening(0, None), []);
    assert_eq!(after_opening(0, Some(1155)), [Event::NotOpened(1155)]);
    assert_eq!(after_opening(200, None), [Event::NoAnswer]);
    assert_eq!(
        after_opening(200, Some(5)),
        [Event::NoAnswer, Event::NotOpened(5)]
    );
}

#[test]
fn a_csv_that_another_window_has_is_shown_there() {
    for has_another_window in [true, false] {
        let pc = Shared::new();
        pc.0.lock().unwrap().has_another_window = has_another_window;
        let running = Running::new(pc, Some("list.csv"), |_| {
            vec![Act::GoTo("list.csv".into()), Act::End(0)]
        });
        let expected: &[&str] = match has_another_window {
            true => &["End(0)"],
            false => &["Say(StillOpen(\"list.csv\"))", "End(0)"],
        };
        assert_eq!(running.all(), expected);
        assert_eq!(running.done(), ["call list.csv"]);
    }
}

#[test]
fn a_folder_that_cannot_be_shown_is_no_secret() {
    let pc = Shared::new();
    pc.0.lock().unwrap().opening = Some((Duration::ZERO, Some(2)));
    let running = Running::new(pc, Some("list.csv"), |_| {
        vec![Act::ShowInFolder("list.csv".into())]
    });
    assert_eq!(running.next(), "Say(Windows(2))");
    assert_eq!(running.done(), ["FolderOf(\"list.csv\")"]);
}

#[test]
fn a_second_start_brings_the_workbook_and_then_us() {
    let running = Running::new(Shared::new(), None, |event| match event {
        Event::Open(_) => vec![Act::Watch("list.csv.xlsx".into())],
        _ => vec![],
    });
    assert_eq!([running.next(), running.next()], ["Language(Ar)", "first"]);
    running.mail.send(Mail::Summoned).unwrap();
    assert_eq!(running.next(), "Raise");
    assert_eq!(running.done(), [""; 0]);
    running.tell(Event::Open("list.csv".into()));
    running.mail.send(Mail::Summoned).unwrap();
    assert_eq!(running.next(), "Raise");
    assert_eq!(running.done(), ["bring list.csv.xlsx"]);
}
