//! Only one program of ours works on a CSV at a time: two would write the same notes, and one of them would lose a version.
//!
//! Windows keeps a name for each CSV, as long as the program that asked for it runs. The window of that program wears the same name, so a second start for
//! the CSV finds it and lets it come to the front.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use sha2::{Digest, Sha256};
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Owned, w};

use crate::files::resolved;

/// What this program works on at the moment.
pub struct Claims {
    /// Belongs to the name: two persons on one PC do not write the same notes.
    home: PathBuf,
    /// `None` in a terminal.
    window: Option<HWND>,
    ours: RefCell<HashMap<String, Owned<HANDLE>>>,
}

impl Claims {
    pub fn new(home: &Path, window: Option<HWND>) -> Claims {
        Claims {
            home: home.into(),
            window,
            ours: RefCell::default(),
        }
    }

    /// True: it is ours until `give_back`. False: another program has it.
    pub fn take(&self, csv: &Path) -> bool {
        let name = self.name_of(csv);
        let mut ours = self.ours.borrow_mut();
        if ours.contains_key(&name) {
            return true;
        }
        let Some(claim) = claim(&name) else {
            return false;
        };
        if let Some(window) = self.window {
            // SAFETY: a window of this program, and a number that nobody follows
            let _ = unsafe { SetPropW(window, &HSTRING::from(&name), Some(ANYTHING)) };
        }
        ours.insert(name, claim);
        true
    }

    pub fn give_back(&self, csv: &Path) {
        let name = self.name_of(csv);
        let claim = self.ours.borrow_mut().remove(&name);
        if let (Some(_), Some(window)) = (claim, self.window) {
            // SAFETY: as above
            let _ = unsafe { RemovePropW(window, &HSTRING::from(&name)) };
        }
    }

    /// Asks the window that has this CSV to come to the front. False: there is none that we can see. Somebody has started the program as an
    /// administrator, or is at work in another session of this PC.
    pub fn call_the_other(&self, csv: &Path) -> bool {
        let Some(window) = window_that_wears(&self.name_of(csv)) else {
            return false;
        };
        // SAFETY: only numbers. The person has just started this program, so it may give away the right to be in front
        unsafe {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            PostMessageW(Some(window), *COME_TO_THE_FRONT, WPARAM(0), LPARAM(0)).is_ok()
        }
    }

    fn name_of(&self, csv: &Path) -> String {
        let csv = resolved(csv).unwrap_or_else(|_| csv.into());
        let text = format!("{}\n{}", self.home.display(), csv.display());
        let sign: String = Sha256::digest(text.to_lowercase())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!("NoMangle-{sign}")
    }
}

/// The message that a window of ours gets from a second start. Every program that asks for this name gets the same number.
pub static COME_TO_THE_FRONT: LazyLock<u32> = LazyLock::new(|| {
    // SAFETY: only a text
    unsafe { RegisterWindowMessageW(w!("NoMangle.ComeToTheFront")) }
});

const ANYTHING: HANDLE = HANDLE(std::ptr::without_provenance_mut(1));

/// `None`: another program has it. When Windows cannot answer at all, there is no reason to refuse the work.
fn claim(name: &str) -> Option<Owned<HANDLE>> {
    let name = HSTRING::from(format!(r"Global\{name}")); // the same person can be at work in two sessions
    // SAFETY: the handle has one owner, who closes it
    unsafe {
        SetLastError(ERROR_SUCCESS);
        match CreateMutexW(None, false, &name) {
            Ok(claim) => {
                let is_there_already = GetLastError() == ERROR_ALREADY_EXISTS;
                let claim = Owned::new(claim);
                (!is_there_already).then_some(claim)
            }
            Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => None, // started as an administrator
            Err(_) => Some(Owned::new(HANDLE::default())),
        }
    }
}

struct Search {
    name: HSTRING,
    found: Option<HWND>,
}

fn window_that_wears(name: &str) -> Option<HWND> {
    let mut search = Search {
        name: HSTRING::from(name),
        found: None,
    };
    // SAFETY: `search` lives longer than the call. The answer only says that the search ended early
    let _ = unsafe { EnumWindows(Some(look_at), LPARAM((&raw mut search) as isize)) };
    search.found
}

extern "system" fn look_at(window: HWND, search: LPARAM) -> BOOL {
    // SAFETY: `window_that_wears` gives its own value, and nobody else uses it during the call
    let search = unsafe { &mut *(search.0 as *mut Search) };
    // SAFETY: asks for a number by a name
    if unsafe { GetPropW(window, &search.name) } == ANYTHING {
        search.found = Some(window);
    }
    search.found.is_none().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn a_csv_belongs_to_one_program_at_a_time() {
        let folder = Folder::new("claim");
        let (csv, other) = (folder.0.join("list.csv"), folder.0.join("other.csv"));
        std::fs::write(&csv, "a").unwrap();
        let same = folder.0.join("LIST.CSV");
        let (one, two) = (Claims::new(&folder.0, None), Claims::new(&folder.0, None));
        assert!(one.take(&csv));
        assert!(one.take(&same), "it is ours already");
        assert!(!two.take(&same));
        assert!(two.take(&other), "another file");
        let somebody_else = Claims::new(&folder.0.join("another home"), None);
        assert!(somebody_else.take(&csv));
        two.give_back(&csv);
        assert!(!two.take(&csv), "only the owner can give it back");
        one.give_back(&csv);
        assert!(two.take(&csv));
        drop(two);
        assert!(
            one.take(&other),
            "the end of a program gives everything back"
        );
    }

    #[test]
    fn a_second_start_finds_the_window_of_the_first() {
        let folder = Folder::new("call");
        let csv = folder.0.join("list.csv");
        let window = TestWindow::new();
        let first = Claims::new(&folder.0, Some(window.0));
        let second = Claims::new(&folder.0, None);
        assert!(!second.call_the_other(&csv), "nobody has it");
        assert!(first.take(&csv) && !second.take(&csv));
        assert!(second.call_the_other(&csv));
        assert_eq!(window.next_message(), Some(*COME_TO_THE_FRONT));
        first.give_back(&csv);
        assert!(!second.call_the_other(&csv));
    }

    /// Hidden, and of a class that Windows brings along.
    struct TestWindow(HWND);

    impl TestWindow {
        fn new() -> TestWindow {
            let (style, outer) = (WS_POPUP, WINDOW_EX_STYLE(0));
            // SAFETY: a window of this thread, closed at the end of the test
            let window = unsafe {
                CreateWindowExW(
                    outer,
                    w!("Static"),
                    w!(""),
                    style,
                    0,
                    0,
                    0,
                    0,
                    None,
                    None,
                    None,
                    None,
                )
            };
            TestWindow(window.unwrap())
        }
        fn next_message(&self) -> Option<u32> {
            let mut message = MSG::default();
            let ours = *COME_TO_THE_FRONT;
            // SAFETY: fills `message`
            let there = unsafe { PeekMessageW(&mut message, Some(self.0), ours, ours, PM_REMOVE) };
            there.as_bool().then_some(message.message)
        }
    }

    impl Drop for TestWindow {
        fn drop(&mut self) {
            // SAFETY: made by `new`, on this thread
            let _ = unsafe { DestroyWindow(self.0) };
        }
    }
}
