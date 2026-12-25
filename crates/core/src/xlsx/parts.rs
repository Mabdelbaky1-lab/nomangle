//! The parts of a workbook, which is a packed file. Chapter 6 of `docs/core.md`.
//!
//! Such a file says itself how many parts it has, what they are called and how long they are. Nothing of it is believed.

use std::cell::Cell;
use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Cursor, Read};

use zip::ZipArchive;
use zip::read::ZipReadOptions;

use crate::*;

/// An .xls of the old kind begins like this, and so does an .xlsx with a password.
const OLD_KIND: &[u8] = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1";
/// In the list at the end of the file every part begins like this.
const LISTED: &[u8] = b"PK\x01\x02";

pub(crate) struct Parts<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    /// Where they stand in the archive. Their names are in small letters.
    places: HashMap<String, usize>,
    /// So many bytes may still come out.
    left: Cell<u64>,
}

impl<'a> Parts<'a> {
    pub(crate) fn open(data: &'a [u8], limits: &Limits) -> Result<Parts<'a>, Refused> {
        if data.starts_with(OLD_KIND) {
            return Err(Refused::NotXlsx);
        }
        // counted before anybody reads the list: every line of it takes much more memory than bytes
        let count = data
            .windows(LISTED.len())
            .filter(|bytes| *bytes == LISTED)
            .count();
        if count > limits.parts {
            return Err(Refused::TooLarge(format!("{count} parts")));
        }
        let archive = ZipArchive::new(Cursor::new(data)).map_err(|_| Refused::NotComplete)?;
        let mut places = HashMap::new();
        for (place, name) in archive.file_names().enumerate() {
            let name = name.map_err(|_| broken("a part without a name"))?;
            if places.insert(name.to_lowercase(), place).is_some() {
                return Err(broken("two parts with one name"));
            }
        }
        if places.is_empty() {
            return Err(Refused::NotComplete);
        }
        Ok(Parts {
            archive,
            places,
            left: Cell::new(limits.unpacked),
        })
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.places.contains_key(&name.to_lowercase())
    }

    /// `work` has to read the part to its end: only there its checksum is compared.
    pub(crate) fn read<T>(
        &self,
        name: &str,
        work: impl FnOnce(&mut dyn BufRead) -> Result<T, Refused>,
    ) -> Result<T, Refused> {
        let bad = || broken(format!("the part {}", shortened(name)));
        let place = *self.places.get(&name.to_lowercase()).ok_or_else(bad)?;
        if self
            .archive
            .by_index_data(place)
            .map_err(|_| bad())?
            .encrypted()
        {
            return Err(Refused::NotXlsx);
        }
        // what stands in front of the part has to be what the list says, and no name may stand there twice
        let options = ZipReadOptions::new().enforce_header_consistency(true);
        let mut archive = self.archive.clone(); // of the place where it reads, not of the bytes
        let part = archive
            .by_index_with_options(place, options)
            .map_err(|_| bad())?;
        let promised = part.size();
        let before = self.left.get();
        let result = work(&mut BufReader::with_capacity(
            1 << 16,
            Counted {
                part,
                left: &self.left,
            },
        ))?;
        if before - self.left.get() != promised {
            return Err(bad());
        }
        Ok(result)
    }
}

/// Lets so many bytes through, and not one more.
struct Counted<'a, R> {
    part: R,
    left: &'a Cell<u64>,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.part.read(buffer)?;
        let left = self.left.get().checked_sub(count as u64);
        self.left.set(left.ok_or(io::ErrorKind::FileTooLarge)?);
        Ok(count)
    }
}

/// The names in a file can be as long as somebody wants.
fn shortened(name: &str) -> String {
    name.chars().take(60).collect()
}
