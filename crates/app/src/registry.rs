//! Reading and writing what Windows keeps for this person. All keys of ours are below `HKEY_CURRENT_USER`.

use std::io;

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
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

/// An empty `name` stands for the value of the key itself.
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

/// Makes the key too, when it is not there.
pub fn set_text(key: &str, name: &str, value: &str) -> io::Result<()> {
    let letters: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let size = size_of_val(letters.as_slice()) as u32;
    // SAFETY: Windows copies `size` bytes, and `letters` has as many
    let answer = unsafe {
        let (key, name) = (HSTRING::from(key), HSTRING::from(name));
        let value = Some(letters.as_ptr().cast());
        RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, REG_SZ.0, value, size)
    };
    done(answer)
}

/// With everything below it. Nothing happens when it is not there.
pub fn remove_key(key: &str) -> io::Result<()> {
    // SAFETY: reads one text
    gone(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(key)) })
}

/// Nothing happens when it is not there.
pub fn remove_value(key: &str, name: &str) -> io::Result<()> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    // SAFETY: reads two texts
    gone(unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name) })
}

fn gone(answer: WIN32_ERROR) -> io::Result<()> {
    if answer == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    done(answer)
}

fn done(answer: WIN32_ERROR) -> io::Result<()> {
    if answer == ERROR_SUCCESS {
        return Ok(());
    }
    Err(io::Error::from_raw_os_error(answer.0.cast_signed()))
}
