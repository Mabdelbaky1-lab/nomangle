//! What Windows does with our files. Every step waits up to three seconds for other programs, and every error keeps the number of Windows.
//! What the numbers mean stands in `trouble.rs`.

use std::ffi::{OsStr, OsString, c_void};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::{Component, Path, PathBuf, Prefix};

use windows::Win32::Foundation::{
    ERROR_MORE_DATA, HANDLE, HLOCAL, LocalFree, NTSTATUS, WIN32_ERROR,
};
use windows::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1,
    SE_FILE_OBJECT,
};
use windows::Win32::Security::{DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::IO_STATUS_BLOCK;
use windows::Win32::System::RestartManager::*;
use windows::core::{HSTRING, PCWSTR, PWSTR};

use crate::rights;
use crate::trouble::{
    ACCESS_DENIED, FILE_NOT_FOUND, Loss, PATH_NOT_FOUND, UNABLE_TO_MOVE_REPLACEMENT_2, is_held,
    is_in_the_way, patiently,
};
use crate::watch::Outline;

pub fn read(file: &Path) -> io::Result<Vec<u8>> {
    patiently(is_held, || fs::read(file))
}

/// Writes a file down to the disk. An error when there is one with this name.
pub fn new_file(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = patiently(is_in_the_way, || File::create_new(path))?;
    let written = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    if written.is_err() {
        let _ = remove(path); // half a file must not stand in the way of the next attempt
    }
    written
}

/// `temp` gets the name `path`. An error when there is a file with this name.
pub fn place(temp: &Path, path: &Path) -> io::Result<()> {
    rename(temp, path, MOVEFILE_WRITE_THROUGH)
}

/// `temp` gets the name `path`, whatever was there.
pub fn over(temp: &Path, path: &Path) -> io::Result<()> {
    let how = MOVEFILE_WRITE_THROUGH | MOVEFILE_REPLACE_EXISTING;
    rename(temp, path, how).map_err(|error| match error.raw_os_error() {
        // Here Windows says "access denied" also when another program has the file. Whoever asks for the right alone gets the true answer
        Some(ACCESS_DENIED) => open_only_for(DELETE, path).err().unwrap_or(error),
        _ => error,
    })
}

fn rename(from: &Path, to: &Path, how: MOVE_FILE_FLAGS) -> io::Result<()> {
    let (from, to) = (wide(from), wide(to));
    // SAFETY: two texts that end with a zero and live longer than the call
    let step = || numbered(unsafe { MoveFileExW(&from, &to, how) });
    patiently(is_in_the_way, step)
}

pub fn remove(file: &Path) -> io::Result<()> {
    patiently(is_in_the_way, || fs::remove_file(file))
}

/// Is something there? When Windows does not let us look, the answer is yes: whatever it is, nobody may write over it.
pub fn there(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(_) => true,
        Err(error) => !matches!(error.raw_os_error(), Some(FILE_NOT_FOUND | PATH_NOT_FOUND)),
    }
}

/// `new` takes the place of `csv`, and the old CSV is called `old` from then on. All three are in the same folder. The backup exists already.
/// After an error the caller looks: is there a file called `csv`? If not, `old` is the CSV and must get its name back.
pub fn swap(new: &Path, csv: &Path, old: &Path) -> io::Result<()> {
    may_be_replaced(csv)?;
    patiently(is_in_the_way, || {
        // No flags: every loss of rights or marks is an error, and not something that happens in silence
        let answer = replace(new, csv, old, REPLACE_FILE_FLAGS(0));
        match &answer {
            Err(error) if is_denied(error) && !may_change_rights(new) => {
                replace_with_equal_rights(new, csv, old)
            }
            _ => answer,
        }
    })
}

/// Asked before the first try: Windows says nothing about a second name, and for a write protection the same as for a program in the way.
fn may_be_replaced(csv: &Path) -> io::Result<()> {
    let facts = facts_of(csv)?;
    if facts.nNumberOfLinks > 1 {
        return Err(Loss::SecondName.into());
    }
    if facts.dwFileAttributes & FILE_ATTRIBUTE_READONLY.0 != 0 {
        return Err(io::Error::from_raw_os_error(ACCESS_DENIED));
    }
    Ok(())
}

