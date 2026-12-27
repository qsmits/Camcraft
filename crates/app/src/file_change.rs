//! One change of a file that several CamCraft windows share (My tools, the
//! fixture library, the cut recipes, the tool components, the saved set-ups):
//! the window that changes it holds a lock from its read to its write, so the
//! entry of another window is never dropped.
//!
//! The lock is the operating system's own on a small file beside the shared
//! one. A crash releases it, so nothing here guesses its age, and the file
//! itself stays: to delete it would let two windows lock two files. If the
//! disk cannot lock the file, no change can safely be made.
//!
//! Provenance: our own rule over std's advisory file locks (`File::try_lock`:
//! `flock` on Unix, `LockFileEx` on Windows), as in `mcp::link_owner`.

use crate::clock::Instant;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a change waits for the other window.
const WAIT: Duration = Duration::from_secs(2);

/// The lock file of `path`: hidden, beside it.
#[must_use]
pub fn lock_path(path: &Path) -> Option<PathBuf> {
    Some(path.with_file_name(format!(".{}.lock", path.file_name()?.to_string_lossy())))
}

/// Run `change` (read the file, change it, write it) while no other window
/// changes `path`. When the other one does not end in time, nothing is read or
/// written and the refusal names the file. `change` must not call this for the
/// same file.
pub fn alone<T, E>(path: &Path, refuse: impl Fn(String) -> E, change: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
    let _held = lock(path, WAIT).map_err(refuse)?;
    change()
}

/// The lock, held while the returned file is open.
fn lock(path: &Path, wait: Duration) -> Result<File, String> {
    let said = |e: std::io::Error| format!("{}: {e}", path.display());
    let beside = lock_path(path).ok_or_else(|| format!("{} names no file", path.display()))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(said)?;
    }
    let file = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&beside).map_err(said)?;
    let start = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            Err(TryLockError::WouldBlock) if start.elapsed() < wait => std::thread::sleep(Duration::from_millis(20)),
            Err(TryLockError::WouldBlock) => {
                return Err(format!("{} is in use by another CamCraft window: nothing is changed, try again", path.display()));
            }
            Err(TryLockError::Error(e)) => {
                return Err(format!("Cannot lock {}. Nothing was changed. {e}", path.display()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The library file is read whole or not: a broken text and a newer
    /// version are each refused by name, and no edit writes the file.
    #[test]
    fn no_edit_writes_a_library_file_that_does_not_read() {
        use crate::fixture_library as fixtures;
        let dir = std::env::temp_dir().join(format!("camcraft_unread_libraries_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let path = dir.join("library");
        let format = fixtures::FORMAT;
        let doc = |version: u64| format!("{{\"format\":\"{format}\",\"version\":{version},\"units\":\"mm\",\"fixtures\":[]}}");
        for (what, text) in [("broken", doc(1).replace("]}", "")), ("newer", doc(99))] {
            std::fs::write(&path, &text).expect("write");
            for (edit, result) in [
                ("add", fixtures::add_item(&path, fixtures::shipped().remove(0), true).map_err(|e| e.to_string())),
                ("delete", fixtures::delete_entry(&path, "New one").map_err(|e| e.to_string())),
            ] {
                let why = result.expect_err(&format!("{edit} over a file that is {what}"));
                assert!(!why.starts_with("no "), "{edit}: refused for the file, not for a name: {why}");
                assert_eq!(std::fs::read_to_string(&path).ok().as_deref(), Some(text.as_str()), "{edit}, {what}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_change_waits_for_the_other_and_is_refused_by_name_after_a_while() {
        let dir = std::env::temp_dir().join(format!("camcraft_file_change_{}", std::process::id()));
        let path = dir.join("shared.json");
        let held = lock(&path, Duration::ZERO).expect("free");
        let why = lock(&path, Duration::from_millis(60)).expect_err("held");
        assert!(why.contains("shared.json") && why.contains("another CamCraft window"), "{why}");
        std::thread::scope(|s| {
            let waits = s.spawn(|| lock(&path, Duration::from_secs(60)).map(|_| ()));
            std::thread::sleep(Duration::from_millis(60));
            drop(held);
            assert_eq!(waits.join().expect("ends"), Ok(()), "it gets its turn");
        });
        assert!(lock(&path, Duration::ZERO).is_ok(), "a lock file that is left there locks nothing");
        assert!(!path.exists(), "the lock is not the file");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
