//! A workbook on a real disk: eyes that look at the file, and an ear for its folder.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;

use nomangle_flow::world::Held;
use windows::Win32::Foundation::{ERROR_NOTIFY_ENUM_DIR, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::*;

use super::{Eyes, Outline};
use crate::files::{self, numbered};
use crate::real;

pub struct OnDisk(pub PathBuf);

impl Eyes for OnDisk {
    fn outline(&self) -> Option<Outline> {
        files::outline(&self.0).ok()
    }

    /// In a network folder Excel cannot finish its save while we have the old file open. So this is one quick try, and never a wait.
    fn read(&self) -> io::Result<Vec<u8>> {
        fs::read(&self.0)
    }

    fn owner_file(&self) -> bool {
        real::has_owner_file(&self.0)
    }

    fn held(&self) -> Held {
        real::held(&self.0)
    }
}

/// Listens to a folder, as long as this value lives.
pub struct Ear {
    stop: Arc<OwnedHandle>,
}

impl Ear {
    /// `tell` comes from a thread of its own, soon after something has happened to a file in this folder. One last time it can come after the end of the ear.
    pub fn at(folder: &Path, tell: impl Fn() + Send + 'static) -> io::Result<Ear> {
        let stop = Arc::new(event()?);
        let (begins, has_begun) = channel();
        let listener = Listener {
            folder: OpenOptions::new()
                .access_mode(FILE_LIST_DIRECTORY.0)
                .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED).0)
                .open(folder)?,
            news: event()?,
            stop: stop.clone(),
            begins,
        };
        thread::Builder::new().spawn(move || listener.listen(tell))?;
        // Windows collects the news from the first order on, and what happens before that is lost
        if has_begun.recv().is_err() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        Ok(Ear { stop })
    }
}

impl Drop for Ear {
    /// The thread ends by itself after this. With a server that is gone that can take a minute, so nobody waits for it.
    fn drop(&mut self) {
        // SAFETY: a handle of ours that is still open
        let _ = unsafe { SetEvent(handle(&self.stop)) };
    }
}

struct Listener {
    folder: File,
    news: OwnedHandle,
    stop: Arc<OwnedHandle>,
    /// Told with every order. Only the first one is waited for.
    begins: Sender<()>,
}

impl Listener {
    fn listen(&self, tell: impl Fn()) {
        const PAUSE: u32 = 100; // milliseconds: a folder in which much happens must not keep a processor busy. Windows collects the news meanwhile
        let mut room = vec![0_u32; 8 * 1024]; // nobody reads what stands there
        while self.hears_something(&mut room) {
            tell();
            // SAFETY: a handle of ours that is still open
            if unsafe { WaitForSingleObject(handle(&self.stop), PAUSE) } == WAIT_OBJECT_0 {
                return;
            }
        }
    }

    /// Waits for it. False: it is time to stop, or this folder tells nothing any more.
    fn hears_something(&self, room: &mut [u32]) -> bool {
        let what =
            FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
        let (folder, news) = (HANDLE(self.folder.as_raw_handle()), handle(&self.news));
        let mut order = OVERLAPPED {
            hEvent: news,
            ..Default::default()
        };
        let order = &raw mut order;
        let (size, mut count) = (size_of_val(room) as u32, 0);
        let room = room.as_mut_ptr().cast();
        // SAFETY: Windows writes into `room` and `order` until the order is done or taken back, and the last call waits for that
        unsafe {
            if ReadDirectoryChangesW(folder, room, size, false, what, None, Some(order), None)
                .is_err()
            {
                return false;
            }
            let _ = self.begins.send(());
            let first = WaitForMultipleObjects(&[news, handle(&self.stop)], false, INFINITE);
            let is_news = first == WAIT_OBJECT_0;
            if !is_news {
                let _ = CancelIoEx(folder, Some(order));
            }
            match numbered(GetOverlappedResult(folder, order, &mut count, true)) {
                Ok(()) => is_news,
                Err(error) => is_news && is_too_much(&error),
            }
        }
    }
}

/// So much has happened that Windows does not say what. For us this is as good as any other news.
fn is_too_much(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ERROR_NOTIFY_ENUM_DIR.0.cast_signed())
}

fn event() -> io::Result<OwnedHandle> {
    // SAFETY: a new handle, and from here on it has one owner
    unsafe {
        let event = numbered(CreateEventW(None, true, false, None))?;
        Ok(OwnedHandle::from_raw_handle(event.0))
    }
}

