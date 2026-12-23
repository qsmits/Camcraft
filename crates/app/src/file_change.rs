//! One change of a file that several CamCraft windows share (My tools, the
//! fixture library, the cut recipes, the tool components, the saved set-ups):
//! the window that changes it holds a lock from its read to its write, so the
//! entry of another window is never dropped.
//!
//! The lock is the operating system's own on a small file beside the shared
//! one. A crash releases it, so nothing here guesses its age, and the file
//! itself stays: to delete it would let two windows lock two files. A disk
//! that knows no locks (some network shares) changes the file without one, as
//! before; the log says so.
//!
//! Provenance: our own rule over std's advisory file locks (`File::try_lock`:
//! `flock` on Unix, `LockFileEx` on Windows), as in `mcp::link_owner`.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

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
                tracing::warn!("{} is changed without a lock: {e}", path.display());
                return Ok(file);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
