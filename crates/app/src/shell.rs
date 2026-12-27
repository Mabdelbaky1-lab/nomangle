//! What we ask of Windows itself: start the program for a workbook, let the person choose a file, show a folder.

use std::ffi::{OsString, c_void};
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use nomangle_flow::texts::Words;
use nomangle_flow::world::{Lang, Stands};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{GUID, HRESULT, HSTRING, Interface, PCWSTR, PWSTR, Result, w};

use crate::files::{numbered, resolved};
use crate::{registry, store};

/// COM for one thread, as long as the value lives.
struct Com;

impl Com {
    fn start() -> Result<Com> {
        // SAFETY: only a wish. These are the two flags that Microsoft asks for before `ShellExecuteEx`
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.ok()?;
        Ok(Com)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: there is exactly one start for it
        unsafe { CoUninitialize() };
    }
}

/// Opens a file or a folder as a double click would. Excel may take half a minute to answer, so a thread of its own has to wait for it.
pub fn open(path: &Path, window: HWND) -> io::Result<()> {
    let _com = numbered(Com::start())?;
    let path = HSTRING::from(path);
    let mut wish = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI | SEE_MASK_FLAG_LOG_USAGE,
        hwnd: window,
        lpFile: PCWSTR(path.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: `wish` and `path` live as long as the call. It names no process to wait for: with a running Excel there is none
    numbered(unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY); // the other program comes to the front, not we
        ShellExecuteExW(&mut wish)
    })
}

/// Office still talks to a running Excel in a very old way. When that fails, its .exe is started with the name of the file.
pub fn open_workbook(workbook: &Path, window: HWND) -> io::Result<()> {
    let old_way_failed = Some(ERROR_DDE_FAIL.0.cast_signed());
    match open(workbook, window) {
        Err(error) if error.raw_os_error() == old_way_failed => match excel() {
            Some(excel) => Command::new(excel).arg(workbook).spawn().map(drop),
            None => Err(error),
        },
        answer => answer,
    }
}

fn excel() -> Option<PathBuf> {
    let key = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\excel.exe";
    let path = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE]
        .into_iter()
        .find_map(|root| registry::text(root, key, ""))?;
    Some(path.trim_matches('"').into())
}

/// The program for files with this end of their names, by the name that a person knows. `None`: this PC has none.
pub fn program_for(extension: &str) -> Option<String> {
    let _com = Com::start(); // without it Windows gives only a name that somebody has asked for before, and else "not found"
    let extension = HSTRING::from(extension);
    let mut letters = [0_u16; 260];
    let mut size = letters.len() as u32;
    // SAFETY: Windows writes at most `size` letters. Without the flag it can name its own window for choosing a program
    let answer = unsafe {
        AssocQueryStringW(
            ASSOCF_INIT_IGNOREUNKNOWN,
            ASSOCSTR_FRIENDLYAPPNAME,
            &extension,
            PCWSTR::null(),
            Some(PWSTR(letters.as_mut_ptr())),
            &mut size,
        )
    };
    let name = letters.split(|letter| *letter == 0).next()?;
    (answer == S_OK && !name.is_empty()).then(|| String::from_utf16_lossy(name))
}

/// Where this .exe stands: an entry in the right-click menu needs a place that stays.
pub fn stands(exe: &Path) -> Stands {
    if store::is_installed_from_there() {
        return Stands::Store;
    }
    stands_among(exe, &std::env::temp_dir(), downloads().as_deref())
}

fn stands_among(exe: &Path, temporary: &Path, downloads: Option<&Path>) -> Stands {
    let lies_in = |folder: &Path| match (resolved(exe), resolved(folder)) {
        (Ok(exe), Ok(folder)) => exe.starts_with(folder),
        _ => false,
    };
    if lies_in(temporary) {
        Stands::Temporary // Windows opens a .zip there
    } else if downloads.is_some_and(lies_in) {
        Stands::Downloads
    } else {
        Stands::Firm
    }
}

fn downloads() -> Option<PathBuf> {
    known_folder(&FOLDERID_Downloads)
}

fn known_folder(folder: &GUID) -> Option<PathBuf> {
    // SAFETY: the number of a folder, which lives longer than the call
    unsafe { SHGetKnownFolderPath(folder, KF_FLAG_DEFAULT, None) }
        .ok()
        .map(taken)
}

