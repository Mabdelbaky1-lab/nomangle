//! Makes the controls of a page and keeps them right. What stands in both the old page and the new one stays: so nothing flickers, and the keyboard stays where it is.

use std::cell::RefCell;
use std::rc::Rc;

use nomangle_flow::page::{Page, id};
use nomangle_flow::texts;
use nomangle_flow::world::Lang;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use super::draw;
use super::hint;
use super::layout::{Area, Part, Scale};
use super::list::{self, After};
use super::look::Look;
use super::parts::{Kind, Wanted};
use super::theme::Theme;
use super::tip::Tip;
use super::win32::{client_area, control, send, send_text, send_to, style_of, window_area};

/// `WINUSER.H`. The crate has them in a part that we do not use.
const SS_OWNERDRAW: u32 = 0x0d;
const SS_NOPREFIX: u32 = 0x80;
const SS_EDITCONTROL: u32 = 0x2000;

pub struct Control {
    pub handle: HWND,
    pub wanted: Wanted,
    /// More words while the mouse rests on it.
    tip: RefCell<Option<Tip>>,
}

impl Drop for Control {
    fn drop(&mut self) {
        drop(self.tip.take()); // it looks at the control until its end
        match self.wanted.kind {
            Kind::List => list::forget(),
            Kind::Search => hint::forget(),
            _ => {}
        }
        // SAFETY: made in `create`. When the window is gone already, so is this one, and Windows says no
        let _ = unsafe { DestroyWindow(self.handle) };
    }
}

/// What all controls of a window have in common.
pub struct Around<'a> {
    pub window: HWND,
    pub page: &'a Rc<Page>,
    pub look: &'a Rc<Look>,
    pub lang: Lang,
    /// The person sees another page than before.
    pub is_new_page: bool,
    /// Colours, fonts or the scale are others than before.
    pub is_new_look: bool,
}

/// From the controls that are there to the ones that should be. -> in the order of `wanted`
pub fn exchange(around: &Around, old: Vec<Control>, wanted: Vec<Wanted>) -> Result<Vec<Control>> {
    let mut old: Vec<Option<Control>> = old.into_iter().map(Some).collect();
    let mut keep = |new: &Wanted| {
        let same = |known: &Option<Control>| {
            let known = known.as_ref().map(|known| &known.wanted);
            known.is_some_and(|known| known.part == new.part && known.kind == new.kind)
        };
        old.iter_mut().find(|known| same(known))?.take()
    };
    let mut all = Vec::with_capacity(wanted.len());
    for new in wanted {
        let kept = keep(&new);
        all.push(match kept {
            Some(known) => change(around, known, new),
            None => create(around, new)?,
        });
    }
    Ok(all)
}

fn create(around: &Around, wanted: Wanted) -> Result<Control> {
    let none = WINDOW_EX_STYLE(0);
    let stop = WS_TABSTOP.0 | WS_GROUP.0;
    let is_first = matches!(wanted.part, Part::Choice(0));
    let (class, style, outer) = match wanted.kind {
        Kind::Label => (WC_STATICW, SS_NOPREFIX | SS_EDITCONTROL, none),
        Kind::Link => (WC_LINK, stop, none),
        Kind::Button => (WC_BUTTONW, stop | BS_PUSHBUTTON as u32, none),
        Kind::Answer => (WC_BUTTONW, stop | BS_COMMANDLINK as u32, none),
        Kind::Tick => (WC_BUTTONW, stop | (BS_CHECKBOX | BS_MULTILINE) as u32, none),
        Kind::Choice => {
            let round = (BS_AUTORADIOBUTTON | BS_MULTILINE) as u32;
            (
                WC_BUTTONW,
                round | if is_first { WS_GROUP.0 } else { 0 },
                none,
            )
        }
        Kind::Search => (WC_EDITW, stop | ES_AUTOHSCROLL as u32, WS_EX_CLIENTEDGE),
        Kind::Language => (
            WC_COMBOBOXW,
            stop | WS_VSCROLL.0 | CBS_DROPDOWNLIST as u32,
            none,
        ),
        Kind::Excerpt => (WC_STATICW, SS_OWNERDRAW, none),
        Kind::List => (PCWSTR::null(), 0, none),
    };
    let handle = match wanted.kind {
        Kind::List => {
            let of_choices = wanted.part == Part::Choices;
            list::create(around.window, wanted.number, of_choices)?
        }
        _ => control(
            around.window,
            class,
            &sent(&wanted),
            style,
            outer,
            wanted.number,
        )?,
    };
    if wanted.kind == Kind::Excerpt {
        always_from_left_to_right(handle);
    }
    let made = Control {
        handle,
        wanted,
        tip: RefCell::default(),
    };
    made.dress(around.look);
    made.fill(around, true);
    Ok(made)
}

