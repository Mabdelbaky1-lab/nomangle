//! The plain window: the same page in a box that Windows makes. It is there for the day on which Windows cannot make our own window, and it can do everything
//! that ours can. Only it is not pretty, a long list comes in parts, and there is no field to search in it.

pub mod sheet;

#[cfg(windows)]
pub use of_windows::{Plain, say};

#[cfg(windows)]
mod of_windows {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::thread::sleep;
    use std::time::{Duration, Instant};

    use nomangle_flow::folder::Place;
    use nomangle_flow::page::{Page, Sign, id};
    use nomangle_flow::session::Event;
    use nomangle_flow::texts::Words;
    use nomangle_flow::world::Lang;
    use windows::Win32::Foundation::*;
    use windows::Win32::UI::Controls::*;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{HRESULT, HSTRING, PCWSTR, Result};

    use super::sheet::{Does, Push, Sheet};
    use crate::kit::appear::{self, Before};
    use crate::kit::draw::{ask_for_digits, with_our_digits};
    use crate::kit::face::{Face, Said};
    use crate::kit::speech;
    use crate::kit::win32::{OUR_SIGN, instance, send};
    use crate::kit::window::HALF_A_SECOND;

    /// The numbers of the round choices, and of the buttons that our own window does not have.
    const CHOICE: i32 = 1000;
    const EXTRA: i32 = 2000;

    pub struct Plain {
        out: Box<dyn Fn(Said)>,
        lang: Cell<Lang>,
        page: RefCell<Option<Rc<Page>>>,
        /// The first row of the list that can be seen.
        from: Cell<usize>,
        shown: RefCell<Option<Box<Shown>>>,
        shown_at: Cell<Instant>,
        /// Windows says when a page stands there. Without this word the old one is still to be seen.
        is_there: Cell<bool>,
        handle: Cell<HWND>,
        before: Before,
        is_over: Cell<bool>,
    }

    impl Plain {
        /// `out` must not wait. It hears `Said::Called` five times a second.
        pub fn new(lang: Lang, out: impl Fn(Said) + 'static) -> Rc<Plain> {
            ask_for_digits();
            Rc::new(Plain {
                out: Box::new(out),
                lang: Cell::new(lang),
                page: RefCell::default(),
                from: Cell::new(0),
                shown: RefCell::default(),
                shown_at: Cell::new(Instant::now()),
                is_there: Cell::new(false),
                handle: Cell::default(),
                before: Before::default(),
                is_over: Cell::new(false),
            })
        }

        /// Until `close`. The box comes with the first page.
        pub fn run(&self) -> Result<()> {
            while self.page.borrow().is_none() {
                (self.out)(Said::Called);
                if self.is_over.get() {
                    return Ok(());
                }
                sleep(Duration::from_millis(20));
            }
            let first = self.next_box();
            // SAFETY: the description and its texts stay in `shown` until another page has taken their place, and `self` lives longer than the call
            unsafe { TaskDialogIndirect(first, None, None, None) }
        }

        fn say(&self, event: impl FnOnce(u32) -> Event) {
            let turn = self.page.borrow().as_ref().map(|page| page.turn);
            if let Some(turn) = turn {
                (self.out)(Said::Event(event(turn)));
            }
        }

        /// The present page as Windows wants to have it. It stays where it is until the next call.
        fn next_box(&self) -> *const TASKDIALOGCONFIG {
            let page = self.page.borrow().clone().unwrap_or_default();
            let sheet = Sheet::of(&page, self.lang.get(), self.from.get());
            let shown = Shown::new(&page, sheet, self.lang.get(), self);
            let mut place = self.shown.borrow_mut();
            &raw const place.insert(Box::new(shown)).config
        }

        fn takes_the_next_page(&self) -> Result<()> {
            let old = self.shown.borrow_mut().take(); // Windows may look at it until the new one is there
            let next = self.next_box();
            self.is_there.set(false);
            // SAFETY: as in `run`
            unsafe {
                let next = LPARAM(next as isize);
                SendMessageW(
                    self.handle.get(),
                    TDM_NAVIGATE_PAGE.0 as u32,
                    None,
                    Some(next),
                );
            }
            if self.is_there.get() {
                return Ok(());
            }
            self.shown.replace(old);
            Err(E_FAIL.into())
        }

        // ---- what Windows tells ----

        /// -> whether the box may close
        fn hears(&self, handle: HWND, notice: TASKDIALOG_NOTIFICATIONS, number: usize) -> bool {
            match notice {
                TDN_CREATED | TDN_NAVIGATED => {
                    self.handle.set(handle);
                    self.is_there.set(true);
                    self.shown_at.set(Instant::now());
                    self.greys_out();
                }
                TDN_TIMER => {
                    self.before.remember(handle);
                    (self.out)(Said::Called);
                }
                TDN_BUTTON_CLICKED if self.is_over.get() => return true,
                TDN_BUTTON_CLICKED => self.is_pressed(number as i32),
                TDN_RADIO_BUTTON_CLICKED => self.is_chosen(number as i32),
                TDN_VERIFICATION_CLICKED => self.say(|turn| Event::Tick(turn, number != 0)),
                _ => {}
            }
            false
        }

