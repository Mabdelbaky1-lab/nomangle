//! The second thread. It owns the session, keeps an eye on the workbook, and does everything that can take long. It knows neither Windows nor what the
//! session does, so a test plays both.

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use nomangle_flow::page::{Form, Page};
use nomangle_flow::session::{Act, Event};

use super::{Mail, Notice, Order};
use crate::trouble::INTERNAL_ERROR;
use crate::watch::{Content, Eyes, News, Watch};

/// The session, as far as this thread has to know it.
pub trait Mind {
    fn start(&mut self) -> Vec<Act>;
    fn on(&mut self, event: Event) -> Vec<Act>;
    fn busy(&self, event: &Event) -> Option<Page>;
    /// What it has read or written last of this workbook.
    fn known(&self, workbook: &Path) -> Option<Content>;
}

/// What this thread does on the PC beside the session.
pub trait Hands {
    type Eyes: Eyes;
    /// As long as somebody has it, it tells what happens in a folder.
    type Ear;
    /// The one path of a file, for a file that a person has given to us in any way.
    fn resolved(&self, file: PathBuf) -> PathBuf;
    fn eyes(&self, workbook: &Path) -> Self::Eyes;
    /// `None`: this folder tells nothing, and looking every two seconds has to do. `tell` comes from another thread and says whether the owner file is there
    /// in this moment, because we can be busy for seconds.
    fn ear(&self, workbook: &Path, tell: Box<dyn Fn(bool) + Send>) -> Option<Self::Ear>;
    /// Opens something as a double click does. It can take half a minute, so it gets a thread of its own.
    fn open(&self) -> Arc<dyn Fn(Opened) -> io::Result<()> + Send + Sync>;
    /// False: we cannot reach that window.
    fn call_the_other(&self, csv: &Path) -> bool;
    fn bring_to_the_front(&self, workbook: &Path);
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Opened {
    Workbook(PathBuf),
    /// The folder of this file, with the file selected.
    FolderOf(PathBuf),
    FolderOrText(PathBuf),
}

/// How long everything lasts. A test has less time.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    /// Work that takes longer is named in the window.
    pub busy: Duration,
    /// So long the program for the workbook may be silent.
    pub silent: Duration,
    /// So often the session looks whether the CSV is still the same.
    pub look: Duration,
}

impl Default for Pace {
    fn default() -> Pace {
        Pace {
            busy: Duration::from_secs(1),
            silent: Duration::from_secs(10),
            look: Duration::from_secs(2),
        }
    }
}

pub type Front = Arc<dyn Fn(Order) + Send + Sync>;

pub struct Worker<M, H: Hands> {
    pub mind: M,
    pub hands: H,
    front: Front,
    mailbox: Receiver<Mail>,
    /// Taken out of the mailbox already, and not done yet.
    waiting: VecDeque<Mail>,
    to_ourselves: Sender<Mail>,
    pace: Pace,
    start: Instant,
    page: Option<Shown>,
    watched: Option<Watched<H>>,
}

/// What has to be known about a page when the window is closed in the middle of the work.
#[derive(Clone, Copy)]
struct Shown {
    turn: u32,
    close: u16,
    asks: bool,
}

struct Watched<H: Hands> {
    workbook: PathBuf,
    eyes: H::Eyes,
    _ear: Option<H::Ear>,
    watch: Watch,
    next_look_at_the_csv: Duration,
}

/// The session has ended.
struct Over;

impl<M: Mind, H: Hands> Worker<M, H> {
    /// `mailbox`: both ends, because this thread sends itself what its own small threads find out.
    pub fn new(
        mind: M,
        hands: H,
        front: Front,
        mailbox: (Sender<Mail>, Receiver<Mail>),
        pace: Pace,
    ) -> Worker<M, H> {
        let (to_ourselves, mailbox) = mailbox;
        Worker {
            mind,
            hands,
            front,
            mailbox,
            waiting: VecDeque::new(),
            to_ourselves,
            pace,
            start: Instant::now(),
            page: None,
            watched: None,
        }
    }

    /// Until the session ends.
    pub fn run(mut self, file: Option<PathBuf>) {
        let mut is_over = match file {
            Some(file) => self.on(Event::Open(file), Instant::now()),
            None => {
                let acts = self.mind.start();
                self.do_all(acts)
            }
        };
        while is_over.is_ok() {
            is_over = match self.next() {
                Some(mail) => self.on_mail(mail),
                None => self.look_around(),
            };
        }
    }

