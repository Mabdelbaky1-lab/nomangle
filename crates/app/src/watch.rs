//! Was the workbook saved? Is it closed? No clock and no file in here, so every way in which Excel can save is played in a test.
//!
//! Excel says nothing to anybody. It writes a new file with a strange name, takes the old one away and gives its name to the new one. So the folder is
//! watched, but its news are never trusted: they only say when to look. And the file is looked at every two seconds anyway, because news get lost.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use nomangle_core::{Limits, Workbook};
use nomangle_flow::world::Held;
use sha2::{Digest, Sha256};

/// How the workbook looks from the outside. The same outline: nobody has touched it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Outline {
    pub size: u64,
    pub changed: u64,
    /// Excel makes a new file for each save, so it is another one even when size and time are the same.
    pub number: u128,
}

/// What a file holds, as a fingerprint.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Content([u8; 32]);

impl Content {
    pub fn of(data: &[u8]) -> Content {
        Content(Sha256::digest(data).into())
    }
}

/// What can be seen of one workbook, without disturbing the program that works with it. Each of these is one try.
pub trait Eyes {
    /// `None`: no file has this name at this moment.
    fn outline(&self) -> Option<Outline>;
    fn read(&self) -> io::Result<Vec<u8>>;
    /// Is it a complete workbook, or is somebody still writing?
    fn is_whole(&self, data: &[u8]) -> bool {
        match Workbook::open(data, &Limits::default()) {
            Ok(_) => true,
            Err(refused) => !refused.try_again(),
        }
    }
    /// Excel and LibreOffice put a small file beside a workbook as long as they have it open.
    fn owner_file(&self) -> bool;
    /// Asks Windows, and that takes longer than the others.
    fn held(&self) -> Held;
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum News {
    Saved(Vec<u8>),
    Closed,
}

/// The small file that says "somebody has this open": the one of Excel, and the one of LibreOffice.
pub fn owner_files(workbook: &Path) -> [PathBuf; 2] {
    let name = workbook.file_name().unwrap_or_default().to_string_lossy();
    [format!("~${name}"), format!(".~lock.{name}#")].map(|name| workbook.with_file_name(name))
}

const LOOK: Duration = Duration::from_secs(2);
/// So long nothing may happen in the folder before we look: a save has several steps.
const QUIET: Duration = Duration::from_millis(400);
/// When it is never quiet.
const NEVER_QUIET: Duration = Duration::from_secs(5);
/// A file that is not whole is read again and again, with pauses that grow.
const FIRST_PAUSE: Duration = Duration::from_millis(20);
const LONGEST_PAUSE: Duration = Duration::from_millis(500);
const PATIENCE: Duration = Duration::from_secs(10);
/// Windows is asked so often while the owner file is there. As long as nobody was seen with the workbook, it is asked at every look: a person can close
/// Excel after a few seconds, and then nothing would tell us that it was open.
const ASK: Duration = Duration::from_secs(10);
/// Nobody has had the file for so long: it is closed. After a crash the owner file stays, and then we wait longer.
const CLOSED: Duration = Duration::from_secs(3);
const CLOSED_AFTER_A_CRASH: Duration = Duration::from_secs(30);

/// One workbook. All times are counted from the same moment.
#[derive(Debug)]
pub struct Watch {
    /// What the session knows. `None`: the first whole content is taken for it.
    known: Option<Content>,
    outline: Option<Outline>,
    next: Duration,
    stirred: Option<Stirred>,
    trying: Option<Trying>,
    open: Open,
}

#[derive(Clone, Copy, Debug)]
struct Stirred {
    first: Duration,
    last: Duration,
}

#[derive(Clone, Copy, Debug)]
struct Trying {
    since: Duration,
    pause: Duration,
    is_told: bool,
}

#[derive(Clone, Copy, Default, Debug)]
struct Open {
    /// A program had it. Before that nothing can be closed: a slow PC needs a minute until Excel is there.
    was_seen: bool,
    /// Was it there when we last looked or heard of it? One that is there from the beginning may come from a crash of yesterday.
    had_owner_file: Option<bool>,
    held_since: Option<Duration>,
    /// Somebody was seen, and now nobody has it.
    alone_since: Option<Duration>,
    asked_at: Option<Duration>,
}

impl Watch {
    /// `known`: what the session has read of this workbook. When it was saved after that, this is the first news.
    pub fn new(now: Duration, known: Option<Content>) -> Watch {
        Watch {
            known,
            outline: None,
            next: now,
            stirred: None,
            trying: None,
            open: Open::default(),
        }
    }

    /// Something has happened in the folder, and in that moment the owner file was there or not. That cannot wait until we look: a person can open the
    /// workbook, see what he wants to know and close it again before that.
    pub fn stir(&mut self, now: Duration, owner_file: bool) {
        let first = self.stirred.map_or(now, |stirred| stirred.first);
        self.stirred = Some(Stirred { first, last: now });
        self.open.notice(owner_file);
    }

