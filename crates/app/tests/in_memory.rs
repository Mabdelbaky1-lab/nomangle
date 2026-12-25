//! The whole program without Windows: the second thread, the watcher, the real session and the engine, on the PC in memory. Somebody sits at it, works in
//! Excel, and presses what stands in our window. What only a real Windows can answer is tried in `tests/windows`.

#[path = "../../flow/tests/fake/mod.rs"]
mod fake;

use std::collections::VecDeque;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use nomangle_app::run::worker::{Hands, Mind, Opened, Pace, Worker};
use nomangle_app::run::{Mail, Order};
use nomangle_app::watch::{Content, Eyes, Outline, owner_files};
use nomangle_core::{Layout, Limits, Open, Table, write_workbook};
use nomangle_flow::page::{Page, id};
use nomangle_flow::session::{Act, Event, Session};
use nomangle_flow::world::Held;

use fake::{Break, DOCUMENTS, EXCEL, HOME, Hold, Pc, Program};

const CSV: &str = "C:/Users/Sara/Documents/products.csv";
const WORKBOOK: &str = "C:/Users/Sara/NoMangle/products.csv.xlsx";
const SHOP: &str =
    "no,name,price\r\n0417,Olive oil,3.00\r\n0418,Oat milk,4.00\r\n0419,Rye bread,5.00\r\n";

/// So long somebody waits for what must come.
const PATIENCE: Duration = Duration::from_secs(20);
/// The test has ended before the program.
const LEFT_ALONE: i32 = 99;

/// The oil costs 3.50.
fn dearer() -> String {
    SHOP.replace("3.00", "3.50")
}

/// The milk costs 4.50 too.
fn dearest() -> String {
    dearer().replace("4.00", "4.50")
}

fn pc_with_a_shop() -> Pc {
    let pc = Pc::new();
    pc.write(CSV, SHOP);
    pc
}

fn table(csv: &str) -> Table {
    let how = Open::First {
        system: None,
        letters: None,
        separator: None,
    };
    let table = Table::open(csv.into(), how, &Limits::default());
    table.map_err(|why| why.code()).unwrap()
}

/// The workbook of the shop when these rows stand in it now. She has made the first column wider too.
fn workbook(rows: &str) -> Vec<u8> {
    let typed = Table {
        sha256: table(SHOP).sha256,
        ..table(rows)
    };
    let wider = Layout {
        widths: vec![(0, 30.0)],
        ..Layout::default()
    };
    let mut book = Cursor::new(Vec::new());
    write_workbook(&typed, "products", &wider, &mut book).unwrap();
    book.into_inner()
}

// ---- the PC, as the second thread sees it

type Deed = Box<dyn FnOnce(&Pc) + Send>;

/// What people and other programs do. The PC belongs to the second thread, so all of it waits here until that one looks around.
#[derive(Clone, Default)]
struct Deeds {
    waiting: Arc<Mutex<VecDeque<Deed>>>,
    /// As that thread has seen it last. The news of this folder only say when to look.
    owner_file: Arc<AtomicBool>,
    excel_was_seen: Arc<AtomicBool>,
}

impl Deeds {
    fn add(&self, deed: impl FnOnce(&Pc) + Send + 'static) {
        let mut deeds = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        deeds.push_back(Box::new(deed));
    }
    fn next(&self) -> Option<Deed> {
        let mut deeds = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        deeds.pop_front()
    }
}

struct Seen {
    pc: Pc,
    deeds: Deeds,
    workbook: PathBuf,
}

