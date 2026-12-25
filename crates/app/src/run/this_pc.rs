//! The session and the hands of the second thread, on a real PC.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use nomangle_flow::page::Page;
use nomangle_flow::session::{Act, Event, Session};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::worker::{Hands, Mind, Opened};
use crate::kit::win32::{first_window, text_of};
use crate::real::Real;
use crate::watch::on_disk::{Ear, OnDisk};
use crate::watch::{Content, Eyes};
use crate::{claim, files, shell};

impl Mind for Session<Real> {
    fn start(&mut self) -> Vec<Act> {
        Session::start(self)
    }
    fn on(&mut self, event: Event) -> Vec<Act> {
        Session::on(self, event)
    }
    fn busy(&self, event: &Event) -> Option<Page> {
        Session::busy(self, event)
    }
    fn known(&self, workbook: &Path) -> Option<Content> {
        self.world.known(workbook)
    }
}

pub struct ThisPc {
    pub home: PathBuf,
    /// For the questions of Windows itself, when it opens something for us.
    pub window: isize,
}

impl Hands for ThisPc {
    type Eyes = OnDisk;
    type Ear = Ear;

    fn resolved(&self, file: PathBuf) -> PathBuf {
        files::resolved(&file).unwrap_or(file)
    }

    fn eyes(&self, workbook: &Path) -> OnDisk {
        OnDisk(workbook.into())
    }

    fn ear(&self, workbook: &Path, tell: Box<dyn Fn(bool) + Send>) -> Option<Ear> {
        let eyes = self.eyes(workbook);
        Ear::at(workbook.parent()?, move || tell(eyes.owner_file())).ok()
    }

    fn open(&self) -> Arc<dyn Fn(Opened) -> io::Result<()> + Send + Sync> {
        let window = self.window;
        Arc::new(move |what| {
            let window = HWND(window as *mut _);
            match what {
                Opened::Workbook(workbook) => shell::open_workbook(&workbook, window),
                Opened::FolderOf(file) => shell::show_in_folder(&file),
                Opened::FolderOrText(path) => shell::open(&path, window),
            }
        })
    }

    fn call_the_other(&self, csv: &Path) -> bool {
        claim::call_the_other(&self.home, csv)
    }

    /// Never by opening it once more: Excel would ask whether the changes shall be thrown away.
    fn bring_to_the_front(&self, workbook: &Path) {
        let processes = files::processes_with(workbook).unwrap_or_default();
        let name = workbook.file_stem().unwrap_or_default().to_string_lossy(); // Windows may hide the end of a name in the title
        let shows_it = |window| {
            let mut process = 0;
            // SAFETY: asks a handle, and Windows writes one number
            let is_seen = unsafe {
                GetWindowThreadProcessId(window, Some(&mut process));
                IsWindowVisible(window).as_bool()
            };
            is_seen && processes.contains(&process) && text_of(window).contains(&*name)
        };
        if let Some(window) = first_window(shows_it) {
            // SAFETY: only a handle. Our own window has come to the front just now, so we may give this place away
            unsafe {
                if IsIconic(window).as_bool() {
                    let _ = ShowWindowAsync(window, SW_RESTORE);
                }
                let _ = SetForegroundWindow(window);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::iter;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;
    use crate::testing::Folder;
    use crate::watch::owner_files;

    #[test]
    fn the_ear_says_when_somebody_comes_and_when_he_goes() {
        const SOON: Duration = Duration::from_secs(5);
        let folder = Folder::new("visit");
        let workbook = folder.0.join("list.csv.xlsx");
        let this_pc = ThisPc {
            home: folder.0.clone(),
            window: 0,
        };
        let (out, news) = channel();
        let tell = move |owner_file| {
            let _ = out.send(owner_file);
        };
        let _ear = this_pc.ear(&workbook, Box::new(tell)).unwrap();
        for owner_file in owner_files(&workbook) {
            for is_there in [true, false] {
                match is_there {
                    true => fs::write(&owner_file, "Sara").unwrap(),
                    false => fs::remove_file(&owner_file).unwrap(),
                }
                // One step can be told twice, and the second time it is over already
                let mut told = iter::from_fn(|| news.recv_timeout(SOON).ok());
                assert!(
                    told.any(|told| told == is_there),
                    "{owner_file:?}, {is_there}"
                );
            }
        }
    }
}