fn handle(owned: &OwnedHandle) -> HANDLE {
    HANDLE(owned.as_raw_handle())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, RecvTimeoutError};
    use std::time::Duration;

    use super::*;
    use crate::testing::Folder;

    const SOON: Duration = Duration::from_secs(5);

    /// -> the ear, and what it tells. The end of its thread ends the other side of the channel.
    fn ear_at(folder: &Path) -> (Ear, Receiver<()>) {
        let (out, news) = channel();
        let tell = move || {
            let _ = out.send(());
        };
        (Ear::at(folder, tell).unwrap(), news)
    }

    /// Waits until it is quiet. `Disconnected`: the thread of the ear has ended.
    fn quiet(news: &Receiver<()>, so_long: Duration) -> RecvTimeoutError {
        loop {
            if let Err(why) = news.recv_timeout(so_long) {
                return why;
            }
        }
    }

    #[test]
    fn every_step_of_a_save_is_heard() {
        let folder = Folder::new("ear");
        let (_ear, news) = ear_at(&folder.0);
        let (temp, workbook) = (folder.0.join("1A2B3C"), folder.0.join("list.csv.xlsx"));
        let steps: [(&str, &dyn Fn() -> io::Result<()>); 4] = [
            ("a new file", &|| fs::write(&temp, "one")),
            ("other contents", &|| fs::write(&temp, "one and more")),
            ("another name", &|| fs::rename(&temp, &workbook)),
            ("a file less", &|| fs::remove_file(&workbook)),
        ];
        for (name, step) in steps {
            assert_eq!(
                quiet(&news, Duration::from_millis(500)),
                RecvTimeoutError::Timeout
            );
            step().unwrap();
            assert_eq!(news.recv_timeout(SOON), Ok(()), "{name}");
        }
    }

    #[test]
    fn nothing_is_missed_from_the_first_moment_on() {
        let folder = Folder::new("first moment");
        for number in 0..20 {
            let (_ear, news) = ear_at(&folder.0);
            fs::write(folder.0.join(number.to_string()), "one").unwrap();
            assert_eq!(news.recv_timeout(SOON), Ok(()), "{number}");
        }
    }

    #[test]
    fn an_ear_ends_with_its_owner() {
        let folder = Folder::new("deaf");
        let (ear, news) = ear_at(&folder.0);
        drop(ear);
        assert_eq!(quiet(&news, SOON), RecvTimeoutError::Disconnected);
    }

    #[test]
    fn a_folder_can_go_away_while_somebody_listens() {
        let folder = Folder::new("gone");
        let inner = folder.0.join("inner");
        fs::create_dir(&inner).unwrap();
        let (_ear, news) = ear_at(&inner);
        fs::remove_dir(&inner).unwrap();
        assert_eq!(quiet(&news, SOON), RecvTimeoutError::Disconnected);
        assert!(!files::there(&inner));
        assert!(Ear::at(&inner, || {}).is_err());
    }

    #[test]
    fn a_save_is_seen_even_when_size_and_time_are_the_same() {
        let folder = Folder::new("outline");
        let workbook = OnDisk(folder.0.join("list.csv.xlsx"));
        assert_eq!(workbook.outline(), None);
        fs::write(&workbook.0, "one").unwrap();
        let first = workbook.outline().unwrap();
        assert_eq!((workbook.outline(), first.size), (Some(first), 3));
        let time = fs::metadata(&workbook.0).unwrap().modified().unwrap();
        let temp = folder.0.join("1A2B3C");
        fs::write(&temp, "two").unwrap();
        let file = File::options().write(true).open(&temp).unwrap();
        file.set_modified(time).unwrap();
        drop(file);
        fs::rename(&temp, &workbook.0).unwrap();
        let second = workbook.outline().unwrap();
        assert_eq!(
            (second.size, second.changed),
            (first.size, first.changed),
            "the test itself"
        );
        assert_ne!(second, first);
    }

    #[test]
    fn the_small_file_of_both_programs_is_seen() {
        let folder = Folder::new("owner");
        let workbook = OnDisk(folder.0.join("list.csv.xlsx"));
        for name in ["~$list.csv.xlsx", ".~lock.list.csv.xlsx#"] {
            assert!(!workbook.owner_file());
            fs::write(folder.0.join(name), "x").unwrap();
            assert!(workbook.owner_file(), "{name}");
            fs::remove_file(folder.0.join(name)).unwrap();
        }
    }

    #[test]
    fn half_a_workbook_is_not_whole() {
        let workbook = OnDisk(PathBuf::from("list.csv.xlsx"));
        assert!(!workbook.is_whole(b"")); // Excel has made the file and has written nothing yet
        assert!(!workbook.is_whole(b"PK\x03\x04"));
    }
}
