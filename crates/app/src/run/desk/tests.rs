//! Both windows with a session that a test plays on the second thread: it orders pages, presses what is on them, and reads its mail.
//! No test gives files to `works` or drops several of them: this program would start once more for each, and here this program is the tests.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::time::Duration;

use nomangle_flow::page::id;
use nomangle_flow::pages;
use nomangle_flow::samples;
use nomangle_flow::session::Event;
use windows::Win32::Foundation::{E_FAIL, LPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::TDM_CLICK_BUTTON;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::*;
use crate::kit::draw::as_a_sentence;
use crate::kit::win32::{first_window, send, text_of};
use crate::testing::Screen;

/// Ordered when the part of a test is over, so that the thread of the window never waits for ever. Any other end that the test has ordered comes first.
const OVER: i32 = 99;

struct Player {
    front: super::super::worker::Front,
    mail: Receiver<Mail>,
    /// The thread of the window.
    thread: u32,
}

fn play(with_ours: bool, part: impl FnOnce(&Player) + Send + 'static) -> i32 {
    let _screen = Screen::mine(60);
    let mailbox = channel();
    let desk = Desk::new(Some(Lang::En), mailbox.0.clone());
    let ours = with_ours.then(|| Window::open(Lang::En, Fixed::default(), hears(&desk)).unwrap());
    // SAFETY: asks for a number
    let thread = unsafe { GetCurrentThreadId() };
    let (tell, told) = channel();
    let code = works(&desk, ours, (Vec::new(), 0), mailbox, move |wires| {
        let player = Player {
            front: wires.front,
            mail: wires.mailbox.1,
            thread,
        };
        let answer = catch_unwind(AssertUnwindSafe(|| {
            assert_eq!(wires.window.is_some(), with_ours);
            part(&player);
        }));
        player.orders(Order::End(OVER));
        let _ = tell.send(answer);
    });
    if let Err(mistake) = told.recv().unwrap() {
        resume_unwind(mistake);
    }
    code
}

fn sample(name: &str) -> Page {
    samples::page(name, Lang::En).unwrap()
}

impl Player {
    fn orders(&self, order: Order) {
        (self.front)(order);
    }

    /// -> the window with this page, as soon as its buttons count
    fn shows(&self, page: &Page) -> HWND {
        self.orders(Order::Show(Box::new(page.clone())));
        let window = self.window(&page.title);
        thread::sleep(Duration::from_millis(1200));
        window
    }

    /// The window of the other thread that can be seen and has this title, in either language.
    fn window(&self, title: &str) -> HWND {
        let titles = Lang::ALL.map(|lang| as_a_sentence(title, lang));
        for _ in 0..200 {
            let fits = |window| {
                // SAFETY: asks for numbers
                let (thread, is_seen) = unsafe {
                    (
                        GetWindowThreadProcessId(window, None),
                        IsWindowVisible(window).as_bool(),
                    )
                };
                thread == self.thread && is_seen && titles.contains(&text_of(window))
            };
            if let Some(window) = first_window(fits) {
                return window;
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("no window with the title {title}");
    }

    /// Without the news that the window is in front.
    fn hears(&self) -> Mail {
        loop {
            match self.mail.recv_timeout(Duration::from_secs(10)).unwrap() {
                Mail::Event(Event::Look) => {}
                other => return other,
            }
        }
    }
}

fn pressed(page: &Page, number: u16) -> Mail {
    Mail::Event(Event::Press(page.turn, number))
}

fn press(window: HWND, number: u16) {
    send(window, WM_COMMAND, number.into(), 0);
}

fn press_in_a_box(window: HWND, number: u16) {
    send(window, TDM_CLICK_BUTTON.0 as u32, number.into(), 0);
}

fn press_the_x(window: HWND) {
    // SAFETY: a message without anything in it. A box answers it only when it is over, so nobody can wait for the answer
    unsafe { PostMessageW(Some(window), WM_CLOSE, Default::default(), LPARAM(0)) }.unwrap();
}

#[test]
fn a_session_shows_its_pages_and_ends_the_program_with_its_number() {
    let code = play(true, |player| {
        let first = sample("first");
        press(player.shows(&first), id::SAMPLE);
        assert_eq!(player.hears(), pressed(&first, id::SAMPLE));
        let ask = sample("ask");
        let window = player.shows(&ask);
        press(window, id::ANSWER + 1);
        assert_eq!(player.hears(), pressed(&ask, id::ANSWER + 1));
        press_the_x(window);
        assert_eq!(player.hears(), pressed(&ask, ask.close));
        player.orders(Order::End(4));
    });
    assert_eq!(code, 4);
}

#[test]
fn the_plain_window_does_the_same_work() {
    let code = play(false, |player| {
        let first = sample("first");
        press_in_a_box(player.shows(&first), id::SAMPLE);
        assert_eq!(player.hears(), pressed(&first, id::SAMPLE));
        let ask = sample("ask");
        let window = player.shows(&ask);
        press_in_a_box(window, id::ANSWER + 1);
        assert_eq!(player.hears(), pressed(&ask, id::ANSWER + 1));
        press_the_x(window);
        assert_eq!(player.hears(), pressed(&ask, ask.close));
        player.orders(Order::Language(Lang::Ar));
        let done = samples::page("written", Lang::Ar).unwrap();
        press_in_a_box(player.shows(&done), id::MINIMISE);
        assert_eq!(player.hears(), pressed(&done, id::MINIMISE));
        player.orders(Order::End(4));
    });
    assert_eq!(code, 4);
}

#[test]
fn the_x_ends_the_program_while_a_file_is_being_opened_and_the_session_is_not_asked() {
    for with_ours in [true, false] {
        let code = play(with_ours, |player| {
            let opening = pages::opening(Words(Lang::En), "list.csv", false);
            player.orders(Order::Busy(Box::new(opening.clone())));
            let window = player.window(&opening.title);
            thread::sleep(Duration::from_millis(500));
            press_the_x(window);
            let known = player.mail.recv_timeout(Duration::from_secs(2));
            assert!(matches!(known, Err(_) | Ok(Mail::Event(Event::Look))));
        });
        assert_eq!(code, 2, "with our window: {with_ours}");
    }
}

#[test]
fn a_box_keeps_the_next_order_waiting() {
    let code = play(true, |player| {
        let page = sample("waiting");
        player.shows(&page);
        player.orders(Order::Say(Notice::Windows(5)));
        player.orders(Order::End(0));
        let the_box = player.window(&Words(Lang::En).app());
        thread::sleep(Duration::from_millis(500));
        player.window(&page.title);
        press_the_x(the_box);
    });
    assert_eq!(code, 0);
}

/// Our window on a day on which Windows has no room for another control.
#[derive(Default)]
struct Broken {
    is_closed: Cell<bool>,
}

impl Face for Broken {
    fn handle(&self) -> HWND {
        HWND::default()
    }
    fn show(&self, _: Rc<Page>) -> windows::core::Result<()> {
        Err(E_FAIL.into())
    }
    fn close(&self) {
        self.is_closed.set(true);
    }
    fn speak(&self, _: Lang) {}
    fn move_to(&self, _: nomangle_flow::folder::Place) {}
    fn appear(&self) {}
    fn raise(&self) {}
    fn come_to_the_front(&self) {}
    fn hide(&self) {}
    fn back_to_the_other_program(&self) {}
    fn minimise(&self) {}
}

#[test]
fn a_page_that_our_window_cannot_show_waits_for_the_plain_one() {
    let desk = Desk::new(Some(Lang::En), channel().0);
    let ours = Rc::new(Broken::default());
    desk.sits_at(ours.clone());
    let page = || Box::new(sample("ask"));
    let front = desk.front_for(None);
    front(Order::Show(page()));
    front(Order::Appear);
    desk.hears(Said::Called);
    assert!(ours.is_closed.get());
    assert_eq!(desk.code.get(), None, "the program goes on");
    assert_eq!(desk.orders.next(), Some(Order::Show(page())));
    assert_eq!(desk.orders.next(), Some(Order::Appear));
}