    /// `None`: nothing came, and it is time to look. This has to come first: when the workbook was saved already, a click on "Write" was meant for a list
    /// that is old.
    fn next(&mut self) -> Option<Mail> {
        let until = self.watched.as_ref().map(Watched::next);
        let left = until.map(|until| until.saturating_sub(self.start.elapsed()));
        if left == Some(Duration::ZERO) {
            return None;
        }
        if let Some(mail) = self.waiting.pop_front() {
            return Some(mail);
        }
        match left {
            Some(left) => self.mailbox.recv_timeout(left).ok(),
            None => self.mailbox.recv().ok(), // never an error: we hold one end ourselves
        }
    }

    fn on_mail(&mut self, mail: Mail) -> Result<(), Over> {
        match mail {
            Mail::Event(event) => self.on(event, Instant::now()),
            Mail::Close => {
                let acts = self.closed(Vec::new());
                self.do_all(acts)
            }
            Mail::Stirred { owner_file } => {
                if let Some(watched) = &mut self.watched {
                    watched.watch.stir(self.start.elapsed(), owner_file);
                }
                Ok(())
            }
            Mail::Summoned => {
                if let Some(watched) = &self.watched {
                    self.hands.bring_to_the_front(&watched.workbook);
                }
                (self.front)(Order::Raise);
                Ok(())
            }
        }
    }

    fn look_around(&mut self) -> Result<(), Over> {
        let (now, begun) = (self.start.elapsed(), Instant::now());
        let Some(watched) = &mut self.watched else {
            return Ok(());
        };
        if now >= watched.watch.next() {
            let news = watched.watch.look(now, &watched.eyes);
            watched.watch.rest(begun.elapsed());
            match news {
                Some(News::Saved(data)) => return self.on(Event::Saved(data), begun),
                Some(News::Closed) => return self.on(Event::Closed, begun),
                None => {}
            }
        }
        if now >= watched.next_look_at_the_csv {
            watched.next_look_at_the_csv = now + self.pace.look;
            return self.on(Event::Look, begun);
        }
        Ok(())
    }

    /// `begun`: a large workbook needs a while only to be read, and the person has waited since then.
    fn on(&mut self, event: Event, begun: Instant) -> Result<(), Over> {
        let patience = self.pace.busy.saturating_sub(begun.elapsed());
        let busy = self
            .mind
            .busy(&event)
            .map(|page| (page, &self.front, patience));
        let (mind, hands) = (&mut self.mind, &self.hands);
        let acts = meanwhile(busy, || match event {
            Event::Open(file) => mind.on(Event::Open(hands.resolved(file))),
            event => mind.on(event),
        });
        let acts = match self.was_closed_meanwhile() {
            true => self.closed(acts),
            false => acts,
        };
        self.do_all(acts)
    }

    // ---- closed in the middle of the work ----

    fn was_closed_meanwhile(&mut self) -> bool {
        self.waiting.extend(self.mailbox.try_iter());
        let count = self.waiting.len();
        self.waiting.retain(|mail| *mail != Mail::Close);
        self.waiting.len() < count
    }

    /// The person could not know what comes next, only that this window has to go. So every page gets the answer that closes it, until one of them asks
    /// something or the session ends. Only the last page is shown.
    fn closed(&mut self, mut acts: Vec<Act>) -> Vec<Act> {
        const PAGES: usize = 3; // a list, the page behind it, and the question whether this is too early
        for _ in 0..PAGES {
            if let Some(page) = acts.iter().rev().find_map(shown_by) {
                self.page = Some(page);
            }
            match self.page {
                Some(page) if !page.asks && !acts.iter().any(is_the_end) => {
                    acts.extend(self.mind.on(Event::Press(page.turn, page.close)));
                }
                _ => break,
            }
        }
        let ends = acts.iter().any(is_the_end);
        let last = acts.iter().rposition(|act| shown_by(act).is_some());
        let mut at = 0..;
        acts.retain(|act| {
            let is_last = at.next() == last;
            match act {
                Act::Show(_) => is_last && !ends,
                Act::Appear => false,
                _ => true,
            }
        });
        if !ends {
            acts.push(Act::Appear); // the window is hidden, and nobody may be left with a program that is not seen
        }
        acts
    }

    // ---- acts ----

    fn do_all(&mut self, acts: Vec<Act>) -> Result<(), Over> {
        acts.into_iter().try_for_each(|act| self.act(act))
    }