    /// When to look again.
    pub fn next(&self) -> Duration {
        match self.stirred {
            Some(Stirred { first, last }) => (last + QUIET).min(first + NEVER_QUIET),
            None => self.next,
        }
    }

    pub fn look(&mut self, now: Duration, eyes: &impl Eyes) -> Option<News> {
        self.stirred = None;
        self.next = now + LOOK;
        let is_new = eyes.outline() != self.outline || self.trying.is_some();
        match is_new.then(|| self.content(now, eyes)).flatten() {
            Some(data) => Some(self.saved(now, data)),
            None if self.is_in_the_middle_of_a_save() => None,
            None => self.closed(now, eyes),
        }
    }

    /// So long the look has taken, and the pause begins only after it. On a busy PC the next one would be due at once, and nobody would hear the person.
    pub fn rest(&mut self, took: Duration) {
        self.next += took;
    }

    /// The next look comes at once: people save and close in one go.
    fn saved(&mut self, now: Duration, data: Vec<u8>) -> News {
        self.next = now;
        News::Saved(data)
    }

    // ---- saved ----

    /// The content, when the session does not know it yet.
    fn content(&mut self, now: Duration, eyes: &impl Eyes) -> Option<Vec<u8>> {
        let Some(outline) = eyes.outline() else {
            // Excel takes the old file away before the new one gets its name, and that one is another file. Or somebody has deleted it
            self.trying = None;
            return None;
        };
        match eyes.read() {
            Ok(data) if eyes.is_whole(&data) && eyes.outline() == Some(outline) => {
                self.trying = None;
                self.outline = Some(outline);
                self.is_news(&data).then_some(data)
            }
            read => {
                let data = read.unwrap_or_default(); // locked for so long: an empty file, and the session says that it is not complete
                let has_to_be_told = self.try_again(now) && self.is_news(&data);
                has_to_be_told.then_some(data)
            }
        }
    }

    fn is_news(&mut self, data: &[u8]) -> bool {
        let content = Content::of(data);
        let known = self.known.replace(content);
        known.is_some_and(|known| known != content)
    }

    /// True, but only once: this lasts too long, and the person has to know it.
    fn try_again(&mut self, now: Duration) -> bool {
        let trying = self.trying.get_or_insert(Trying {
            since: now,
            pause: FIRST_PAUSE,
            is_told: false,
        });
        if trying.is_told {
            return false;
        }
        if now.saturating_sub(trying.since) >= PATIENCE {
            trying.is_told = true;
            return true;
        }
        self.next = now + trying.pause;
        trying.pause = (trying.pause * 3 / 2).min(LONGEST_PAUSE);
        false
    }

    fn is_in_the_middle_of_a_save(&self) -> bool {
        self.trying.is_some_and(|trying| !trying.is_told)
    }

    // ---- closed ----

    fn closed(&mut self, now: Duration, eyes: &impl Eyes) -> Option<News> {
        let owner_file = eyes.owner_file();
        self.open.notice(owner_file);
        if self.open.is_held(now, eyes, owner_file) || !self.open.was_seen {
            self.open.alone_since = None; // the time before anybody came does not count
            return None;
        }
        let alone_since = *self.open.alone_since.get_or_insert(now);
        let enough = match owner_file {
            true => CLOSED_AFTER_A_CRASH,
            false => CLOSED,
        };
        let end = alone_since + enough;
        if now < end {
            self.next = self.next.min(end);
            return None;
        }
        // Nobody comes back after this, so the file itself is read once more
        if let Some(data) = self.content(now, eyes) {
            return Some(self.saved(now, data));
        }
        if self.is_in_the_middle_of_a_save() {
            return None;
        }
        // The person may open it again
        self.open = Open {
            had_owner_file: Some(owner_file),
            ..Open::default()
        };
        Some(News::Closed)
    }
}

impl Open {
    /// When the owner file comes, somebody has opened the workbook. When it goes, somebody was here until a moment ago.
    fn notice(&mut self, owner_file: bool) {
        let had = self.had_owner_file.replace(owner_file);
        if had.is_some_and(|had| had != owner_file) {
            self.alone_since = None;
            self.was_seen |= owner_file;
        }
    }

    /// When Windows cannot say it, somebody has it: ending too late is a small nuisance, ending too early loses the list.
    fn is_held(&mut self, now: Duration, eyes: &impl Eyes, owner_file: bool) -> bool {
        let is_fresh = |at: Duration| now.saturating_sub(at) < ASK;
        let was_there = self.was_seen && self.alone_since.is_none();
        if owner_file && was_there && self.asked_at.is_some_and(is_fresh) {
            return true;
        }
        self.asked_at = Some(now);
        match eyes.held() {
            Held::Yes => {
                // A virus scanner has a new file for a moment too. Who has it for longer is a program that a person works with
                let since = *self.held_since.get_or_insert(now);
                self.was_seen |= owner_file || now.saturating_sub(since) >= LOOK;
                true
            }
            Held::Unknown => true,
            Held::No => {
                self.held_since = None;
                false
            }
        }
    }
}

#[cfg(windows)]
pub mod on_disk;
#[cfg(test)]
mod tests;