impl Eyes for Seen {
    fn outline(&self) -> Option<Outline> {
        while let Some(deed) = self.deeds.next() {
            deed(&self.pc);
        }
        let file = self.pc.about(&self.workbook)?;
        Some(Outline {
            size: file.data.len() as u64,
            changed: file.exact,
            number: 0,
        })
    }
    fn read(&self) -> io::Result<Vec<u8>> {
        let data = self.pc.read(&self.workbook);
        data.ok_or_else(|| io::ErrorKind::NotFound.into())
    }
    fn owner_file(&self) -> bool {
        let files = owner_files(&self.workbook);
        let is_there = files.iter().any(|file| self.pc.about(file).is_some());
        self.deeds.owner_file.store(is_there, Ordering::Relaxed);
        if is_there && self.held() == Held::Yes {
            self.deeds.excel_was_seen.store(true, Ordering::Relaxed);
        }
        is_there
    }
    fn held(&self) -> Held {
        let file = self.pc.about(&self.workbook);
        match file.is_some_and(|file| file.open_in.is_some()) {
            true => Held::Yes,
            false => Held::No,
        }
    }
}

struct OnThisPc {
    pc: Pc,
    deeds: Deeds,
}

impl Hands for OnThisPc {
    type Eyes = Seen;
    type Ear = ();

    fn resolved(&self, file: PathBuf) -> PathBuf {
        file
    }
    fn eyes(&self, workbook: &Path) -> Seen {
        Seen {
            pc: self.pc.clone(),
            deeds: self.deeds.clone(),
            workbook: workbook.into(),
        }
    }
    fn ear(&self, _: &Path, _: Box<dyn Fn(bool) + Send>) -> Option<()> {
        None // `Person::does` says it when something happens
    }
    fn open(&self) -> Arc<dyn Fn(Opened) -> io::Result<()> + Send + Sync> {
        let deeds = self.deeds.clone();
        Arc::new(move |what| {
            if let Opened::Workbook(workbook) = what {
                deeds.add(move |pc| {
                    pc.open(&workbook, EXCEL, Hold::Firm);
                    pc.write(&owner_files(&workbook)[0], "Sara");
                });
            }
            Ok(())
        })
    }
    fn call_the_other(&self, _: &Path) -> bool {
        true
    }
    fn bring_to_the_front(&self, _: &Path) {}
}

struct Ours {
    pc: Pc,
    session: Session<Program>,
    is_alone: Arc<AtomicBool>,
}

impl Mind for Ours {
    fn start(&mut self) -> Vec<Act> {
        self.session.start()
    }
    fn on(&mut self, event: Event) -> Vec<Act> {
        match self.is_alone.load(Ordering::Relaxed) {
            true => vec![Act::End(LEFT_ALONE)],
            false => self.session.on(event),
        }
    }
    fn busy(&self, event: &Event) -> Option<Page> {
        self.session.busy(event)
    }
    /// Nobody is faster on this PC than the first look, so this is what the session has read.
    fn known(&self, workbook: &Path) -> Option<Content> {
        self.pc.read(workbook).map(|data| Content::of(&data))
    }
}

// ---- the person in front of it

struct Person {
    mail: Sender<Mail>,
    orders: Receiver<Order>,
    deeds: Deeds,
    page: Page,
    is_alone: Arc<AtomicBool>,
}

/// One start of our program for the CSV, and what somebody does with it. -> `None`: the power has gone in the middle
fn start(pc: &Pc, work: impl FnOnce(&mut Person) + Send) -> Option<()> {
    let (mail, mailbox) = channel();
    let (out, orders) = channel();
    let (deeds, is_alone) = (Deeds::default(), Arc::new(AtomicBool::new(false)));
    let mut person = Person {
        mail: mail.clone(),
        orders,
        deeds: deeds.clone(),
        page: Page::default(),
        is_alone: is_alone.clone(),
    };
    thread::scope(|scope| {
        scope.spawn(move || work(&mut person));
        pc.run(|world| {
            let session = Session::new(world, None);
            let pc = pc.clone();
            let mind = Ours {
                pc: pc.clone(),
                session,
                is_alone,
            };
            let front = Arc::new(move |order| drop(out.send(order)));
            let hands = OnThisPc { pc, deeds };
            let worker = Worker::new(mind, hands, front, (mail, mailbox), Pace::default());
            worker.run(Some(CSV.into()));
        })
    })
}

