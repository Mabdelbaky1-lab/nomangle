//! The window. It shows any [`Page`], and what the person does in it goes out as an [`Event`]. It knows nothing about files.
//!
//! `shows.rs`: from one page to the next. `stands.rs`: size and place on the screen. `hears.rs`: clicks and keys.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use nomangle_flow::folder::Place;
use nomangle_flow::page::Page;
use nomangle_flow::session::Event;
use nomangle_flow::world::Lang;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result, w};

use super::appear::Before;
use super::controls::Control;
use super::face::{Face, Said};
use super::layout::{Area, Layout, Part, Scale};
use super::look::{Look, theme_of_windows};
use super::place::Chosen;
use super::signs::Shape;
use super::theme::Theme;
use super::win32::{OUR_SIGN, client_area, instance, send};
use super::{draw, excerpt};
use crate::claim::COME_TO_THE_FRONT;

mod hears;
mod shows;
mod stands;
#[cfg(test)]
mod tests;

/// The class of every window of ours, also of a question: the test scripts find it by this name.
const CLASS: PCWSTR = w!("NoMangle");

/// So long a new page takes no answer: a click or a key that comes earlier was meant for something else.
pub(super) const HALF_A_SECOND: Duration = Duration::from_millis(500);

const CALLED: u32 = WM_APP;
const OTHER_COLOURS: u32 = WM_APP + 1;
const RAISE_AGAIN: usize = 1;

/// For the pictures: a look that does not ask Windows.
#[derive(Clone, Copy, Default)]
pub struct Fixed {
    pub theme: Option<Theme>,
    pub scale: Option<Scale>,
}

pub struct Window {
    handle: HWND,
    out: Box<dyn Fn(Said)>,
    fixed: Fixed,
    lang: Cell<Lang>,
    look: RefCell<Rc<Look>>,
    page: RefCell<Rc<Page>>,
    layout: RefCell<Rc<Layout>>,
    /// In the order of `layout.parts`.
    controls: RefCell<Vec<Control>>,
    /// The controls are changed by us now, so what they say is not the work of the person.
    is_changing: Cell<bool>,
    has_been_seen: Cell<bool>,
    /// When the page, or the window, came before the eyes of the person.
    shown_at: Cell<Instant>,
    chosen: Cell<Chosen>,
    /// The size of the inside that the person has given to a window with a list.
    kept: Cell<Option<(i32, i32)>>,
    /// Where the window stood when the person took hold of it.
    held: Cell<Area>,
    before: Before,
    /// The first control of the page gets the keyboard as soon as the window has it.
    waits_for_the_keyboard: Cell<bool>,
}

thread_local! {
    static WINDOW: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
}

fn window_of(handle: HWND) -> Option<Rc<Window>> {
    WINDOW.with(|slot| {
        slot.borrow()
            .clone()
            .filter(|window| window.handle == handle)
    })
}

/// Ends the loop of this thread, as the end of the window does.
pub fn quit() {
    // SAFETY: a number for the loop of this thread
    unsafe { PostQuitMessage(0) };
}

impl Window {
    /// Still hidden and empty. One for each thread. `out` must not wait: it runs in the middle of a message.
    pub fn open(lang: Lang, fixed: Fixed, out: impl Fn(Said) + 'static) -> Result<Rc<Window>> {
        start_the_controls();
        register()?;
        let handle = create(lang)?;
        // SAFETY: asks a window of ours for a number
        let scale = fixed
            .scale
            .unwrap_or(Scale(unsafe { GetDpiForWindow(handle) } as i32));
        let look = Look::new(fixed.theme.unwrap_or_else(theme_of_windows), scale)?;
        let window = Rc::new(Window {
            handle,
            out: Box::new(out),
            fixed,
            lang: Cell::new(lang),
            look: RefCell::new(Rc::new(look)),
            page: RefCell::default(),
            layout: RefCell::default(),
            controls: RefCell::default(),
            is_changing: Cell::new(false),
            has_been_seen: Cell::new(false),
            shown_at: Cell::new(Instant::now()),
            chosen: Cell::new(Chosen::Nobody),
            kept: Cell::new(None),
            held: Cell::new(Area::default()),
            before: Before::default(),
            waits_for_the_keyboard: Cell::new(false),
        });
        WINDOW.with(|slot| slot.replace(Some(window.clone())));
        // As a dialog of Windows: the marks of the keyboard are hidden from people who have started the program with the mouse
        let marks = UISF_HIDEFOCUS | UISF_HIDEACCEL;
        send(
            handle,
            WM_CHANGEUISTATE,
            (UIS_INITIALIZE | marks << 16) as usize,
            0,
        );
        window.wears_our_sign();
        window.title_bar_in_our_colours();
        Ok(window)
    }