/// In the folders where programs keep their own things: `AppData\Local`, `LocalLow` and `Roaming`.
pub fn is_below_app_data(folder: &Path) -> bool {
    let folder = resolved(folder).unwrap_or_else(|_| folder.into());
    let places = [
        FOLDERID_LocalAppData,
        FOLDERID_LocalAppDataLow,
        FOLDERID_RoamingAppData,
    ];
    let mut places = places.iter().filter_map(known_folder);
    places.any(|place| folder.starts_with(resolved(&place).unwrap_or(place)))
}

/// A path that Windows made for us. Its memory goes back.
pub fn taken(text: PWSTR) -> PathBuf {
    // SAFETY: a text with a zero at its end, and nobody else has it
    unsafe {
        let path = OsString::from_wide(text.as_wide());
        CoTaskMemFree(Some(text.0.cast()));
        path.into()
    }
}

// ---- choosing a file ----

#[repr(C)]
struct FileType {
    name: PCWSTR,
    pattern: PCWSTR,
}

/// On the thread of the window. `None`: the person has changed their mind.
pub fn choose_csv(window: HWND, lang: Lang) -> io::Result<Option<PathBuf>> {
    let _com = numbered(Com::start())?;
    numbered(chosen(window, Words(lang)))
}

fn chosen(window: HWND, words: Words) -> Result<Option<PathBuf>> {
    let title = HSTRING::from(words.t("shell.dialog", &[]));
    let name = HSTRING::from(words.t("shell.filter", &[]));
    let types = [FileType {
        name: PCWSTR(name.as_ptr()),
        pattern: w!("*.csv;*.tsv;*.txt"),
    }];
    let only_files = FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR;
    // SAFETY: the texts live until the end of this function, and the window for choosing is gone before
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetTitle(&title)?;
        dialog.SetOptions(dialog.GetOptions()? | only_files)?;
        set_file_types(&dialog, &types)?;
        match dialog.Show(Some(window)) {
            Err(error) if error.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
            answer => answer?,
        }
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        Ok(Some(taken(path)))
    }
}

/// The crate has this function in a part that nothing else here needs, so it is found by its place: behind the three of `IUnknown` and `Show`.
///
/// # Safety
/// The texts of `types` have to live until this call is over.
unsafe fn set_file_types(dialog: &IFileOpenDialog, types: &[FileType]) -> Result<()> {
    type SetFileTypes = unsafe extern "system" fn(*mut c_void, u32, *const FileType) -> HRESULT;
    const PLACE: usize = 4;
    let raw = dialog.as_raw();
    // SAFETY: a COM object begins with the address of the list of its functions. The order of `IFileDialog` stands in `shobjidl_core.h` and never changes
    unsafe {
        let functions = *raw.cast::<*const *const c_void>();
        let function: SetFileTypes = std::mem::transmute(*functions.add(PLACE));
        function(raw, types.len() as u32, types.as_ptr()).ok()
    }
}

// ---- showing a file in its folder ----

// In the crate these two belong to a part that nothing else here needs. `List` is Windows' own form of a path
type List = *mut c_void;
windows::core::link!("shell32.dll" "system" fn SHParseDisplayName(name: PCWSTR, context: *const c_void, list: *mut List, asked: u32, found: *mut u32) -> HRESULT);
windows::core::link!("shell32.dll" "system" fn SHOpenFolderAndSelectItems(list: List, count: u32, items: *const List, flags: u32) -> HRESULT);

