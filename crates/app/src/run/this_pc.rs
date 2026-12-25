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
use crate::watch::Content;
use crate::watch::on_disk::{Ear, OnDisk};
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

    fn ear(&self, workbook: &Path, tell: Box<dyn Fn() + Send>) -> Option<Ear> {
        Ear::at(workbook.parent()?, tell).ok()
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
        let holders = files::holders(workbook).unwrap_or_default();
        let name = workbook.file_stem().unwrap_or_default().to_string_lossy(); // Windows may hide the end of a name in the title
        let shows_it = |window| {
            let mut process = 0;
            // SAFETY: asks a handle, and Windows writes one number
            let is_seen = unsafe {
                GetWindowThreadProcessId(window, Some(&mut process));
                IsWindowVisible(window).as_bool()
            };
            is_seen
                && holders.iter().any(|holder| holder.process == process)
                && text_of(window).contains(&*name)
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