fn change(around: &Around, mut known: Control, new: Wanted) -> Control {
    let old = std::mem::replace(&mut known.wanted, new);
    if old.number != known.wanted.number {
        // SAFETY: changes the number of a window of ours
        unsafe { SetWindowLongPtrW(known.handle, GWLP_ID, known.wanted.number as isize) };
    }
    let is_new_text = old.text != known.wanted.text || around.is_new_look; // digits belong to the look
    if is_new_text {
        // SAFETY: the text lives as long as the call
        let _ = unsafe { SetWindowTextW(known.handle, &HSTRING::from(sent(&known.wanted))) };
    }
    if around.is_new_look || old.font != known.wanted.font {
        known.dress(around.look);
    }
    known.fill(around, is_new_text);
    known
}

/// The text as it goes to Windows. In a link the sign for the digits has to stand inside, because each piece is drawn by itself.
fn sent(wanted: &Wanted) -> String {
    match wanted.kind {
        Kind::Link => {
            let inner = wanted.text.trim_start_matches("<a>");
            format!("<a>{}", draw::with_our_digits(inner))
        }
        _ => draw::with_our_digits(&wanted.text).into_owned(),
    }
}

fn always_from_left_to_right(handle: HWND) {
    // SAFETY: changes the style of a window of ours that has drawn nothing yet
    unsafe {
        let style = GetWindowLongPtrW(handle, GWL_EXSTYLE) & !(WS_EX_LAYOUTRTL.0 as isize);
        SetWindowLongPtrW(handle, GWL_EXSTYLE, style);
    }
}

impl Control {
    /// Font and colours.
    fn dress(&self, look: &Look) {
        let font = look.fonts.get(self.wanted.font);
        send(self.handle, WM_SETFONT, font.0 as usize, 1);
        let is_dark = look.theme == Theme::Dark;
        let theme = match self.wanted.kind {
            _ if !is_dark => PCWSTR::null(),
            Kind::Search | Kind::Language => w!("DarkMode_CFD"),
            _ => w!("DarkMode_Explorer"),
        };
        // SAFETY: only names. Without them the control stays as Windows draws it for everybody
        let _ = unsafe { SetWindowTheme(self.handle, theme, PCWSTR::null()) };
    }

    /// What stands in the control besides its text. What is right already is not drawn again.
    pub fn fill(&self, around: &Around, is_new_text: bool) {
        let page = around.page;
        let is_main = page.main == Some(self.wanted.number);
        // SAFETY: changes a window of ours
        let _ = unsafe { EnableWindow(self.handle, self.wanted.enabled) };
        match (self.wanted.kind, self.wanted.part) {
            (Kind::Button, _) => self.is_default(is_main, BS_PUSHBUTTON, BS_DEFPUSHBUTTON),
            (Kind::Answer, Part::Answer(at)) => {
                self.is_default(is_main, BS_COMMANDLINK, BS_DEFCOMMANDLINK);
                let note = page.answers.get(at).map_or("", |answer| &answer.note);
                send_text(self.handle, BCM_SETNOTE, 0, note);
            }
            (Kind::Link, _) if is_new_text => self.takes_our_colour(),
            (Kind::Tick, _) => self.fill_tick(around),
            (Kind::Choice, Part::Choice(at)) => self.is_chosen(at == page.chosen),
            (Kind::Search, _) => self.fill_search(around),
            (Kind::Language, _) => self.fill_language(around),
            (Kind::List, _) => self.fill_list(around),
            _ => {}
        }
    }

    /// What the person has typed belongs to one page.
    fn fill_search(&self, around: &Around) {
        if around.is_new_page {
            send_text(self.handle, WM_SETTEXT, 0, "");
        }
        let hint = around
            .page
            .list
            .as_ref()
            .and_then(|list| list.search.as_deref());
        let hint = hint.unwrap_or_default();
        hint::show(self.handle, around.look, hint);
        super::speech::name(self.handle, hint);
    }

    fn is_default(&self, is_main: bool, usual: i32, default: i32) {
        let style = if is_main { default } else { usual };
        if style_of(self.handle).cast_signed() & BS_TYPEMASK != style {
            send(self.handle, BM_SETSTYLE, style as usize, 1);
        }
    }

    /// Without this Windows takes a blue of its own, and that one cannot be read on a dark ground.
    fn takes_our_colour(&self) {
        let mut item = LITEM {
            mask: LIF_ITEMINDEX | LIF_STATE,
            state: LIS_DEFAULTCOLORS,
            stateMask: LIS_DEFAULTCOLORS,
            ..Default::default()
        };
        send_to(self.handle, LM_SETITEM, 0, &mut item);
    }

    fn fill_tick(&self, around: &Around) {
        let Some(tick) = &around.page.tick else {
            return;
        };
        send(self.handle, BM_SETCHECK, usize::from(tick.on), 0);
        self.tip.replace(match tick.help.as_str() {
            "" => None,
            help => around.tip(self.handle, client_area(self.handle), help),
        });
    }

