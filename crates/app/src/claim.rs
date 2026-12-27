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
use windows::Win32::System::Recovery::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Owned, w};

use crate::files::{resolved, tells_capitals_apart};
use crate::kit::win32::first_window;

/// What this program works on at the moment.
pub struct Claims {
    /// Belongs to the name: two persons on one PC do not write the same notes.
    home: PathBuf,
    /// `None` in a terminal.
    window: Option<HWND>,
    ours: RefCell<HashMap<String, Claim>>,
}

struct Claim {
    csv: PathBuf,
    _name: Owned<HANDLE>,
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
        let name = name_of(&self.home, csv);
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
        let claim = Claim {
            csv: csv.into(),
            _name: claim,
        };
        ours.insert(name, claim);
        self.wants_to_come_back(&ours);
        true
    }

    pub fn give_back(&self, csv: &Path) {
        // somebody can have moved the CSV in the meantime, and then its name would be another one than the one that was taken
        let mut ours = self.ours.borrow_mut();
        let mut taken = ours.iter().filter(|(_, claim)| claim.csv == csv);
        let taken = taken.next().map(|(name, _)| name.clone());
        let name = taken.unwrap_or_else(|| name_of(&self.home, csv));
        let claim = ours.remove(&name);
        if let (Some(_), Some(window)) = (claim, self.window) {
            // SAFETY: as above
            let _ = unsafe { RemovePropW(window, &HSTRING::from(&name)) };
        }
        self.wants_to_come_back(&ours);
    }

    /// The Store puts a newer version in our place, or Windows starts anew in the night and opens Excel again. Then nobody would look at the workbook, and
    /// the person would save and believe that it is in the CSV. So we ask Windows to start us again too, with the CSV that is open here. It does not always
    /// do it. Then the list comes when the person opens the CSV with us the next time.
    fn wants_to_come_back(&self, ours: &HashMap<String, Claim>) {
        if self.window.is_none() {
            return;
        }
        // for Windows an empty text takes the wish back
        let words = ours.values().next().map(|claim| come_back_with(&claim.csv));
        let how = RESTART_NO_CRASH | RESTART_NO_HANG;
        // SAFETY: a text that ends with a zero and lives longer than the call. A path that is too long for Windows is an error, and then nothing is wished
        let _ =
            unsafe { RegisterApplicationRestart(&HSTRING::from(words.unwrap_or_default()), how) };
    }
}

/// Asks the window that has this CSV to come to the front. False: there is none that we can see. Somebody has started the program as an
/// administrator, or is at work in another session of this PC.
pub fn call_the_other(home: &Path, csv: &Path) -> bool {
    let Some(window) = window_that_wears(&name_of(home, csv)) else {
        return false;
    };
    // SAFETY: only numbers. The person has just started this program, so it may give away the right to be in front
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        PostMessageW(Some(window), *COME_TO_THE_FRONT, WPARAM(0), LPARAM(0)).is_ok()
    }
}

/// What stands behind the name of the program then. No path of Windows has a quotation mark in it.
fn come_back_with(csv: &Path) -> String {
    format!("-- \"{}\"", csv.display())
}

fn name_of(home: &Path, csv: &Path) -> String {
    let csv = resolved(csv).unwrap_or_else(|_| csv.into());
    let mut letters = csv.display().to_string();
    if !tells_capitals_apart(&csv) {
        letters = letters.to_lowercase();
    }
    let text = format!("{}\n{letters}", home.display().to_string().to_lowercase());
    let sign: String = Sha256::digest(text)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("NoMangle-{sign}")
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

fn window_that_wears(name: &str) -> Option<HWND> {
    let name = HSTRING::from(name);
    // SAFETY: asks for a number by a name
    first_window(|window| unsafe { GetPropW(window, &name) } == ANYTHING)
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Threading::GetCurrentProcess;
    use windows::core::PWSTR;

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
        assert!(!call_the_other(&folder.0, &csv), "nobody has it");
        assert!(first.take(&csv) && !second.take(&csv));
        assert!(call_the_other(&folder.0, &csv));
        assert_eq!(window.next_message(), Some(*COME_TO_THE_FRONT));
        assert_eq!(wish(), Some(format!("-- \"{}\"", csv.display())));
        first.give_back(&csv);
        assert!(!call_the_other(&folder.0, &csv));
        assert_eq!(wish(), None, "no CSV is open, so nothing has to come back");
    }

    /// With which words Windows would start this program again after an update or in the morning.
    fn wish() -> Option<String> {
        let mut letters = [0_u16; 1100];
        let mut length = letters.len() as u32;
        // SAFETY: Windows writes at most `length` letters
        let answer = unsafe {
            let room = Some(PWSTR(letters.as_mut_ptr()));
            GetApplicationRestartSettings(GetCurrentProcess(), room, &mut length, None)
        };
        let words = letters.split(|letter| *letter == 0).next()?;
        (answer.is_ok() && !words.is_empty()).then(|| String::from_utf16_lossy(words))
    }

    /// Two files that differ in one capital letter only, in a folder that knows the difference. On a Windows that cannot make such a folder there is nothing
    /// to see, and the test says so.
    #[test]
    fn two_files_that_differ_in_capitals_belong_to_two_programs() {
        let folder = Folder::new("capitals");
        let csv = folder.0.join("List.csv");
        let other = folder.0.join("list.csv");
        std::fs::write(&csv, "a").unwrap();
        assert!(!tells_capitals_apart(&csv) && !tells_capitals_apart(&other));
        std::fs::remove_file(&csv).unwrap();
        let marked = std::process::Command::new("fsutil")
            .args(["file", "setCaseSensitiveInfo"])
            .arg(&folder.0)
            .arg("enable")
            .status();
        if !marked.is_ok_and(|status| status.success()) {
            println!("fsutil: this Windows makes no such folder, so nothing was tried");
            return;
        }
        std::fs::write(&csv, "a").unwrap();
        std::fs::write(&other, "b").unwrap();
        assert!(tells_capitals_apart(&csv) && tells_capitals_apart(&other));
        let (one, two) = (Claims::new(&folder.0, None), Claims::new(&folder.0, None));
        assert!(one.take(&csv) && two.take(&other));
        assert!(!two.take(&csv) && !one.take(&other));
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