/// Windows gives the new file the rights of the old one. In many network folders of offices nobody may change rights, so it says no.
/// When the new file has the same rights already, nothing is lost without this step.
fn replace_with_equal_rights(new: &Path, csv: &Path, old: &Path) -> io::Result<()> {
    match (rights_of(csv), rights_of(new)) {
        (Ok(before), Ok(after)) if rights::are_the_same(&before, &after) => {
            replace(new, csv, old, REPLACEFILE_IGNORE_ACL_ERRORS) // and any other loss is an error still
        }
        _ => Err(Loss::OwnRights.into()),
    }
}

fn replace(new: &Path, csv: &Path, old: &Path, how: REPLACE_FILE_FLAGS) -> io::Result<()> {
    let names = [csv, new, old].map(wide);
    // SAFETY: three texts that end with a zero and live longer than the call
    let answer =
        numbered(unsafe { ReplaceFileW(&names[0], &names[1], &names[2], how, None, None) });
    if let Err(error) = &answer
        && error.raw_os_error() == Some(UNABLE_TO_MOVE_REPLACEMENT_2)
    {
        place(old, csv)?; // there is no CSV at this moment. First it gets its name back, then comes the next try
    }
    answer
}

fn is_denied(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ACCESS_DENIED)
}

/// Any other error than "access denied" says nothing about rights: somebody holds the file, and the next try may work.
fn may_change_rights(file: &Path) -> bool {
    match open_only_for(WRITE_DAC, file) {
        Ok(_) => true,
        Err(error) => !is_denied(&error),
    }
}

/// Who may do what with this file, as `rights.rs` reads it.
fn rights_of(file: &Path) -> io::Result<String> {
    let file = open_only_for(READ_CONTROL, file)?;
    let what = DACL_SECURITY_INFORMATION;
    let mut list = PSECURITY_DESCRIPTOR::default();
    let mut text = PWSTR::null();
    // SAFETY: Windows makes both, the list and its text. Each is read before it is given back, and given back once
    unsafe {
        let (handle, room) = (HANDLE(file.as_raw_handle()), Some(&raw mut list));
        let answer = GetSecurityInfo(handle, SE_FILE_OBJECT, what, None, None, None, None, room);
        numbered(answer.ok())?;
        let answer = ConvertSecurityDescriptorToStringSecurityDescriptorW(
            list,
            SDDL_REVISION_1,
            what,
            &mut text,
            None,
        );
        LocalFree(Some(HLOCAL(list.0)));
        numbered(answer)?;
        let read = text.to_string().map_err(io::Error::other);
        LocalFree(Some(HLOCAL(text.0.cast())));
        read
    }
}

/// Does not ask for the content, so nobody who works with the file is disturbed.
fn open_only_for(right: FILE_ACCESS_RIGHTS, file: &Path) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(right.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0) // without it Windows opens no folder
        .open(file)
}

fn facts_of(file: &Path) -> io::Result<BY_HANDLE_FILE_INFORMATION> {
    let file = open_only_for(FILE_READ_ATTRIBUTES, file)?;
    let mut facts = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the file is open until the end of this function, and `facts` is what this call fills
    numbered(unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut facts) })?;
    Ok(facts)
}

/// How a workbook looks from the outside.
pub fn outline(file: &Path) -> io::Result<Outline> {
    let facts = facts_of(file)?;
    let time = facts.ftLastWriteTime;
    Ok(Outline {
        size: both(facts.nFileSizeHigh, facts.nFileSizeLow),
        changed: both(time.dwHighDateTime, time.dwLowDateTime),
        number: both(facts.nFileIndexHigh, facts.nFileIndexLow).into(),
    })
}

/// Windows gives many long numbers in two halves.
fn both(high: u32, low: u32) -> u64 {
    u64::from(high) << 32 | u64::from(low)
}

pub fn is_write_protected(file: &Path) -> bool {
    facts_of(file).is_ok_and(|facts| facts.dwFileAttributes & FILE_ATTRIBUTE_READONLY.0 != 0)
}

/// May this person make a new file in this folder? Only the rights are asked, nothing is made.
pub fn may_make_files_in(folder: &Path) -> bool {
    open_only_for(FILE_ADD_FILE, folder).is_ok()
}