    /// Until [`close`](Face::close). A dialog of Windows, for example the one that chooses a file, has a loop of its own inside of this one.
    pub fn run(&self) {
        let mut message = MSG::default();
        // SAFETY: Windows fills the message
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.0 > 0 {
            self.passes_on(&message);
        }
    }

    fn passes_on(&self, message: &MSG) {
        // SAFETY: each of them only reads the message
        unsafe {
            if !self.takes_key(message) && !IsDialogMessageW(self.handle, message).as_bool() {
                let _ = TranslateMessage(message);
                DispatchMessageW(message);
            }
        }
    }

    /// To wake the thread of the window from another one.
    pub fn caller(&self) -> Caller {
        Caller(self.handle.0 as isize)
    }

    fn look(&self) -> Rc<Look> {
        self.look.borrow().clone()
    }
    fn page(&self) -> Rc<Page> {
        self.page.borrow().clone()
    }
    fn layout(&self) -> Rc<Layout> {
        self.layout.borrow().clone()
    }
    fn say(&self, event: Event) {
        (self.out)(Said::Event(event));
    }
    fn is_visible(&self) -> bool {
        // SAFETY: asks a handle
        unsafe { IsWindowVisible(self.handle) }.as_bool()
    }

    fn on_message(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<isize> {
        match message {
            WM_ERASEBKGND | WM_PRINTCLIENT => {
                self.draw_the_ground(HDC(wparam.0 as *mut _));
                return Some(1);
            }
            WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
                return Some(self.colour(HDC(wparam.0 as *mut _), HWND(lparam.0 as *mut _)));
            }
            WM_DRAWITEM => self.draw_the_excerpt(lparam),
            WM_COMMAND => self.on_command(wparam.0 as u16, (wparam.0 >> 16) as u32 & 0xffff),
            WM_NOTIFY => return self.on_notify(lparam),
            WM_CLOSE => self.on_close(),
            WM_QUERYENDSESSION => return Some(1), // everything that is needed to go on lies in the folder already
            WM_ACTIVATE => return Some(self.on_activate(wparam, lparam)),
            WM_SETFOCUS => self.has_the_keyboard(),
            WM_MOUSEACTIVATE => {
                self.before.remember(self.handle);
                return None;
            }
            WM_GETMINMAXINFO => self.limit_the_size(lparam),
            WM_SIZE => self.on_size(wparam.0 as u32),
            WM_ENTERSIZEMOVE => self.is_held(),
            WM_EXITSIZEMOVE => self.is_let_go(),
            WM_DPICHANGED => self.on_other_scale(wparam.0 as u16, lparam),
            WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED => {
                self.ask_for_other_colours();
                return None;
            }
            WM_DROPFILES => (self.out)(Said::Dropped(dropped(HDROP(wparam.0 as *mut _)))),
            WM_TIMER if wparam.0 == RAISE_AGAIN => self.raise_again(),
            CALLED => (self.out)(Said::Called),
            _ if message == *COME_TO_THE_FRONT => (self.out)(Said::Summoned),
            OTHER_COLOURS => self.takes_other_colours(),
            WM_DESTROY => {
                self.lets_go();
                return None;
            }
            _ => return None,
        }
        Some(0)
    }

    // ---- the ground ----

    /// Everything that is not a control. A button with round corners asks for it too, with a page of its own.
    fn draw_the_ground(&self, dc: HDC) {
        let (look, layout) = (self.look(), self.layout());
        let whole = client_area(self.handle);
        // SAFETY: what is changed on the page here, it gets back at the end
        unsafe {
            let known = SaveDC(dc);
            if WindowFromDC(dc) == self.handle {
                self.leave_out_what_draws_itself(dc, &layout);
            }
            draw::fill(dc, whole, &look.pane);
            let line = look.scale.px(1);
            if let Some(y) = layout.strip {
                draw::fill(dc, Area::new(0, y, whole.w, whole.h - y), &look.foot);
                let edge = look.brush(look.colours.foot_line);
                draw::fill(dc, Area::new(0, y, whole.w, line), &edge);
            }
            let hairline = look.brush(look.colours.list_line);
            for y in &layout.hairlines {
                draw::fill(dc, Area::new(0, *y, whole.w, line), &hairline);
            }
            self.draw_the_sign(dc, &look, &layout);
            for place in &layout.warnings {
                if let Some(sign) = look.sign(Shape::Warning, place.w) {
                    sign.draw(dc, *place);
                }
            }
            let _ = RestoreDC(dc, known);
        }
    }

