//! Reading, swapping and watching files. Tried only against the types until `tests/windows/probe.py` and `like_excel.py` are green.

use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::RestartManager::*;
use windows::core::*;

/// `new` takes the place of `csv`, and the old CSV gets the name `old`. All three are in the same folder. The backup exists already.
/// After an error the caller looks: is there a file called `csv`? If not, `old` is the CSV and must get its name back.
pub fn swap(csv: &HSTRING, new: &HSTRING, old: &HSTRING) -> Result<()> {
    let start = Instant::now();
    loop {
        // 0: every loss of rights or marks is an error, and not something that happens in silence
        let Err(error) =
            (unsafe { ReplaceFileW(csv, new, old, REPLACE_FILE_FLAGS(0), None, None) })
        else {
            return Ok(());
        };
        if WIN32_ERROR::from_error(&error) == Some(ERROR_UNABLE_TO_MOVE_REPLACEMENT_2) {
            // The worst moment: the old CSV is already called `old`, and the new one is not in its place yet. First give the name back
            unsafe { MoveFileExW(old, csv, MOVEFILE_WRITE_THROUGH)? };
        }
        if start.elapsed() > Duration::from_secs(3) || !worth_another_try(&error) {
            return Err(error); // nothing has changed, `new` still exists
        }
        sleep(Duration::from_millis(100));
    }
}

fn worth_another_try(error: &Error) -> bool {
    matches!(
        WIN32_ERROR::from_error(error),
        Some(
            ERROR_ACCESS_DENIED
                | ERROR_SHARING_VIOLATION
                | ERROR_LOCK_VIOLATION
                | ERROR_USER_MAPPED_FILE
                | ERROR_UNABLE_TO_REMOVE_REPLACED
                | ERROR_UNABLE_TO_MOVE_REPLACEMENT
                | ERROR_UNABLE_TO_MOVE_REPLACEMENT_2
        )
    )
}

/// The programs on this PC that have the file open. An empty list means: nobody.
pub fn holders(file: &HSTRING) -> Result<Vec<RM_PROCESS_INFO>> {
    let (mut session, mut key) = (0, [0u16; CCH_RM_SESSION_KEY as usize + 1]);
    unsafe { RmStartSession(&mut session, None, PWSTR(key.as_mut_ptr())).ok()? };
    let ask = || unsafe {
        RmRegisterResources(session, Some(&[PCWSTR(file.as_ptr())]), None, None).ok()?;
        let mut list: Vec<RM_PROCESS_INFO> = Vec::new();
        loop {
            let (mut needed, mut have, mut reasons) = (0, list.len() as u32, 0);
            let room = (have > 0).then_some(list.as_mut_ptr());
            match RmGetList(session, &mut needed, &mut have, room, &mut reasons) {
                ERROR_MORE_DATA => list.resize_with(needed as usize + 4, Default::default),
                answer => {
                    answer.ok()?;
                    list.truncate(have as usize);
                    return Ok(list);
                }
            }
        }
    };
    let answer = ask();
    let _ = unsafe { RmEndSession(session) };
    answer
}