/// Is this file on another PC? Then Windows cannot say everything about it that it knows of a file here.
pub fn is_on_a_server(file: &Path) -> bool {
    const DRIVE_REMOTE: u32 = 4; // stands in a part of the crate `windows` that we do not need for anything else
    let drive = file.ancestors().last().unwrap_or(file);
    // SAFETY: a text that ends with a zero and lives longer than the call
    unsafe { GetDriveTypeW(&HSTRING::from(drive)) == DRIVE_REMOTE }
}

/// The path that everybody writes for this file: links followed, the full names of the folders. The same one when the file itself is missing, because a
/// power cut can take the name of a CSV for a while. When Windows cannot say it (a drive in memory, a server that is gone): the path as it was given.
pub fn resolved(path: &Path) -> io::Result<PathBuf> {
    let full = match (path.parent(), path.file_name()) {
        (Some(folder), Some(name)) => fs::canonicalize(path).or_else(|_| {
            let folder = if folder.as_os_str().is_empty() {
                Path::new(".")
            } else {
                folder
            };
            Ok(fs::canonicalize(folder)?.join(name))
        }),
        _ => fs::canonicalize(path),
    };
    match full {
        Ok(full) => Ok(as_a_person_writes_it(&full).unwrap_or(full)),
        Err::<_, io::Error>(_) => std::path::absolute(path),
    }
}

