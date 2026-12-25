//! What several tests need on a real Windows.

use std::fs;
use std::path::PathBuf;

use crate::files::resolved;

/// A folder for one test. It goes away with everything in it.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let folder = std::env::temp_dir().join(format!("nomangle {name} {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Folder(resolved(&folder).unwrap())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