impl Drop for Person {
    /// Also when a test has failed: nobody waits for somebody who is gone.
    fn drop(&mut self) {
        self.is_alone.store(true, Ordering::Relaxed);
        let _ = self.mail.send(Mail::Event(Event::Look));
    }
}

impl Person {
    /// The name of the next page, or the number with which the program ends. `None`: it is gone without a word.
    fn sees(&mut self) -> Option<String> {
        loop {
            match self.orders.recv_timeout(PATIENCE) {
                Ok(Order::Show(page)) => {
                    self.page = *page;
                    return Some(self.page.name.into());
                }
                Ok(Order::End(code)) => return Some(format!("the end {code}")),
                Ok(_) => {}
                Err(_) => return None,
            }
        }
    }

    #[track_caller]
    fn must_see(&mut self, names: &[&str]) {
        for name in names {
            assert_eq!(self.sees().as_deref(), Some(*name));
        }
    }

    fn presses(&self, id: u16) {
        self.mail
            .send(Mail::Event(Event::Press(self.page.turn, id)))
            .unwrap();
    }

    fn ticks_the_box(&self) {
        let ticked = Event::Tick(self.page.turn, true);
        self.mail.send(Mail::Event(ticked)).unwrap();
    }

    /// Something happens on this PC. Afterwards it has happened.
    fn does<T: Send + 'static>(&self, deed: impl FnOnce(&Pc) -> T + Send + 'static) -> T {
        let (done, answer) = channel();
        self.deeds.add(move |pc| drop(done.send(deed(pc))));
        let owner_file = self.deeds.owner_file.load(Ordering::Relaxed);
        self.mail.send(Mail::Stirred { owner_file }).unwrap();
        answer.recv_timeout(PATIENCE).unwrap()
    }

    /// She can only close what is there, and Excel opens in a thread of its own. The small file alone says nothing: after a power cut the old one is still
    /// there. So she waits until our program has seen that Excel has the workbook.
    fn waits_for_excel(&self) {
        let end = Instant::now() + PATIENCE;
        while !self.deeds.excel_was_seen.load(Ordering::Relaxed) {
            assert!(Instant::now() < end, "Excel has not come");
            self.does(|_| ());
        }
    }

    /// She presses "Save" in Excel, and these rows stand there.
    fn saves(&self, rows: &str) {
        let workbook = workbook(rows);
        self.does(move |pc| pc.save_in_excel(WORKBOOK, workbook));
    }

    fn closes_excel(&self) {
        self.waits_for_excel();
        self.does(closes_excel);
    }

    fn closes_excel_and_deletes_the_workbook(&self) {
        self.waits_for_excel();
        self.does(|pc| {
            closes_excel(pc);
            pc.delete(WORKBOOK);
        });
    }

    fn reads(&self, file: &'static str) -> String {
        self.does(move |pc| text(pc, file))
    }
}

fn closes_excel(pc: &Pc) {
    pc.close(WORKBOOK);
    pc.delete(&owner_files(Path::new(WORKBOOK))[0]);
}

fn text(pc: &Pc, file: &str) -> String {
    String::from_utf8(pc.read(file).unwrap()).unwrap()
}

/// What the log says, without the times.
fn log(pc: &Pc) -> Vec<String> {
    let log = text(pc, &format!("{HOME}/log.txt"));
    log.lines().map(|line| line[20..].to_owned()).collect()
}

// ---- one day