    /// The large controls draw every point themselves. Without this they would flicker while the person changes the size.
    unsafe fn leave_out_what_draws_itself(&self, dc: HDC, layout: &Layout) {
        for (part, area) in &layout.parts {
            if matches!(part, Part::List | Part::Choices | Part::Excerpt) {
                // SAFETY: only numbers. The caller gives the page back as it was
                unsafe { ExcludeClipRect(dc, area.x, area.y, area.end(), area.bottom()) };
            }
        }
    }

    fn draw_the_sign(&self, dc: HDC, look: &Look, layout: &Layout) {
        let Some(place) = layout.sign else { return };
        match Shape::of(self.page().sign) {
            Some(shape) => {
                if let Some(sign) = look.sign(shape, place.w) {
                    sign.draw(dc, place);
                }
            }
            None => {
                if let Some(sign) = our_sign(place.w) {
                    draw::draw_icon(dc, sign.0, place, false);
                }
            }
        }
    }

    /// The colour of the letters of a control, and the brush for its ground.
    fn colour(&self, dc: HDC, control: HWND) -> isize {
        let (look, page) = (self.look(), self.page());
        let colours = &look.colours;
        let found = self.controls.borrow();
        let found = found.iter().find(|known| known.handle == control);
        let part = found.map(|control| control.wanted.part);
        let ink = match part {
            Some(Part::Headline) => colours.head,
            Some(Part::LineLink(_) | Part::SmallLink(_) | Part::Foot(_)) => colours.link,
            Some(part) if super::parts::is_quiet(&page, part) => colours.dim,
            _ => colours.text,
        };
        // SAFETY: the page belongs to the control that is asking, and the brushes live as long as the look of this window
        unsafe {
            SetTextColor(dc, draw::colour(ink));
            SetBkMode(dc, TRANSPARENT);
            match part {
                Some(Part::Search | Part::Language) | None => {
                    SetBkColor(dc, draw::colour(colours.field));
                    look.field.0.0 as isize
                }
                Some(part) if super::parts::is_words(part) => GetStockObject(NULL_BRUSH).0 as isize, // a link may stand on the end of a sentence
                Some(part) => self.ground_of(&look, part).0.0 as isize,
            }
        }
    }

    fn ground_of<'a>(&self, look: &'a Look, part: Part) -> &'a draw::Brush {
        let layout = self.layout();
        let y = layout
            .parts
            .iter()
            .find(|(known, _)| *known == part)
            .map_or(0, |(_, area)| area.y);
        if layout.strip.is_some_and(|strip| y >= strip) {
            &look.foot
        } else {
            &look.pane
        }
    }

    fn draw_the_excerpt(&self, lparam: LPARAM) {
        // SAFETY: this message comes with this structure, and it lives until we answer
        let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
        excerpt::draw(
            &self.look(),
            item.hDC,
            draw::area(item.rcItem),
            &self.page().excerpt,
        );
    }

    // ---- colours of Windows ----

    fn ask_for_other_colours(&self) {
        // SAFETY: a message to ourselves. Windows sends the news several times and in the middle of other work
        let _ = unsafe { PostMessageW(Some(self.handle), OTHER_COLOURS, WPARAM(0), LPARAM(0)) };
    }

    fn wears_our_sign(&self) {
        for (which, size) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            // SAFETY: asks for a number
            let size = unsafe { GetSystemMetricsForDpi(size, GetDpiForWindow(self.handle)) };
            if let Some(sign) = our_sign(size) {
                send(self.handle, WM_SETICON, which as usize, sign.0.0 as isize);
                std::mem::forget(sign); // the window needs it until its end, and that is the end of the program
            }
        }
    }

    fn title_bar_in_our_colours(&self) {
        use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
        let is_dark = windows::core::BOOL::from(self.look().theme == Theme::Dark);
        let size = size_of_val(&is_dark) as u32;
        // SAFETY: reads one number. Windows 10 does not know this wish, and there the window is never dark
        let _ = unsafe {
            DwmSetWindowAttribute(
                self.handle,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&raw const is_dark).cast(),
                size,
            )
        };
    }

    fn lets_go(&self) {
        drop(self.controls.take());
        quit();
        WINDOW.with(|slot| slot.take());
    }
}

