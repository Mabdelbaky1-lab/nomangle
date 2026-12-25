//! Reading and writing what Windows keeps for this person. All keys of ours are below `HKEY_CURRENT_USER`.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;
use windows::core::HSTRING;

pub fn number(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let (mut value, mut size) = (0_u32, size_of::<u32>() as u32);
    // SAFETY: Windows writes at most `size` bytes, and `value` has as many
    let answer = unsafe {
        let room = Some((&raw mut value).cast());
        let (key, name) = (HSTRING::from(key), HSTRING::from(name));
        RegGetValueW(
            root,
            &key,
            &name,
            RRF_RT_REG_DWORD,
            None,
            room,
            Some(&mut size),
        )
    };
    (answer == ERROR_SUCCESS).then_some(value)
}

pub fn text(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut size = 0;
    // SAFETY: without room for the value Windows only says how many bytes it needs
    let answer = unsafe {
        RegGetValueW(
            root,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
    };
    if answer != ERROR_SUCCESS {
        return None;
    }
    let mut letters = vec![0_u16; (size as usize).div_ceil(2)];
    // SAFETY: Windows writes at most `size` bytes, and `letters` has as many. A value that has grown in between is an error, not a longer answer
    let answer = unsafe {
        let room = Some(letters.as_mut_ptr().cast());
        RegGetValueW(
            root,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            room,
            Some(&mut size),
        )
    };
    letters.truncate((size as usize / 2).saturating_sub(1)); // the zero at the end is counted
    (answer == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&letters))
}