        fn greys_out(&self) {
            let grey: Vec<i32> = match &*self.shown.borrow() {
                Some(shown) => shown.numbers(|push| !push.enabled),
                None => Vec::new(),
            };
            for number in grey {
                let number = number.cast_unsigned() as usize;
                send(self.handle.get(), TDM_ENABLE_BUTTON.0 as u32, number, 0);
            }
        }

        fn is_pressed(&self, number: i32) {
            let does = match &*self.shown.borrow() {
                Some(shown) => shown.does(number),
                None => None,
            };
            match does {
                Some(Does::Press(number)) => self.press(number),
                Some(Does::Speak(lang)) => (self.out)(Said::Event(Event::Language(lang))),
                Some(Does::GoTo(row)) => {
                    let old = self.from.replace(row);
                    if self.takes_the_next_page().is_err() {
                        self.from.set(old);
                    }
                }
                Some(Does::Minimise) => self.minimise(),
                None if number == IDCANCEL.0 => {
                    // the X, or Esc, on a page without such a button
                    let close = self.page.borrow().as_ref().map(|page| page.close);
                    self.press(close.unwrap_or(id::HARMLESS));
                }
                None => {}
            }
        }

        fn press(&self, number: u16) {
            let is_an_answer = (id::ANSWER..id::ANSWER + 10).contains(&number);
            let is_too_early = self.shown_at.get().elapsed() < HALF_A_SECOND;
            if (number == id::MAIN || is_an_answer) && is_too_early {
                return;
            }
            self.say(|turn| Event::Press(turn, number));
        }

        fn is_chosen(&self, number: i32) {
            let at = (number - CHOICE).cast_unsigned() as usize;
            let known = match &*self.shown.borrow() {
                Some(shown) => shown.sheet.chosen,
                None => return,
            };
            if known == Some(at) {
                return; // Windows says this too when the box opens
            }
            let is_a_list = self.page.borrow().iter().any(|page| page.list.is_some());
            match is_a_list {
                true => self.say(|turn| Event::Select(turn, self.from.get() + at)),
                false => self.say(|turn| Event::Choose(turn, at)),
            }
        }
    }

    impl Face for Plain {
        fn handle(&self) -> HWND {
            self.handle.get()
        }

        fn show(&self, page: Rc<Page>) -> Result<()> {
            let name = page.name;
            let old = self.page.replace(Some(page));
            if old.as_ref().is_none_or(|old| old.name != name) {
                self.from.set(0);
            }
            if self.handle.get().is_invalid() {
                return Ok(()); // the box is not there yet, and it begins with this page
            }
            let is_shown = self.takes_the_next_page();
            if is_shown.is_err() {
                self.page.replace(old); // a click on the old page must never count for the new one
            }
            is_shown
        }

        fn speak(&self, lang: Lang) {
            self.lang.set(lang);
        }

        /// A box of Windows stands in the middle of the screen, and nobody has to look for it there.
        fn move_to(&self, _: Place) {}

        fn appear(&self) {
            let _ = appear::raise(self.handle.get());
            appear::flash(self.handle.get());
            speech::sound();
        }

        fn raise(&self) {
            // SAFETY: asks a handle
            if unsafe { IsWindowVisible(self.handle.get()) }.as_bool() {
                let _ = appear::raise(self.handle.get());
            }
        }

        fn come_to_the_front(&self) {
            // SAFETY: a window of ours
            let _ = unsafe { SetForegroundWindow(self.handle.get()) };
        }

        fn hide(&self) {
            self.before.gets_it_back(self.handle.get());
            // SAFETY: a window of ours
            let _ = unsafe { ShowWindow(self.handle.get(), SW_HIDE) };
        }

        fn back_to_the_other_program(&self) {
            if self.before.gets_it_back(self.handle.get()) {
                let _ = appear::raise(self.handle.get());
            }
        }

        fn minimise(&self) {
            // SAFETY: a window of ours
            let _ = unsafe { ShowWindow(self.handle.get(), SW_MINIMIZE) };
        }

        fn close(&self) {
            self.is_over.set(true);
            let cancel = IDCANCEL.0.cast_unsigned() as usize;
            send(self.handle.get(), TDM_CLICK_BUTTON.0 as u32, cancel, 0);
        }
    }

    /// One page in the form that Windows wants, with every text to which it points.
    struct Shown {
        sheet: Sheet,
        config: TASKDIALOGCONFIG,
        _texts: Vec<HSTRING>,
        _buttons: Vec<TASKDIALOG_BUTTON>,
        _choices: Vec<TASKDIALOG_BUTTON>,
    }

