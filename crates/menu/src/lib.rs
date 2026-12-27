//! "Edit with NoMangle" in the right-click menu of a CSV file, for the program from the Microsoft Store.
//!
//! A program from there cannot write its entry into the registry. Windows loads this library into a small program of its own, never into the Explorer, asks
//! it what shall stand in the menu, and tells it when somebody has clicked. `packaging/store/AppxManifest.xml` says so to Windows.
#![cfg(windows)]

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::process::Command;

use nomangle_app::command::MOST_WINDOWS;
use nomangle_app::shell::taken;
use nomangle_app::store::Wishes;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{IBindCtx, IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{
    BOOL, Error, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Ref, Result, implement,
};

/// The number by which Windows knows the entry. It stands in the manifest of the package too.
const ENTRY: GUID = GUID::from_u128(0x66d4063f_ce25_4011_ac7d_605310161310);
const PROGRAM: &str = "nomangle.exe";

#[implement(IExplorerCommand)]
struct Entry;

impl IExplorerCommand_Impl for Entry_Impl {
    fn GetTitle(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        given(&Wishes::of_this_person().command())
    }

    fn GetIcon(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        given(&format!("{},0", program()?.display()))
    }

    fn GetToolTip(&self, _: Ref<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(ENTRY)
    }

    /// Not there when the person does not want it, and not for something that has no place on a disk, as a file inside a .zip. Grey when more files are marked
    /// than the program opens: with a click on it some of them would not open, and nobody would see which.
    fn GetState(&self, marked: Ref<IShellItemArray>, _may_be_slow: BOOL) -> Result<u32> {
        let is_wanted = Wishes::of_this_person().show_the_entry();
        let (count, can_be_opened) = marked.as_ref().map_or((0, true), |marked| {
            (count_of(marked), !files_in(marked).is_empty())
        });
        Ok(state_for(count, is_wanted && can_be_opened))
    }

    fn Invoke(&self, marked: Ref<IShellItemArray>, _: Ref<IBindCtx>) -> Result<()> {
        let files = files_in(marked.ok()?);
        if files.is_empty() {
            return Ok(());
        }
        let mut program = Command::new(program()?);
        let started = program.arg("--").args(files).spawn()?;
        // SAFETY: only a number. The person has clicked, so the window may stand in front. When Windows says no, it blinks in the taskbar
        let _ = unsafe { AllowSetForegroundWindow(started.id()) };
        Ok(())
    }

    fn GetFlags(&self) -> Result<u32> {
        Ok(ECF_DEFAULT.0.cast_unsigned())
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        Err(E_NOTIMPL.into())
    }
}

fn state_for(count: usize, is_there: bool) -> u32 {
    let state = match is_there {
        false => ECS_HIDDEN,
        true if count > MOST_WINDOWS => ECS_DISABLED,
        true => ECS_ENABLED,
    };
    state.0.cast_unsigned()
}

fn count_of(marked: &IShellItemArray) -> usize {
    // SAFETY: Windows lends us the list for as long as this call lasts
    unsafe { marked.GetCount() }.unwrap_or(0) as usize
}

/// What the person has marked, as far as it lies on a disk. The program opens a window for each file, so it does not take more of them than it does otherwise.
fn files_in(marked: &IShellItemArray) -> Vec<PathBuf> {
    // SAFETY: Windows lends us the list for as long as this call lasts. Each path is made for us, and `taken` gives its memory back
    unsafe {
        let count = count_of(marked).min(MOST_WINDOWS);
        let items = (0..count as u32).filter_map(|place| marked.GetItemAt(place).ok());
        let paths = items.filter_map(|item| item.GetDisplayName(SIGDN_FILESYSPATH).ok());
        paths.map(taken).collect()
    }
}

/// It lies beside this library, wherever Windows has put the package.
fn program() -> Result<PathBuf> {
    const LONGEST: usize = 32768; // no path of Windows is longer
    let (mut library, mut letters) = (HMODULE::default(), vec![0_u16; LONGEST]);
    // SAFETY: the address of a function in this library says which library is meant. Windows writes at most as many letters as there is room for
    let length = unsafe {
        let how =
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        GetModuleHandleExW(how, PCWSTR(program as *const u16), &mut library)?;
        GetModuleFileNameW(Some(library), &mut letters) as usize
    };
    match length {
        0 => Err(Error::from_thread()),
        _ => Ok(PathBuf::from(OsString::from_wide(&letters[..length])).with_file_name(PROGRAM)),
    }
}

/// A text for Windows, which frees its memory.
fn given(text: &str) -> Result<PWSTR> {
    // SAFETY: Windows copies the text
    unsafe { SHStrDupW(&HSTRING::from(text)) }
}

/// Windows never asks for an entry itself, but for somebody who makes entries.
#[implement(IClassFactory)]
struct Maker;

impl IClassFactory_Impl for Maker_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        kind: *const GUID,
        made: *mut *mut c_void,
    ) -> Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        // SAFETY: Windows gives the number of an interface and a place for the answer
        unsafe { IExplorerCommand::from(Entry).query(kind, made).ok() }
    }

    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