/// `C:\Lists` for `\\?\C:\Lists`. `None`: without the sign this path would lead somewhere else, as with a dot at the end of a name.
fn as_a_person_writes_it(path: &Path) -> Option<PathBuf> {
    let mut parts = path.components();
    let Some(Component::Prefix(start)) = parts.next() else {
        return None;
    };
    let mut plain = match start.kind() {
        Prefix::VerbatimDisk(letter) => OsString::from(format!("{}:", char::from(letter))),
        Prefix::VerbatimUNC(server, share) => {
            let mut start = OsString::from(r"\\");
            start.push(server);
            start.push(r"\");
            start.push(share);
            start
        }
        _ => return None,
    };
    plain.push(parts.as_path());
    let plain = PathBuf::from(plain);
    (std::path::absolute(&plain).ok()? == plain).then_some(plain)
}

/// Does Windows keep this new file where only our package sees it? It says so itself: the way to the file and the way to its folder end in two places then.
/// Only asked in the program from the Store, for a file that was made a moment ago.
pub fn is_kept_private(new: &Path) -> bool {
    let (Some(folder), Ok(real)) = (new.parent(), fs::canonicalize(new)) else {
        return false; // a drive for which Windows cannot say it, so it is not the one with `AppData`
    };
    let is_moved = fs::canonicalize(folder).is_ok_and(|folder| real.parent() != Some(&folder));
    is_moved || is_the_place_of_a_package(&real) && !is_the_place_of_a_package(new)
}

/// `AppData\Local\Packages\NAME\LocalCache`. When the whole folder is a private one, the two ways end in the same place, and only its name tells.
fn is_the_place_of_a_package(path: &Path) -> bool {
    let names: Vec<_> = path.components().map(Component::as_os_str).collect();
    let is_it = |names: &[&OsStr]| {
        names[0].eq_ignore_ascii_case("Packages") && names[2].eq_ignore_ascii_case("LocalCache")
    };
    names.windows(3).any(is_it)
}

/// Are `List.csv` and `list.csv` two files in the folder of this one? Linux makes such folders on a PC with Windows, and `fsutil` can too.
pub fn tells_capitals_apart(file: &Path) -> bool {
    if file.parent().is_some_and(is_marked_for_capitals) {
        return true;
    }
    // A share of Linux has no mark. There the other name leads to nothing or to another file, although this one is there before and after the question
    let Some(other) = in_other_capitals(file).filter(|_| there(file)) else {
        return false;
    };
    match there(&other) {
        true => !are_the_same(file, &other),
        false => there(file),
    }
}

fn is_marked_for_capitals(folder: &Path) -> bool {
    const MARKED: u32 = 1; // `FILE_CS_FLAG_CASE_SENSITIVE_DIR`
    let Ok(folder) = open_only_for(FILE_READ_ATTRIBUTES, folder) else {
        return false;
    };
    let mut facts = FILE_CASE_SENSITIVE_INFO::default();
    // SAFETY: the folder is open until the end of this function, and Windows writes as many bytes as `facts` has
    let answer = unsafe {
        let (handle, room) = (HANDLE(folder.as_raw_handle()), (&raw mut facts).cast());
        let bytes = size_of::<FILE_CASE_SENSITIVE_INFO>() as u32;
        GetFileInformationByHandleEx(handle, FileCaseSensitiveInfo, room, bytes)
    };
    answer.is_ok() && facts.Flags & MARKED != 0
}

/// `LIST.CSV` for `list.csv`. `None`: a name without such letters.
fn in_other_capitals(file: &Path) -> Option<PathBuf> {
    let name = file.file_name()?.to_str()?;
    let others = [name.to_uppercase(), name.to_lowercase()];
    let other = others.iter().find(|other| *other != name)?;
    Some(file.with_file_name(other))
}

/// Do both paths lead to the same file? When one of them is not there: the same letters, large or small.
pub fn are_the_same(one: &Path, other: &Path) -> bool {
    match (number_of(one), number_of(other)) {
        (Some(one), Some(other)) => one == other,
        _ => have_the_same_letters(one, other),
    }
}

/// The number that a drive gives each of its files, and the number of the drive. Some network folders have none and say 0.
fn number_of(file: &Path) -> Option<(u64, u128)> {
    let handle = open_only_for(FILE_READ_ATTRIBUTES, file).ok()?;
    let mut long = FILE_ID_INFO::default();
    // SAFETY: the file is open until the end of this function, and Windows writes as many bytes as `long` has
    let answer = unsafe {
        let (handle, room) = (HANDLE(handle.as_raw_handle()), (&raw mut long).cast());
        GetFileInformationByHandleEx(handle, FileIdInfo, room, size_of::<FILE_ID_INFO>() as u32)
    };
    let (drive, number) = if answer.is_ok() {
        let number = u128::from_le_bytes(long.FileId.Identifier);
        (long.VolumeSerialNumber, number)
    } else {
        let facts = facts_of(file).ok()?; // older servers know only the short one
        let number = both(facts.nFileIndexHigh, facts.nFileIndexLow);
        (facts.dwVolumeSerialNumber.into(), number.into())
    };
    (number != 0 && number != u128::MAX).then_some((drive, number))
}

fn have_the_same_letters(one: &Path, other: &Path) -> bool {
    let letters = |path: &Path| -> Vec<u16> {
        let full = resolved(path).unwrap_or_else(|_| path.to_owned());
        full.as_os_str().encode_wide().collect()
    };
    // SAFETY: takes two texts with their lengths
    unsafe { CompareStringOrdinal(&letters(one), &letters(other), true) == CSTR_EQUAL }
}

/// `to` gets the mark of `from` that says: this came from the internet. Excel shows such a file in Protected View. True: there was a mark.
pub fn pass_mark(from: &Path, to: &Path) -> bool {
    let Ok(mark) = read(&mark_of(from)) else {
        return false;
    };
    let _ = patiently(is_in_the_way, || fs::write(mark_of(to), &mark));
    true
}

fn mark_of(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(":Zone.Identifier");
    name.into()
}

/// The processes on this PC that have the file open. An empty list means: nobody that Windows knows of. A server does not tell who has a file there.
///
/// Nobody notices this question. A handle that only looks at the attributes does not count when Windows decides who may open a file, so Excel can take its
/// workbook in the same moment.
pub fn processes_with(file: &Path) -> io::Result<Vec<u32>> {
    const PROCESSES_USING_THE_FILE: i32 = 47; // `FileProcessIdsUsingFileInformation`
    const MOST: usize = 1000; // for more than these Windows answers with an error
    #[repr(C)]
    struct Answer {
        count: u32,
        processes: [usize; MOST],
    }
    windows::core::link!("ntdll.dll" "system" fn NtQueryInformationFile(file: HANDLE, done: *mut IO_STATUS_BLOCK, answer: *mut c_void, bytes: u32, question: i32) -> NTSTATUS);

    let file = match open_only_for(FILE_READ_ATTRIBUTES, file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        file => file?,
    };
    let mut done = IO_STATUS_BLOCK::default();
    let mut answer = Answer {
        count: 0,
        processes: [0; MOST],
    };
    // SAFETY: the file is open until the end of this function, and Windows gets the true size of `answer` and writes no more than that
    let status = unsafe {
        NtQueryInformationFile(
            HANDLE(file.as_raw_handle()),
            &mut done,
            (&raw mut answer).cast(),
            size_of::<Answer>() as u32,
            PROCESSES_USING_THE_FILE,
        )
    };
    numbered(status.ok())?;
    let processes = answer.processes.iter().take(answer.count as usize);
    Ok(processes.map(|process| *process as u32).collect())
}

/// A program that has a file open.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Holder {
    pub process: u32,
    /// As the Task Manager shows it: `Microsoft Excel`.
    pub name: String,
}

