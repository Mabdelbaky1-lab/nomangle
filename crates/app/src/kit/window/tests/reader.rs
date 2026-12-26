//! What a screen reader gets. It is another program for Windows, so it asks from a thread of its own, through UI Automation, as Narrator does.

use std::ffi::c_void;
use std::mem::{ManuallyDrop, take};
use std::process;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;

use nomangle_flow::page::{RowKind, Text};
use nomangle_flow::texts;
use windows::Win32::Foundation::{E_NOINTERFACE, S_OK};
use windows::Win32::UI::Accessibility::*;
use windows::core::{BSTR, GUID, HRESULT, IUnknown, IUnknown_Vtbl, Interface};

use super::*;
use crate::kit::draw::as_a_sentence;
use crate::kit::layout;
use crate::kit::parts::Wanted;

const PATIENCE: Duration = Duration::from_secs(20);

fn reader<T: Send + 'static>(
    does: impl FnOnce(IUIAutomation5) -> Result<T> + Send + 'static,
) -> JoinHandle<Result<T>> {
    thread::spawn(move || {
        // SAFETY: COM is there as long as the thread
        let automation = unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?
        };
        does(automation)
    })
}

impl Stage {
    /// The thread of the window does what it always does: it answers. -> has it come to the end?
    fn goes_on(&self, mut is_the_end: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        loop {
            self.said();
            match is_the_end() {
                true => return true,
                false if start.elapsed() > PATIENCE => return false,
                false => thread::sleep(Duration::from_millis(2)),
            }
        }
    }

    fn is_asked<T: Send + 'static>(
        &self,
        asks: impl FnOnce(IUIAutomation5) -> Result<T> + Send + 'static,
    ) -> T {
        let reader = reader(asks);
        assert!(self.goes_on(|| reader.is_finished()));
        reader.join().unwrap().unwrap()
    }
}

/// A scroll bar and what it is made of. Windows puts it into a long list, and names it in the language of the PC.
const SCROLL_BAR: [UIA_CONTROLTYPE_ID; 3] = [
    UIA_ScrollBarControlTypeId,
    UIA_ButtonControlTypeId,
    UIA_ThumbControlTypeId,
];

/// The name of a control and of everything of ours in it, in the order in which a reader comes to them.
fn names(automation: &IUIAutomation, control: isize) -> Result<Vec<String>> {
    // SAFETY: only questions
    unsafe {
        let all = automation.CreateTrueCondition()?;
        let control = automation.ElementFromHandle(HWND(control as *mut _))?;
        let found = control.FindAll(TreeScope_Subtree, &all)?;
        let mut names = Vec::new();
        for at in 0..found.Length()? {
            let part = found.GetElement(at)?;
            if at == 0 || !SCROLL_BAR.contains(&part.CurrentControlType()?) {
                names.push(String::from_utf16_lossy(&part.CurrentName()?));
            }
        }
        Ok(names)
    }
}

/// What the others see at this place. The choice of a language has its words before it.
fn seen(page: &Page, all: &[Wanted], at: usize, lang: Lang) -> String {
    let one = &all[at];
    let words = match one.kind {
        Kind::Answer | Kind::Excerpt => one.heard.clone(),
        Kind::Search => page.list.as_ref().and_then(|list| list.search.clone()),
        Kind::Language => Some(seen(page, all, at - 1, lang)),
        Kind::List if matches!(page.main, Some(id::MAIN | id::DECIDE)) => {
            Some(texts::text("a11y.list", lang, &[]))
        }
        Kind::List => Some(page.headline.clone()),
        _ => layout::text_of(page, one.part).map(|(_, text)| text),
    };
    words.unwrap()
}