    fn act(&mut self, act: Act) -> Result<(), Over> {
        if let Some(page) = shown_by(&act) {
            self.page = Some(page);
        }
        let order = match act {
            Act::OpenInExcel(workbook) => {
                self.open_in_excel(workbook);
                return Ok(());
            }
            Act::Watch(workbook) => {
                self.watched = Some(self.watch(workbook));
                return Ok(());
            }
            Act::Forget => {
                self.watched = None;
                return Ok(());
            }
            Act::ShowInFolder(file) => {
                self.open(Opened::FolderOf(file));
                return Ok(());
            }
            Act::ShowFolder(path) | Act::OpenText(path) => {
                self.open(Opened::FolderOrText(path));
                return Ok(());
            }
            Act::GoTo(csv) if self.hands.call_the_other(&csv) => return Ok(()),
            Act::GoTo(csv) => Order::Say(Notice::StillOpen(csv)),
            Act::End(code) => {
                (self.front)(Order::End(code));
                return Err(Over);
            }
            Act::Show(page) => Order::Show(page),
            Act::Appear => Order::Appear,
            Act::PickFile => Order::PickFile,
            Act::Copy(text) => Order::Copy(text),
            Act::Language(lang) => Order::Language(lang),
            Act::MoveTo(place) => Order::MoveTo(place),
            Act::BackToExcel => Order::BackToExcel,
            Act::Minimise => Order::Minimise,
        };
        (self.front)(order);
        Ok(())
    }

    fn watch(&self, workbook: PathBuf) -> Watched<H> {
        let now = self.start.elapsed();
        let mail = self.to_ourselves.clone();
        let tell = Box::new(move |owner_file| drop(mail.send(Mail::Stirred { owner_file })));
        Watched {
            eyes: self.hands.eyes(&workbook),
            _ear: self.hands.ear(&workbook, tell),
            watch: Watch::new(now, self.mind.known(&workbook)),
            next_look_at_the_csv: now + self.pace.look,
            workbook,
        }
    }

    /// Excel answers when it is ready. It can be busy for a long time, for example while the person is in the middle of a cell.
    fn open_in_excel(&self, workbook: PathBuf) {
        let (open, silent, mail) = (
            self.hands.open(),
            self.pace.silent,
            self.to_ourselves.clone(),
        );
        let tell = move |event| drop(mail.send(Mail::Event(event)));
        let complain = tell.clone();
        let started = in_the_background(move || {
            let (done, answer) = mpsc::channel();
            let opening =
                in_the_background(move || drop(done.send(open(Opened::Workbook(workbook)))));
            if let Err(error) = opening {
                return tell(Event::NotOpened(number_of(&error)));
            }
            let mut opened = answer.recv_timeout(silent);
            if opened.is_err() {
                tell(Event::NoAnswer);
                opened = answer.recv().map_err(|_| RecvTimeoutError::Disconnected);
            }
            if let Ok(Err(error)) = opened {
                tell(Event::NotOpened(number_of(&error)));
            }
        });
        if let Err(error) = started {
            complain(Event::NotOpened(number_of(&error)));
        }
    }

    fn open(&self, what: Opened) {
        let (open, front) = (self.hands.open(), self.front.clone());
        let complain =
            |front: &Front, error: &io::Error| front(Order::Say(Notice::Windows(number_of(error))));
        let started = in_the_background(move || {
            if let Err(error) = open(what) {
                complain(&front, &error);
            }
        });
        if let Err(error) = started {
            complain(&self.front, &error);
        }
    }
}

impl<H: Hands> Watched<H> {
    fn next(&self) -> Duration {
        self.watch.next().min(self.next_look_at_the_csv)
    }
}

/// Does the work, and shows the page when it takes longer than this time. Never after the end of the work: the next page may stand there already.
fn meanwhile<T>(busy: Option<(Page, &Front, Duration)>, work: impl FnOnce() -> T) -> T {
    let Some((page, front, patience)) = busy else {
        return work();
    };
    let (work_lasts, is_over) = mpsc::channel::<()>();
    thread::scope(|scope| {
        let show_it = move || {
            if is_over.recv_timeout(patience) == Err(RecvTimeoutError::Timeout) {
                front(Order::Busy(Box::new(page)));
            }
        };
        // Without this thread the person waits a little longer for the first word, and that is all
        let _ = thread::Builder::new().spawn_scoped(scope, show_it);
        let result = work();
        drop(work_lasts);
        result
    })
}

fn in_the_background(work: impl FnOnce() + Send + 'static) -> io::Result<()> {
    thread::Builder::new().spawn(work).map(drop)
}

fn number_of(error: &io::Error) -> i32 {
    error.raw_os_error().unwrap_or(INTERNAL_ERROR)
}

fn shown_by(act: &Act) -> Option<Shown> {
    let Act::Show(page) = act else { return None };
    Some(Shown {
        turn: page.turn,
        close: page.close,
        asks: page.form == Form::Question,
    })
}

fn is_the_end(act: &Act) -> bool {
    matches!(act, Act::End(_))
}

#[cfg(test)]
mod tests;
