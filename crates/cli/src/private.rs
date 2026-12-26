//! Folders and files that hold what the phone showed (screenshots, recordings, traces): owner-only on Unix, folders
//! 0700 and files 0600 (decision D105). Elsewhere they keep the platform's defaults.

use std::fs::OpenOptions;
use std::io;
use std::path::Path;

/// Creates `dir` and any missing parents owner-only, and makes `dir` itself owner-only if it was there already.
pub fn dir(dir: &Path) -> io::Result<()> {
    phonedriver_core::home::create_dir_private(dir)
}

/// Options that create a file owner-only.
pub fn options() -> OpenOptions {
    phonedriver_core::home::options_private()
}

/// Writes `bytes` to a new owner-only file at `path`, replacing one that is there.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    phonedriver_core::home::write_private(path, bytes)
}