#[test]
fn what_she_saves_goes_into_the_csv_and_the_program_ends_with_excel() {
    let pc = pc_with_a_shop();
    start(&pc, |sara| {
        sara.must_see(&["waiting"]);
        sara.saves(SHOP);
        sara.must_see(&["same"]);
        sara.saves(&dearer());
        sara.must_see(&["changed-3"]);
        assert_eq!(sara.reads(CSV), SHOP, "nobody has said yes");
        sara.presses(id::MAIN);
        sara.must_see(&["written"]);
        assert_eq!(sara.reads(CSV), dearer());
        sara.saves(SHOP);
        sara.must_see(&["changed-3"]);
        sara.presses(id::MAIN);
        sara.must_see(&["written"]);
        assert_eq!(sara.reads(CSV), SHOP);
        sara.closes_excel();
        sara.must_see(&["the end 0"]);
    });
    assert_eq!(pc.list(DOCUMENTS), ["products.csv"]);
    let changes = "changes changed=1 added=0 removed=0 unclear=0";
    assert_eq!(
        log(&pc)[1..],
        ["nothing", changes, "written", changes, "written"]
    );
}

/// She ticks "Always write this file" and presses the button before the window has answered.
#[test]
fn with_the_box_ticked_a_save_is_written_without_a_question() {
    let pc = pc_with_a_shop();
    start(&pc, |sara| {
        sara.must_see(&["waiting"]);
        sara.saves(&dearer());
        sara.must_see(&["changed-3"]);
        sara.ticks_the_box();
        sara.presses(id::MAIN);
        sara.must_see(&["changed-3", "written"]);
        assert_eq!(sara.reads(CSV), dearer());
        for rows in [dearest(), SHOP.into(), dearer()] {
            sara.saves(&rows);
            sara.must_see(&["written"]);
            assert_eq!(sara.reads(CSV), rows);
        }
        sara.closes_excel();
        sara.must_see(&["the end 0"]);
    });
    assert_eq!(pc.list(DOCUMENTS), ["products.csv"]);
}

/// The click was meant for the list that stood there. What stands in the workbook now, she has not seen.
#[test]
fn a_save_while_the_last_one_is_compared_makes_the_click_on_the_first_list_too_late() {
    let pc = pc_with_a_shop();
    let second = workbook(&dearest());
    start(&pc, |sara| {
        sara.must_see(&["waiting"]);
        sara.does(move |pc| {
            pc.before("read products.csv", move |pc| {
                pc.save_in_excel(WORKBOOK, &second);
            });
        });
        sara.saves(&dearer());
        sara.must_see(&["changed-3"]);
        sara.presses(id::MAIN);
        sara.must_see(&["changed-3"]);
        assert_eq!(sara.reads(CSV), SHOP);
        sara.presses(id::MAIN);
        sara.must_see(&["written"]);
        assert_eq!(sara.reads(CSV), dearest());
        sara.closes_excel();
        sara.must_see(&["the end 0"]);
    });
    assert_eq!(pc.list(DOCUMENTS), ["products.csv"]);
}

#[test]
fn a_save_in_the_middle_of_the_writing_is_the_next_list() {
    let moments = ["read products.csv", "swap products.csv", "append log.txt"];
    thread::scope(|scope| {
        for step in moments {
            scope.spawn(move || saves_while_it_is_written(step));
        }
    });
}

fn saves_while_it_is_written(step: &'static str) {
    let pc = pc_with_a_shop();
    let second = workbook(&dearest());
    start(&pc, |sara| {
        sara.must_see(&["waiting"]);
        sara.saves(&dearer());
        sara.must_see(&["changed-3"]);
        sara.does(move |pc| pc.before(step, move |pc| pc.save_in_excel(WORKBOOK, &second)));
        sara.presses(id::MAIN);
        sara.must_see(&["written", "changed-3"]);
        assert_eq!(sara.reads(CSV), dearer(), "{step}: what she has agreed to");
        sara.presses(id::MAIN);
        sara.must_see(&["written"]);
        assert_eq!(sara.reads(CSV), dearest(), "{step}");
    });
}