/// The same with the names of the programs. With a path of more than 260 letters Windows finds nobody.
///
/// Never for a workbook: for a part of a millisecond this question stands in the way of who opens the file, and a save of Excel could fail.
pub fn holders(file: &Path) -> io::Result<Vec<Holder>> {
    let (mut session, mut key) = (0, [0_u16; CCH_RM_SESSION_KEY as usize + 1]);
    // SAFETY: `key` is as long as Windows asks. The session is ended whatever comes in between: one person can have only 64 of them
    unsafe {
        numbered(RmStartSession(&mut session, None, PWSTR(key.as_mut_ptr())).ok())?;
        let answer = holders_in(session, &HSTRING::from(file));
        let _ = RmEndSession(session);
        answer
    }
}

/// # Safety
/// `session` was started and is not ended yet.
unsafe fn holders_in(session: u32, file: &HSTRING) -> io::Result<Vec<Holder>> {
    let files = [PCWSTR(file.as_ptr())];
    // SAFETY: `file` lives longer than the call
    numbered(unsafe { RmRegisterResources(session, Some(&files), None, None) }.ok())?;
    let mut list: Vec<RM_PROCESS_INFO> = Vec::new();
    loop {
        let (mut needed, mut have, mut reasons) = (0, list.len() as u32, 0);
        let room = (have > 0).then_some(list.as_mut_ptr());
        // SAFETY: Windows gets the true length of `list` and writes no more than that
        let answer = unsafe { RmGetList(session, &mut needed, &mut have, room, &mut reasons) };
        if answer == ERROR_MORE_DATA {
            list.resize_with(needed as usize + 4, Default::default); // somebody may come in the meantime
            continue;
        }
        numbered(answer.ok())?;
        list.truncate(have as usize);
        return Ok(list.iter().map(holder).collect());
    }
}

fn holder(one: &RM_PROCESS_INFO) -> Holder {
    let name = one.strAppName.split(|letter| *letter == 0).next();
    Holder {
        process: one.Process.dwProcessId,
        name: String::from_utf16_lossy(name.unwrap_or_default()),
    }
}

/// All bytes below this folder. 0 when it is not there.
pub fn bytes_below(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    let bytes = |entry: fs::DirEntry| match entry.metadata() {
        Ok(facts) if facts.is_dir() => bytes_below(&entry.path()),
        Ok(facts) => facts.len(),
        Err(_) => 0,
    };
    entries.flatten().map(bytes).sum()
}

/// A path as the functions of Windows take it. Longer ones need `\\?\` in front, from the same length on as in Rust's own library.
fn wide(path: &Path) -> HSTRING {
    const LONGEST: usize = 247;
    let plain = HSTRING::from(path);
    let start = match path.components().next() {
        Some(Component::Prefix(start)) if plain.len() > LONGEST => start.kind(),
        _ => return plain,
    };
    let (sign, from) = match start {
        Prefix::Disk(_) => (r"\\?\", 0),
        Prefix::UNC(..) => (r"\\?\UNC", 1), // \\server becomes \\?\UNC\server
        _ => return plain,
    };
    let slash = |letter: &u16| if *letter == 47 { 92 } else { *letter }; // Windows does not turn / into \ behind the sign
    let long = sign
        .encode_utf16()
        .chain(plain.iter().skip(from).map(slash));
    HSTRING::from_wide(&long.collect::<Vec<u16>>())
}

/// The error with the number that Windows itself gives it. As an `HRESULT` it would be another one, which no table of ours knows.
pub fn numbered<T>(answer: windows::core::Result<T>) -> io::Result<T> {
    answer.map_err(|error| {
        let number = WIN32_ERROR::from_error(&error).map(|number| number.0.cast_signed());
        io::Error::from_raw_os_error(number.unwrap_or(error.code().0))
    })
}

#[cfg(test)]
mod tests;