    /// Tab goes to the chosen one, and the arrows go from there to the others.
    pub fn is_chosen(&self, yes: bool) {
        send(self.handle, BM_SETCHECK, usize::from(yes), 0);
        // SAFETY: changes the style of a window of ours
        unsafe {
            let without = GetWindowLongPtrW(self.handle, GWL_STYLE) & !(WS_TABSTOP.0 as isize);
            let style = without | if yes { WS_TABSTOP.0 as isize } else { 0 };
            SetWindowLongPtrW(self.handle, GWL_STYLE, style);
        }
    }

    fn fill_language(&self, around: &Around) {
        if send(self.handle, CB_GETCOUNT, 0, 0) == 0 {
            for lang in Lang::ALL {
                send_text(self.handle, CB_ADDSTRING, 0, lang.name());
            }
        }
        let now = around
            .page
            .language
            .as_ref()
            .map_or(around.lang, |(_, lang)| *lang);
        let at = Lang::ALL.iter().position(|lang| *lang == now).unwrap_or(0);
        if send(self.handle, CB_GETCURSEL, 0, 0) != at as isize {
            send(self.handle, CB_SETCURSEL, at, 0);
        }
    }

    fn fill_list(&self, around: &Around) {
        let page = around.page;
        let is_the_first_thing = page.main == Some(id::MAIN);
        let name = match is_the_first_thing {
            true => texts::text("a11y.list", around.lang, &[]),
            false => page.headline.clone(),
        };
        super::speech::name(self.handle, &name);
        let tip = around.tip(self.handle, Area::default(), "");
        let unclear = texts::text("a11y.unclear", around.lang, &[]);
        let look = around.look.clone();
        let after = match around.is_new_page {
            true => After::AnotherPage,
            false if around.is_searched() => After::ASearch,
            false => After::TheSamePage,
        };
        list::Listing::show(self.handle, page.clone(), look, unclear, tip, after);
    }

    /// `behind`: the control before this one, for the order of reading and of the Tab key.
    pub fn stand(&self, area: Area, behind: Option<HWND>, scale: Scale) {
        let area = match self.wanted.kind {
            Kind::Label | Kind::Link => Area {
                w: area.w + 2, // a line that is exactly as wide as its place may break
                ..area
            },
            Kind::Language => self.high_enough(area, scale),
            _ => area,
        };
        // SAFETY: moves a window of ours
        unsafe {
            let order = behind.unwrap_or(HWND_TOP);
            let how = SWP_NOACTIVATE | SWP_NOCOPYBITS;
            let _ = SetWindowPos(
                self.handle,
                Some(order),
                area.x,
                area.y,
                area.w,
                area.h,
                how,
            );
        }
        if let Some(list) = list::shown().filter(|list| list.handle == self.handle) {
            list.takes_its_room();
        }
    }

    /// Windows makes the box for the language as high as its letters. The height that is missing goes into its line. -> its place, with room for the lines below it
    fn high_enough(&self, area: Area, scale: Scale) -> Area {
        const THE_BOX: usize = usize::MAX;
        let line = send(self.handle, CB_GETITEMHEIGHT, THE_BOX, 0) as i32;
        let missing = area.h - window_area(self.handle).h;
        if missing != 0 && line > 0 {
            send(
                self.handle,
                CB_SETITEMHEIGHT,
                THE_BOX,
                (line + missing) as isize,
            );
        }
        Area {
            h: area.h + scale.px(24 * Lang::ALL.len() as i32),
            ..area
        }
    }

    /// The number of the part, as Windows tells it with every click.
    pub fn is(&self, number: u16) -> bool {
        self.wanted.number == number
    }
}

impl Around<'_> {
    /// `None`: Windows has no room for it. The words are nice to have, and nothing depends on them.
    fn tip(&self, tool: HWND, area: Area, text: &str) -> Option<Tip> {
        let mirrored = self.lang == Lang::Ar;
        Tip::new(self.window, tool, area, text, self.look.scale, mirrored).ok()
    }

    fn is_searched(&self) -> bool {
        // SAFETY: asks for a handle
        let field = unsafe { GetDlgItem(Some(self.window), id::SEARCH.into()) };
        field.is_ok_and(|field| !typed(field).is_empty())
    }
}

/// The text that a person has typed into the search box.
pub fn typed(handle: HWND) -> String {
    super::win32::text_of(handle)
}

/// The keyboard goes to this control, as after a Tab: with the default button in the right place.
pub fn focus(window: HWND, control: HWND) {
    // SAFETY: only handles
    unsafe {
        SendMessageW(
            window,
            WM_NEXTDLGCTL,
            Some(WPARAM(control.0 as usize)),
            Some(LPARAM(1)),
        )
    };
}