/// The titles, and then each line: first as a whole, by its first cell, and then cell by cell.
fn lines_of(page: &Page, lang: Lang) -> Vec<String> {
    let list = page.list.as_ref().unwrap();
    let mut all: Vec<String> = list.columns.iter().map(|one| one.title.clone()).collect();
    for row in &list.rows {
        let mut cells: Vec<String> = row.cells.iter().map(|cell| cell.text.clone()).collect();
        cells.resize(list.columns.len(), String::new());
        if row.kind == RowKind::Unclear {
            cells[0] = format!("{} {}", texts::text("a11y.unclear", lang, &[]), cells[0]);
        }
        all.push(cells[0].clone());
        all.append(&mut cells);
    }
    all
}

/// The page with a name that Windows would change, wherever the person can have given one.
fn with_signs(mut page: Page) -> Page {
    let name = "R&D &&5%";
    if let Some(list) = &mut page.list {
        list.rows[0].cells[0].text = name.into();
    }
    if let Some(line) = page.excerpt.first_mut() {
        line.text = name.into();
    }
    if let Some(choice) = page.choices.first_mut() {
        choice.text = name.into();
    }
    for text in &mut page.small {
        if let Some((number, _)) = text.link {
            *text = Text::all_link(name.into(), number);
        }
    }
    page
}