/// Here Windows begins.
///
/// # Safety
///
/// Only Windows calls it: `class` and `kind` are numbers of its own, and `made` is a place for the answer.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    class: *const GUID,
    kind: *const GUID,
    made: *mut *mut c_void,
) -> HRESULT {
    if class.is_null() || kind.is_null() || made.is_null() {
        return E_POINTER;
    }
    // SAFETY: none of the three is null, and Windows says that they are what they must be
    unsafe {
        *made = std::ptr::null_mut();
        match *class == ENTRY {
            true => IClassFactory::from(Maker).query(kind, made),
            false => CLASS_E_CLASSNOTAVAILABLE,
        }
    }
}

/// The library stays until the small program of Windows ends, a few seconds after the last menu.
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}

#[cfg(test)]
mod tests {
    use std::fs;

    use nomangle_app::files;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    use super::*;

    /// As Windows does it.
    fn entry() -> IExplorerCommand {
        let mut maker = std::ptr::null_mut();
        // SAFETY: two numbers and a place for the answer. What comes back belongs to us
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            DllGetClassObject(&ENTRY, &IClassFactory::IID, &mut maker)
                .ok()
                .unwrap();
            let maker = IClassFactory::from_raw(maker);
            maker.CreateInstance(None).unwrap()
        }
    }

    fn marked(path: &str) -> IShellItemArray {
        // SAFETY: Windows makes both for us
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None).unwrap();
            SHCreateShellItemArrayFromShellItem(&item).unwrap()
        }
    }

    fn resolved(path: &std::path::Path) -> PathBuf {
        files::resolved(path).unwrap()
    }

    fn told(text: Result<PWSTR>) -> String {
        taken(text.unwrap()).to_string_lossy().into_owned()
    }

    #[test]
    fn windows_learns_what_shall_stand_in_the_menu() {
        let entry = entry();
        // SAFETY: a call into this library
        unsafe {
            let title = told(entry.GetTitle(None));
            assert!(title.contains("NoMangle"), "{title}");
            assert!(!title.contains(['\u{2068}', '\u{2069}']), "{title:?}");
            let sign = told(entry.GetIcon(None));
            assert!(sign.ends_with(r"\nomangle.exe,0"), "{sign}");
            assert_eq!(entry.GetCanonicalName().unwrap(), ENTRY);
            assert_eq!(entry.GetToolTip(None).unwrap_err().code(), E_NOTIMPL);
        }
    }

    #[test]
    fn only_a_file_on_a_disk_has_the_entry() {
        let entry = entry();
        let csv = std::env::temp_dir().join(format!("nomangle menu {}.csv", std::process::id()));
        fs::write(&csv, "a,b\r\n").unwrap();
        let (file, this_pc) = (
            marked(&csv.to_string_lossy()),
            marked("shell:MyComputerFolder"),
        );
        // Windows can write the folder for temporary files in a short way
        let found: Vec<_> = files_in(&file).iter().map(|path| resolved(path)).collect();
        assert_eq!(found, [resolved(&csv)]);
        assert!(files_in(&this_pc).is_empty());
        // SAFETY: a call into this library
        let state = |marked: &IShellItemArray| unsafe { entry.GetState(marked, false) }.unwrap();
        assert_eq!(state(&this_pc), ECS_HIDDEN.0.cast_unsigned());
        assert_eq!(state(&file), ECS_ENABLED.0.cast_unsigned());
        fs::remove_file(csv).unwrap();
    }

    #[test]
    fn more_files_than_we_open_make_the_entry_grey() {
        let states = [(1, true), (10, true), (11, true), (11, false)];
        let states = states.map(|(count, is_there)| state_for(count, is_there));
        let must = [ECS_ENABLED, ECS_ENABLED, ECS_DISABLED, ECS_HIDDEN];
        assert_eq!(states, must.map(|state| state.0.cast_unsigned()));
    }

    #[test]
    fn whoever_asks_for_something_else_gets_nothing() {
        let mut made = std::ptr::null_mut();
        let other = GUID::from_u128(1);
        // SAFETY: numbers and a place for the answer
        let answer = unsafe { DllGetClassObject(&other, &IClassFactory::IID, &mut made) };
        assert_eq!(answer, CLASS_E_CLASSNOTAVAILABLE);
        assert!(made.is_null());
    }

    #[test]
    fn the_package_names_the_same_entry() {
        let manifest = include_str!("../../../packaging/store/AppxManifest.xml");
        let number = format!("{ENTRY:?}");
        assert_eq!(manifest.matches(&number).count(), 2, "{number}");
    }
}