/// The folder in the Explorer, with this file selected. A thread of its own does it, like `open`.
pub fn show_in_folder(file: &Path) -> io::Result<()> {
    let _com = numbered(Com::start())?;
    let name = HSTRING::from(file);
    let mut list = std::ptr::null_mut();
    // SAFETY: the first call fills `list`, the second one reads it, and the third one gives its memory back
    numbered(unsafe {
        let made = SHParseDisplayName(
            PCWSTR(name.as_ptr()),
            std::ptr::null(),
            &mut list,
            0,
            std::ptr::null_mut(),
        );
        made.and_then(|| {
            let shown = SHOpenFolderAndSelectItems(list, 0, std::ptr::null(), 0);
            CoTaskMemFree(Some(list));
            shown.ok()
        })
    })
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::Duration;

    use windows::Win32::UI::Controls::CBEM_GETEDITCONTROL;

    use super::*;
    use crate::kit::win32::{first_window, send, send_text, text_of};
    use crate::testing::{Folder, Screen, windows_of};

    // The parts of the dialog: `cmb13` and `cmb1` in `Dlgs.h`
    const NAME: i32 = 1148;
    const KINDS: i32 = 1136;

    /// `does`: what somebody does with the dialog, again and again until it is gone, because it does not listen in its first moment.
    /// -> the file, and what the dialog calls the kinds of files
    fn asked(lang: Lang, does: impl Fn(HWND) + Send + 'static) -> (Option<PathBuf>, String) {
        let title = Words(lang).t("shell.dialog", &[]);
        let person = thread::spawn(move || {
            let mut kinds = String::new();
            loop {
                thread::sleep(Duration::from_millis(300));
                let mut windows = windows_of(std::process::id()).into_iter();
                match windows.find(|window| text_of(*window) == title) {
                    Some(dialog) => {
                        let known = text_of(part(dialog, KINDS));
                        if !known.is_empty() {
                            kinds = known;
                            does(dialog);
                        }
                    }
                    None if kinds.is_empty() => {} // it is still on its way
                    None => return kinds,
                }
            }
        });
        let chosen = choose_csv(HWND::default(), lang).unwrap();
        (chosen, person.join().unwrap())
    }

    fn part(dialog: HWND, number: i32) -> HWND {
        // SAFETY: asks for a handle
        unsafe { GetDlgItem(Some(dialog), number) }.unwrap_or_default()
    }

    /// The dialog belongs to Windows. Only a real one can say that it has understood our title and our kinds of files.
    #[test]
    fn the_dialog_of_windows_gives_back_what_the_person_has_chosen() {
        let (_screen, folder) = (Screen::mine(60), Folder::new("choose"));
        let csv = folder.0.join("prices.csv");
        std::fs::write(&csv, "Item,Price\n").unwrap();
        let name = csv.display().to_string();
        let (chosen, kinds) = asked(Lang::En, move |dialog| {
            let field = send(part(dialog, NAME), CBEM_GETEDITCONTROL, 0, 0);
            send_text(HWND(field as *mut _), WM_SETTEXT, 0, &name);
            send(dialog, WM_COMMAND, IDOK.0 as usize, 0);
        });
        assert_eq!(chosen, Some(csv));
        assert!(kinds.starts_with("CSV files"), "{kinds}"); // Windows may write the ends of the names behind it

        let (chosen, kinds) = asked(Lang::Ar, |dialog| {
            send(dialog, WM_COMMAND, IDCANCEL.0 as usize, 0);
        });
        assert_eq!(chosen, None);
        assert!(kinds.starts_with("ملفات CSV"), "{kinds}");
    }

    #[test]
    fn a_file_is_shown_in_its_folder() {
        let (_screen, folder) = (Screen::mine(60), Folder::new("show"));
        let csv = folder.0.join("prices.csv");
        std::fs::write(&csv, "Item,Price\n").unwrap();
        show_in_folder(&csv).unwrap();
        let name = folder.0.file_name().unwrap().to_string_lossy();
        // SAFETY: asks for a number
        let is_seen = |window| unsafe { IsWindowVisible(window) }.as_bool();
        let explorer =
            || first_window(|window| is_seen(window) && text_of(window).contains(&*name));
        let window = loop {
            match explorer() {
                Some(window) => break window,
                None => thread::sleep(Duration::from_millis(100)),
            }
        };
        // SAFETY: a message without anything in it
        unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
        while explorer().is_some() {
            thread::sleep(Duration::from_millis(100));
        }
    }

    #[test]
    fn a_place_that_does_not_stay_is_noticed() {
        let folder = Folder::new("stands");
        let place = |name: &str| {
            let folder = folder.0.join(name);
            std::fs::create_dir_all(folder.join("deep")).unwrap();
            let exe = folder.join("deep").join("nomangle.exe");
            std::fs::write(&exe, "").unwrap();
            (folder, exe)
        };
        let ((temporary, in_zip), (downloads, loaded)) = (place("Temp"), place("Downloads"));
        let (_, firm) = place("Downloads of old");
        let stands = |exe: &Path| {
            let other_letters = temporary.to_string_lossy().to_uppercase();
            stands_among(exe, Path::new(&other_letters), Some(&downloads))
        };
        assert_eq!(stands(&in_zip), Stands::Temporary);
        assert_eq!(stands(&loaded), Stands::Downloads);
        assert_eq!(stands(&firm), Stands::Firm);
        assert_eq!(
            super::stands(&in_zip),
            Stands::Temporary,
            "the test stands in %TEMP%"
        );
    }

    #[test]
    fn a_file_that_is_not_there_cannot_be_opened() {
        let folder = Folder::new("open");
        let missing = folder.0.join("missing.xlsx");
        let number = |answer: io::Result<()>| answer.unwrap_err().raw_os_error();
        assert_eq!(number(open(&missing, HWND::default())), Some(2));
        assert_eq!(number(show_in_folder(&missing)), Some(2));
    }
}