/// Windows itself would leave out an `&`, the note of an answer, and the name of a list and of a field.
#[test]
fn a_reader_finds_the_words_that_the_others_see() {
    let mut wrong = Vec::new();
    for lang in Lang::ALL {
        let stage = Stage::new(lang);
        for name in [
            "hard",
            "changed-300",
            "home",
            "unclear",
            "cannot-quote",
            "alphabet",
        ] {
            let page = stage.shows_page(with_signs(page_of(name, lang)));
            let is_seen = |control: &HWND| style_of(*control) & WS_VISIBLE.0 != 0;
            let controls = stage.controls().into_iter().filter(is_seen);
            let handles: Vec<isize> = controls.map(|control| control.0 as isize).collect();
            let heard = stage.is_asked(move |automation| {
                let all = handles.into_iter().map(|one| names(&automation, one));
                all.collect::<Result<Vec<_>>>()
            });
            let all = wanted(&page, &stage.window.layout());
            assert_eq!(all.len(), heard.len());
            for (at, heard) in heard.iter().enumerate() {
                let (kind, must) = (all[at].kind, seen(&page, &all, at, lang));
                let parts = match kind {
                    Kind::Link => heard, // the link in the control has the keyboard
                    _ => &heard[..1],
                };
                // the signs for the direction behind a value are heard by nobody
                let is_right = |one: &String| *one == must || *one == as_a_sentence(&must, lang);
                if !parts.iter().all(is_right) {
                    wrong.push(format!("{}, {kind:?}: {must:?} is {heard:?}", page.name));
                }
                if kind == Kind::List {
                    let lines = &heard[2..]; // behind the name of the list and of its titles
                    let is_right = lines_of(&page, lang).starts_with(lines) && lines.len() > 20;
                    assert!(is_right, "{}: {lines:?}", page.name);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Of a dialog a reader says all words as soon as the person comes to it. Our class has a name that no reader knows.
#[test]
fn a_reader_takes_the_window_for_a_dialog() {
    let stage = Stage::new(Lang::En);
    stage.shows("changed-3");
    let window = stage.window.handle.0 as isize;
    let known = stage.is_asked(move |automation| {
        // SAFETY: only questions
        unsafe {
            let window = automation.ElementFromHandle(HWND(window as *mut _))?;
            let old: IUIAutomationLegacyIAccessiblePattern =
                window.GetCurrentPatternAs(UIA_LegacyIAccessiblePatternId)?;
            let new: IUIAutomationElement9 = window.cast()?;
            Ok((new.CurrentIsDialog()?.as_bool(), old.CurrentRole()?))
        }
    });
    assert_eq!(known, (true, ROLE_SYSTEM_DIALOG));
}

/// What comes to those who listen: the words, and for older readers only the place where the words are.
static WORDS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static PLACES: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// Takes the words. The crate has a macro for such an object, but only for those who name `windows-core` too.
#[repr(transparent)]
struct Ear(&'static IUIAutomationNotificationEventHandler_Vtbl);

static EAR: Ear = Ear(&IUIAutomationNotificationEventHandler_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: what_it_is,
        AddRef: it_stays,
        Release: it_stays,
    },
    HandleNotificationEvent: hears_words,
});

unsafe extern "system" fn what_it_is(
    ear: *mut c_void,
    asked: *const GUID,
    answer: *mut *mut c_void,
) -> HRESULT {
    // SAFETY: Windows gives two good addresses
    unsafe {
        let is_it = [IUnknown::IID, IUIAutomationNotificationEventHandler::IID].contains(&*asked);
        *answer = if is_it { ear } else { null_mut() };
        if is_it { S_OK } else { E_NOINTERFACE }
    }
}

/// As long as the program, so nobody has to count.
unsafe extern "system" fn it_stays(_: *mut c_void) -> u32 {
    1
}

unsafe extern "system" fn hears_words(
    _ear: *mut c_void,
    _sender: *mut c_void,
    _kind: NotificationKind,
    _how: NotificationProcessing,
    words: *mut c_void,
    _activity: *mut c_void,
) -> HRESULT {
    // SAFETY: the text lives as long as the call, and it still belongs to Windows afterwards
    let words = ManuallyDrop::new(unsafe { BSTR::from_raw(words.cast()) });
    let words = String::from_utf16_lossy(&words);
    WORDS.lock().unwrap().push(words);
    S_OK
}

unsafe extern "system" fn hears_a_place(
    _: HWINEVENTHOOK,
    _event: u32,
    window: HWND,
    _object: i32,
    _child: i32,
    _thread: u32,
    _time: u32,
) {
    PLACES.lock().unwrap().push(window.0 as isize);
}

/// Excel has saved, and the person still looks at Excel. Without this nobody would know it who does not see it.
#[test]
fn a_reader_is_told_when_there_is_news() {
    let stage = Stage::new(Lang::En);
    stage.shows("waiting");
    let window = stage.window.handle.0 as isize;
    let (begins, has_begun) = channel();
    let (end, is_over) = channel::<()>();
    let reader = reader(move |automation| {
        let ear = (&raw const EAR).cast_mut().cast();
        // SAFETY: the ear has the form that Windows wants, and it is never gone
        unsafe {
            let ear = IUIAutomationNotificationEventHandler::from_raw_borrowed(&ear);
            let window = automation.ElementFromHandle(HWND(window as *mut _))?;
            automation.AddNotificationEventHandler(&window, TreeScope_Subtree, None, ear)?;
            let _ = begins.send(());
            let _ = is_over.recv();
            automation.RemoveAllEventHandlers()
        }
    });
    stage.goes_on(|| has_begun.try_recv().is_ok() || reader.is_finished());
    let only = EVENT_OBJECT_LIVEREGIONCHANGED;
    let (here, how) = (process::id(), WINEVENT_OUTOFCONTEXT);
    // SAFETY: the function is there as long as the program
    let hook = unsafe { SetWinEventHook(only, only, None, Some(hears_a_place), here, 0, how) };

    let page = stage.shows("changed-3");
    let is_told = || {
        let news = (
            vec![page.said()],
            vec![stage.control(id::HEADLINE).0 as isize],
        );
        let told = || {
            (
                WORDS.lock().unwrap().clone(),
                PLACES.lock().unwrap().clone(),
            )
        };
        stage.goes_on(|| told() == news);
        let told = (
            take(&mut *WORDS.lock().unwrap()),
            take(&mut *PLACES.lock().unwrap()),
        );
        assert_eq!(told, news);
    };
    is_told();
    stage.window.appear();
    is_told();

    // SAFETY: the hook of above, and no other
    let _ = unsafe { UnhookWinEvent(hook) };
    drop(end);
    assert!(stage.goes_on(|| reader.is_finished()));
    reader.join().unwrap().unwrap();
}