    impl Shown {
        fn new(page: &Page, sheet: Sheet, lang: Lang, plain: &Plain) -> Shown {
            let mut texts = Vec::new();
            // The letters of a text do not move when the list of the texts grows
            let mut pointer = |text: &str| {
                let text = HSTRING::from(&*with_our_digits(text));
                let place = PCWSTR(text.as_ptr());
                texts.push(text);
                place
            };
            let choices: Vec<TASKDIALOG_BUTTON> = (CHOICE..)
                .zip(&sheet.choices)
                .map(|(number, text)| TASKDIALOG_BUTTON {
                    nButtonID: number,
                    pszButtonText: pointer(text),
                })
                .collect();
            let buttons: Vec<TASKDIALOG_BUTTON> = (EXTRA..)
                .zip(&sheet.buttons)
                .map(|(place, push)| TASKDIALOG_BUTTON {
                    nButtonID: number_of(place, push),
                    pszButtonText: pointer(&push.text),
                })
                .collect();
            let mut flags = TDF_ALLOW_DIALOG_CANCELLATION
                | TDF_CALLBACK_TIMER
                | TDF_CAN_BE_MINIMIZED
                | TDF_SIZE_TO_CONTENT
                | TDF_USE_COMMAND_LINKS;
            if lang == Lang::Ar {
                flags |= TDF_RTL_LAYOUT;
            }
            if sheet.chosen.is_none() {
                flags |= TDF_NO_DEFAULT_RADIO_BUTTON;
            }
            if sheet.tick.as_ref().is_some_and(|(_, on)| *on) {
                flags |= TDF_VERIFICATION_FLAG_CHECKED;
            }
            let tick = sheet.tick.as_ref().map(|(text, _)| pointer(text));
            let config = TASKDIALOGCONFIG {
                cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
                hInstance: instance(),
                dwFlags: flags,
                pszWindowTitle: pointer(&page.title),
                Anonymous1: TASKDIALOGCONFIG_0 {
                    pszMainIcon: sign_of(page.sign),
                },
                pszMainInstruction: pointer(&page.headline),
                pszContent: pointer(&sheet.text),
                cButtons: buttons.len() as u32,
                pButtons: buttons.as_ptr(),
                nDefaultButton: page.main.unwrap_or(0).into(),
                cRadioButtons: choices.len() as u32,
                pRadioButtons: choices.as_ptr(),
                nDefaultRadioButton: CHOICE + sheet.chosen.unwrap_or(0) as i32,
                pszVerificationText: tick.unwrap_or(PCWSTR::null()),
                pszFooter: pointer(&sheet.small),
                pfCallback: Some(on_notice),
                lpCallbackData: plain as *const Plain as isize,
                ..Default::default()
            };
            Shown {
                sheet,
                config,
                _texts: texts,
                _buttons: buttons,
                _choices: choices,
            }
        }

        fn numbers(&self, wish: impl Fn(&Push) -> bool) -> Vec<i32> {
            let all = (EXTRA..).zip(&self.sheet.buttons);
            all.filter(|(_, push)| wish(push))
                .map(|(place, push)| number_of(place, push))
                .collect()
        }

        fn does(&self, number: i32) -> Option<Does> {
            let mut all = (EXTRA..).zip(&self.sheet.buttons);
            all.find(|(place, push)| number_of(*place, push) == number)
                .map(|(_, push)| push.does)
        }
    }

    /// The same number as in our own window, so that a test script can press it here as well.
    fn number_of(place: i32, push: &Push) -> i32 {
        match push.does {
            Does::Press(number) => number.into(),
            _ => place,
        }
    }

    fn sign_of(sign: Sign) -> PCWSTR {
        match sign {
            Sign::None => PCWSTR::null(),
            Sign::Ours => OUR_SIGN,
            Sign::Warning => TD_WARNING_ICON,
            Sign::Done | Sign::Ask | Sign::Info | Sign::Back => TD_INFORMATION_ICON,
        }
    }

    extern "system" fn on_notice(
        handle: HWND,
        notice: u32,
        wparam: WPARAM,
        _: LPARAM,
        plain: isize,
    ) -> HRESULT {
        // SAFETY: `Plain::run` gives its own address, and it does not return before the box is gone
        let plain = unsafe { &*(plain as *const Plain) };
        let notice = TASKDIALOG_NOTIFICATIONS(notice.cast_signed());
        match plain.hears(handle, notice, wparam.0) {
            true => S_OK,
            false => S_FALSE,
        }
    }

    /// One sentence, and a button of Windows. For what has no page, and for the mistake that nobody expects.
    pub fn say(owner: HWND, words: Words, text: &str) {
        let direction = match words.0 {
            Lang::En => MESSAGEBOX_STYLE(0),
            Lang::Ar => MB_RTLREADING | MB_RIGHT,
        };
        let how = MB_OK | MB_ICONWARNING | MB_SETFOREGROUND | direction;
        let (text, title) = (HSTRING::from(text), HSTRING::from(words.app()));
        let owner = (!owner.is_invalid()).then_some(owner);
        // SAFETY: the texts live as long as the call
        unsafe { MessageBoxW(owner, &text, &title, how) };
    }
}
