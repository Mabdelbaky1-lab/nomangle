//! The thread of the window. It passes on what the person does, and does what the session orders, one after the other. It never waits for the session.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use nomangle_flow::page::Page;
use nomangle_flow::reasons;
use nomangle_flow::texts::Words;
use nomangle_flow::world::Lang;
use windows::Win32::Foundation::HWND;

use super::front::{Front, Step};
use super::{Mail, Notice, Order};
use crate::command::MOST_WINDOWS;
use crate::kit::face::{Face, Said};
use crate::kit::plain::{self, Plain};
use crate::kit::window::{Caller, Fixed, Window};
use crate::trouble::INTERNAL_ERROR;
use crate::{clipboard, region, shell};

/// Nobody could show anything at all.
const NO_WINDOW: i32 = 3;

/// What the thread of the session gets: the way to the window, and its own mail.
pub struct Wires {
    /// `None`: only the plain window is there.
    pub window: Option<isize>,
    pub front: super::worker::Front,
    pub mailbox: (Sender<Mail>, Receiver<Mail>),
}

/// Orders of the session that nobody has done yet.
#[derive(Clone, Default)]
struct Orders(Arc<Mutex<VecDeque<Order>>>);

impl Orders {
    /// A thread that died in the middle of `push_back` leaves a queue that is still whole.
    fn queue<T>(&self, use_it: impl FnOnce(&mut VecDeque<Order>) -> T) -> T {
        use_it(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
    fn next(&self) -> Option<Order> {
        self.queue(VecDeque::pop_front)
    }
}

pub struct Desk {
    face: RefCell<Option<Rc<dyn Face>>>,
    front: Cell<Front>,
    orders: Orders,
    mail: Sender<Mail>,
    lang: Cell<Lang>,
    /// What stands behind `--lang`, also for the windows that this one opens.
    wish: Option<Lang>,
    /// An order is being done. Boxes and dialogs of Windows keep the messages of the window going meanwhile, and the next order has to wait for them.
    is_at_work: Cell<bool>,
    code: Cell<Option<i32>>,
}

/// Opens the window and starts the thread of the session. `others`: files that get a window of their own. `left_out`: so many more get none.
/// -> the number with which the program ends
pub fn run(
    wish: Option<Lang>,
    others: Vec<PathBuf>,
    left_out: usize,
    session: impl FnOnce(Wires) + Send + 'static,
) -> i32 {
    let mailbox = channel();
    let desk = Desk::new(wish, mailbox.0.clone());
    let ours = Window::open(desk.lang.get(), Fixed::default(), hears(&desk)).ok();
    works(&desk, ours, (others, left_out), mailbox, session)
}

/// `ours`: without it the plain window does the work.
fn works(
    desk: &Rc<Desk>,
    ours: Option<Rc<Window>>,
    (others, left_out): (Vec<PathBuf>, usize),
    mailbox: (Sender<Mail>, Receiver<Mail>),
    session: impl FnOnce(Wires) + Send + 'static,
) -> i32 {
    let wires = Wires {
        window: ours.as_ref().map(|window| window.handle().0 as isize),
        front: desk.front_for(ours.as_ref().map(|window| window.caller())),
        mailbox,
    };
    if let Err(error) = thread::Builder::new().spawn(move || session(wires)) {
        desk.says(&Notice::Windows(number_of(&error)));
        return NO_WINDOW;
    }
    if let Some(window) = &ours {
        desk.sits_at(window.clone()); // now, because a box about the others may hear the first call already
    }
    desk.starts_for(others);
    desk.leaves_out(left_out);
    if let Some(window) = ours {
        window.run();
    }
    if desk.code.get().is_none() {
        let window = Plain::new(desk.lang.get(), hears(desk));
        desk.sits_at(window.clone());
        let _ = window.run(); // an error is a window that was never seen, and then there is no number either
    }
    if desk.code.get().is_none() {
        let words = Words(desk.lang.get());
        plain::say(HWND::default(), words, &words.t("no.unexpected", &[]));
    }
    desk.face.take(); // the window has the desk and the desk has the window
    desk.code.get().unwrap_or(NO_WINDOW)
}

fn hears(desk: &Rc<Desk>) -> impl Fn(Said) + 'static + use<> {
    let desk = desk.clone();
    move |said| desk.hears(said)
}

impl Desk {
    fn new(wish: Option<Lang>, mail: Sender<Mail>) -> Rc<Desk> {
        Rc::new(Desk {
            face: RefCell::default(),
            front: Cell::default(),
            orders: Orders::default(),
            mail,
            lang: Cell::new(wish.unwrap_or_else(region::language)),
            wish,
            is_at_work: Cell::new(false),
            code: Cell::new(None),
        })
    }

    fn front_for(&self, caller: Option<Caller>) -> super::worker::Front {
        let orders = self.orders.clone();
        Arc::new(move |order| {
            orders.queue(|queue| queue.push_back(order));
            if let Some(caller) = caller {
                caller.call(); // the plain window looks by itself, five times a second
            }
        })
    }

    fn sits_at(&self, face: Rc<dyn Face>) {
        self.face.replace(Some(face));
    }

