//! Files that the person drops on a window of ours.

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};

/// From now on `WM_DROPFILES` comes to this window.
pub fn accept_files(window: HWND) {
    // SAFETY: changes the style of a window of ours
    unsafe { DragAcceptFiles(window, true) };
}

/// What came with `WM_DROPFILES`. Once for each message: Windows gets its memory back here.
pub fn dropped(message: WPARAM) -> Vec<PathBuf> {
    let files = HDROP(message.0 as *mut _);
    let mut all = Vec::new();
    // SAFETY: the handle came with the message, and it is given back here
    unsafe {
        for at in 0..DragQueryFileW(files, u32::MAX, None) {
            let mut letters = vec![0; DragQueryFileW(files, at, None) as usize + 1];
            let count = DragQueryFileW(files, at, Some(&mut letters)) as usize;
            all.push(OsString::from_wide(letters.get(..count).unwrap_or_default()).into());
        }
        DragFinish(files);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::dropping;

    #[test]
    fn every_file_comes_with_all_its_letters() {
        let files = [r"C:\قهوة\list.csv", r"\\server\share\R&D (2).csv"];
        assert_eq!(dropped(dropping(&files)), files.map(PathBuf::from));
        assert_eq!(dropped(dropping(&[])), Vec::<PathBuf>::new());
    }
}