#[test]
fn a_csv_that_somebody_else_has_written_is_not_written_over() {
    const THEIRS: &str = "no,name,price\r\n0417,Olive oil,9.99\r\n";
    let pc = pc_with_a_shop();
    start(&pc, |sara| {
        sara.must_see(&["waiting"]);
        sara.saves(&dearer());
        sara.must_see(&["changed-3"]);
        sara.does(|pc| pc.write(CSV, THEIRS));
        sara.presses(id::MAIN);
        sara.must_see(&["conflict"]);
        assert_eq!(sara.reads(CSV), THEIRS);
        sara.presses(id::ANSWER);
        sara.must_see(&["written"]);
        sara.closes_excel();
        sara.must_see(&["the end 0"]);
    });
    assert_eq!(text(&pc, CSV), THEIRS);
    let files = pc.list(DOCUMENTS);
    let second = files.iter().find(|name| *name != "products.csv").unwrap();
    assert_eq!(files.len(), 2, "{files:?}");
    assert_eq!(text(&pc, &format!("{DOCUMENTS}/{second}")), dearer());
}

#[test]
fn without_its_workbook_the_program_ends_and_a_list_on_the_screen_stays() {
    let pc = pc_with_a_shop();
    start(&pc, |sara| {
        sara.must_see(&["waiting"]);
        sara.closes_excel_and_deletes_the_workbook();
        sara.must_see(&["the end 0"]);
    });
    assert_eq!(text(&pc, CSV), SHOP);

    start(&pc, |sara| {
        sara.must_see(&["waiting"]);
        sara.saves(&dearer());
        sara.must_see(&["changed-3"]);
        sara.closes_excel_and_deletes_the_workbook();
        thread::sleep(Duration::from_secs(5)); // until it is certain that nobody has the workbook open
        sara.presses(id::MAIN);
        sara.must_see(&["written"]);
        sara.presses(id::HARMLESS);
        sara.must_see(&["the end 0"]);
    });
    assert_eq!(text(&pc, CSV), dearer());
    assert_eq!(pc.list(DOCUMENTS), ["products.csv"]);
}

/// The window is gone at once, and comes back only for a question.
#[test]
fn whoever_closes_the_window_in_the_middle_of_a_comparison_is_asked_once() {
    let pc = pc_with_a_shop();
    start(&pc, |sara| {
        sara.must_see(&["waiting"]);
        let mail = sara.mail.clone();
        sara.does(move |pc| {
            pc.before("read products.csv", move |_| {
                mail.send(Mail::Close).unwrap()
            });
        });
        sara.saves(&dearer());
        sara.must_see(&["close-early"]);
        sara.presses(id::HARMLESS);
        sara.must_see(&["waiting"]);
        sara.closes_excel();
        sara.must_see(&["close-unwritten"]);
        sara.presses(id::MAIN);
        sara.must_see(&["written"]);
    });
    assert_eq!(text(&pc, CSV), dearer());
}

/// The CSV has lost its name in the middle of the swap, and the PC is off.
#[test]
fn after_a_power_cut_the_next_start_repairs_the_csv_and_goes_on() {
    let pc = pc_with_a_shop();
    let end = start(&pc, |sara| {
        sara.must_see(&["waiting"]);
        sara.saves(&dearer());
        sara.must_see(&["changed-3"]);
        sara.does(|pc| pc.at("swap products.csv", Break::Gone));
        sara.presses(id::MAIN);
        assert_eq!(sara.sees(), None);
    });
    assert_eq!((end, pc.read(CSV)), (None, None));
    pc.switch_on();
    start(&pc, |sara| {
        sara.must_see(&["again"]);
        assert_eq!(sara.page.lines.len(), 1);
        sara.presses(id::ANSWER);
        sara.must_see(&["changed-3"]);
        sara.presses(id::MAIN);
        sara.must_see(&["written"]);
        sara.closes_excel();
        sara.must_see(&["the end 0"]);
    });
    assert_eq!(text(&pc, CSV), dearer());
    assert_eq!(pc.list(DOCUMENTS), ["products.csv"]);
}