    fn face(&self) -> Option<Rc<dyn Face>> {
        self.face.borrow().clone()
    }

    fn handle(&self) -> HWND {
        self.face().map_or(HWND::default(), |face| face.handle())
    }

    // ---- what the person does ----

    fn hears(&self, said: Said) {
        match said {
            Said::Event(event) => self.goes(self.front.get().hears(event)),
            Said::Dropped(files) => self.takes(files),
            Said::Called => self.does_what_was_ordered(),
            Said::Summoned => {
                if let Some(face) = self.face() {
                    face.come_to_the_front();
                }
                self.goes(vec![Step::Tell(Mail::Summoned)]);
            }
        }
    }

    fn takes(&self, files: Vec<PathBuf>) {
        let mut front = self.front.get();
        let steps = front.takes(files);
        self.front.set(front);
        self.goes(steps);
    }

    fn goes(&self, steps: Vec<Step>) {
        for step in steps {
            match step {
                Step::Tell(mail) => {
                    let _ = self.mail.send(mail); // the session has ended, and its last order is on the way
                }
                Step::Hide => {
                    if let Some(face) = self.face() {
                        face.hide();
                    }
                }
                Step::StartFor(files) => self.starts_for(files),
                Step::LeaveOut(files) => self.leaves_out(files),
                Step::End(code) => self.ends_with(code),
            }
        }
    }

    fn leaves_out(&self, files: usize) {
        if files > 0 {
            self.says(&Notice::LeftOut(files));
        }
    }

    /// This program once more for each of them.
    fn starts_for(&self, files: Vec<PathBuf>) {
        let lang = self.wish.map(|lang| match lang {
            Lang::En => ["--lang", "en"],
            Lang::Ar => ["--lang", "ar"],
        });
        let start = |file: PathBuf| {
            let mut program = Command::new(std::env::current_exe()?);
            program.args(lang.iter().flatten()).arg("--").arg(file);
            program.spawn().map(drop)
        };
        if let Err(error) = files.into_iter().try_for_each(start) {
            self.says(&Notice::Windows(number_of(&error)));
        }
    }

    fn ends_with(&self, code: i32) {
        self.code.set(Some(code));
        if let Some(face) = self.face() {
            face.close();
        }
    }

    // ---- what the session orders ----

    fn does_what_was_ordered(&self) {
        if self.is_at_work.replace(true) {
            return;
        }
        // First the window and then an order: one that is taken without a window would be lost
        while self.code.get().is_none()
            && let Some(face) = self.face().filter(|face| face.is_ready())
            && let Some(order) = self.orders.next()
        {
            self.does(&*face, order);
        }
        self.is_at_work.set(false);
    }

    fn does(&self, face: &dyn Face, order: Order) {
        match order {
            Order::Show(page) => self.shows(face, Rc::from(page), false),
            Order::Busy(page) => self.shows(face, Rc::from(page), true),
            Order::Say(notice) => self.says(&notice),
            Order::Language(lang) => {
                self.lang.set(lang);
                face.speak(lang);
            }
            Order::MoveTo(place) => face.move_to(place),
            Order::Appear => face.appear(),
            Order::Raise => face.raise(),
            Order::BackToExcel => face.back_to_the_other_program(),
            Order::Minimise => face.minimise(),
            Order::PickFile => self.picks_a_file(face),
            Order::Copy(text) => {
                if !clipboard::copy(face.handle(), &text, self.lang.get() == Lang::Ar) {
                    self.says(&Notice::NotCopied);
                }
            }
            Order::End(code) => self.ends_with(code),
        }
    }

    fn shows(&self, face: &dyn Face, page: Rc<Page>, is_busy: bool) {
        let mut front = self.front.get();
        front.shows(&page, is_busy);
        self.front.set(front);
        if face.show(page.clone()).is_err() {
            // The plain window goes on with this page as soon as the loop of this one has ended
            let again = Box::new(Rc::unwrap_or_clone(page));
            let again = match is_busy {
                true => Order::Busy(again),
                false => Order::Show(again),
            };
            self.orders.queue(|queue| queue.push_front(again));
            self.face.take();
            face.close();
        }
    }

    fn picks_a_file(&self, face: &dyn Face) {
        match shell::choose_csv(face.handle(), self.lang.get()) {
            Ok(file) => self.takes(file.into_iter().collect()),
            Err(error) => self.says(&Notice::Windows(number_of(&error))),
        }
    }

    fn says(&self, notice: &Notice) {
        let words = Words(self.lang.get());
        let text = match notice {
            Notice::StillOpen(csv) => {
                let name = csv.file_name().unwrap_or(csv.as_os_str());
                words.t("remove.open", &[("file", &reasons::path(name.as_ref()))])
            }
            Notice::Windows(number) => reasons::windows(words, *number),
            Notice::NotCopied => reasons::not_copied(words),
            Notice::LeftOut(files) => reasons::too_many(words, MOST_WINDOWS, *files),
        };
        plain::say(self.handle(), words, &text);
    }
}

fn number_of(error: &io::Error) -> i32 {
    error.raw_os_error().unwrap_or(INTERNAL_ERROR)
}

#[cfg(test)]
mod tests;