/// The functions with the same names stand in `shows.rs` and `stands.rs`.
impl Face for Window {
    fn handle(&self) -> HWND {
        self.handle
    }
    fn show(&self, page: Rc<Page>) -> Result<()> {
        Window::show(self, page)
    }
    fn speak(&self, lang: Lang) {
        Window::speak(self, lang);
    }
    fn move_to(&self, place: Place) {
        Window::move_to(self, place);
    }
    fn appear(&self) {
        Window::appear(self);
    }
    fn raise(&self) {
        Window::raise(self);
    }
    fn come_to_the_front(&self) {
        Window::come_to_the_front(self);
    }
    fn hide(&self) {
        Window::hide(self);
    }
    fn back_to_the_other_program(&self) {
        Window::back_to_the_other_program(self);
    }
    fn minimise(&self) {
        Window::minimise(self);
    }
    fn close(&self) {
        // SAFETY: a window of ours, on its own thread
        let _ = unsafe { DestroyWindow(self.handle) };
    }
}

/// Wakes the thread of the window. May be used on every thread, also after the end of the window: then nothing happens.
#[derive(Clone, Copy)]
pub struct Caller(isize);

impl Caller {
    pub fn call(self) {
        // SAFETY: only a handle and numbers
        let _ = unsafe { PostMessageW(Some(HWND(self.0 as *mut _)), CALLED, WPARAM(0), LPARAM(0)) };
    }
}

extern "system" fn on_message(
    handle: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match window_of(handle).and_then(|window| window.on_message(message, wparam, lparam)) {
        Some(answer) => LRESULT(answer),
        // SAFETY: hands the message on as it came. This one, and not the one for other windows, makes Tab, Enter and Esc work
        None => unsafe { DefDlgProcW(handle, message, wparam, lparam) },
    }
}

fn start_the_controls() {
    let wish = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES | ICC_LISTVIEW_CLASSES | ICC_LINK_CLASS | ICC_BAR_CLASSES,
    };
    // SAFETY: both take numbers. When one fails, the first control that needs it cannot be made, and that is an error with a name
    unsafe {
        let _ = InitCommonControlsEx(&wish);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
    }
}

fn register() -> Result<()> {
    // SAFETY: the function and the name live as long as the program
    unsafe {
        let class = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(on_message),
            cbWndExtra: DLGWINDOWEXTRA as i32, // Windows keeps the notes of a dialog there
            hInstance: instance(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassExW(&class) != 0 {
            return Ok(());
        }
        match windows::core::Error::from_thread() {
            error if error.code() == ERROR_CLASS_ALREADY_EXISTS.to_hresult() => Ok(()),
            error => Err(error),
        }
    }
}

/// The smallest description of a dialog: size, number of controls, menu and title are all zero. Only the class is ours.
#[repr(C, align(4))]
struct Template([u16; 9 + 1 + 9 + 1]);

fn create(lang: Lang) -> Result<HWND> {
    let style = (WS_POPUP | WS_CAPTION | WS_SYSMENU).0;
    let turned = if lang == Lang::Ar {
        WS_EX_LAYOUTRTL.0
    } else {
        0
    };
    let outer = WS_EX_APPWINDOW.0 | turned;
    let mut words = [0; 20];
    words[..4].copy_from_slice(&[
        style as u16,
        (style >> 16) as u16,
        outer as u16,
        (outer >> 16) as u16,
    ]);
    for (place, letter) in words[10..].iter_mut().zip("NoMangle".encode_utf16()) {
        *place = letter;
    }
    let template = Template(words);
    // SAFETY: the description has the form that Microsoft writes down for DLGTEMPLATE, and lives as long as the call
    unsafe {
        let handle = CreateDialogIndirectParamW(
            Some(instance()),
            (&raw const template).cast(),
            None,
            None,
            LPARAM(0),
        )?;
        let _ = SetDialogDpiChangeBehavior(handle, DDC_DISABLE_ALL, DDC_DISABLE_ALL); // we make a new layout, and Windows would stretch the old one
        DragAcceptFiles(handle, true);
        Ok(handle)
    }
}

/// The sign of the program in one size. Goes away with the value.
struct OurSign(HICON);

impl Drop for OurSign {
    fn drop(&mut self) {
        // SAFETY: made by `our_sign`
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

fn our_sign(size: i32) -> Option<OurSign> {
    // SAFETY: only a number that names a picture in our own .exe
    unsafe { LoadIconWithScaleDown(Some(instance()), OUR_SIGN, size, size) }
        .ok()
        .map(OurSign)
}

fn dropped(files: HDROP) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut all = Vec::new();
    // SAFETY: the handle came with the message, and it is given back here
    unsafe {
        for at in 0..DragQueryFileW(files, u32::MAX, None) {
            let mut letters = vec![0; DragQueryFileW(files, at, None) as usize + 1];
            let count = DragQueryFileW(files, at, Some(&mut letters)) as usize;
            all.push(
                std::ffi::OsString::from_wide(letters.get(..count).unwrap_or_default()).into(),
            );
        }
        DragFinish(files);
    }
    all
}
