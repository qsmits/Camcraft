//! The write of `prefs.json`, which never loses a file that this build cannot
//! read: a broken one, one that a power cut left half written, or one of a
//! newer format is first copied beside it under a name of its own.
//!
//! Provenance: our own rule over the atomic writer of `machine::store`.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::prefs::ViewPrefs;

/// The most copies that are kept side by side.
const COPIES: usize = 100;

/// [`save_keeping`] for a caller that has no place to say what was kept (the
/// log says it).
pub fn save(path: &Path, prefs: &ViewPrefs) -> Result<(), String> {
    save_keeping(path, prefs).map(|_| ())
}

/// Write the preferences file atomically (temp file, then rename): a crash
/// mid-write leaves the previous file whole. A file there that does not read
/// is copied first, and the copy is returned; without the copy nothing is
/// written. A refusal is logged here and returned.
pub fn save_keeping(path: &Path, prefs: &ViewPrefs) -> Result<Option<PathBuf>, String> {
    let done = set_aside(path).and_then(|kept| {
        crate::machine::store::write_atomic(path, &prefs.to_json()).map_err(|e| e.to_string())?;
        Ok(kept)
    });
    match &done {
        Ok(Some(kept)) => tracing::warn!("preferences did not read; the old file is kept as {}", kept.display()),
        Ok(None) => {}
        Err(why) => tracing::warn!("preferences {why} ({})", path.display()),
    }
    done
}

/// Copy the file at `path` when it does not read, byte for byte, to the first
/// free "prefs-unread-1.json". An empty file holds nothing to keep.
fn set_aside(path: &Path) -> Result<Option<PathBuf>, String> {
    let not_kept = |e: std::io::Error| format!("not saved - the old file does not read and is not copied: {e}");
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(not_kept(e)),
    };
    let reads = std::str::from_utf8(&bytes).is_ok_and(|t| t.trim().is_empty() || ViewPrefs::from_json(t).is_ok());
    if reads {
        return Ok(None);
    }
    let stem = path.file_stem().map_or_else(|| "prefs".into(), |s| s.to_string_lossy());
    for n in 1..=COPIES {
        let copy = path.with_file_name(format!("{stem}-unread-{n}.json"));
        let mut file = match std::fs::OpenOptions::new().write(true).create_new(true).open(&copy) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(not_kept(e)),
        };
        if let Err(e) = file.write_all(&bytes).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = std::fs::remove_file(&copy);
            return Err(not_kept(e));
        }
        return Ok(Some(copy));
    }
    Err(format!("not saved - {COPIES} copies of files that do not read are beside it: remove some"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("camcraft_prefs_kept_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        dir
    }

    /// A broken file, a half-written one, one of a newer format and one that
    /// is no text are each kept byte for byte, side by side.
    #[test]
    fn a_file_that_does_not_read_is_kept_beside_the_new_one() {
        let dir = folder("unread");
        let path = dir.join(crate::prefs::FILE_NAME);
        let mut marks = ViewPrefs::default();
        marks.library.toggle_tool("shipped:EM-0800-4FL");
        let whole = marks.to_json();
        let half = &whole.as_bytes()[..whole.len() / 2];
        let newer = whole.replace("camcraft-prefs/1", "camcraft-prefs/2");
        assert_ne!(newer, whole, "the format tag is in the file");
        for (n, old) in [b"{ broken".as_slice(), half, newer.as_bytes(), &[0xff, 0xfe, 0x00], &[0; 64]].into_iter().enumerate() {
            std::fs::write(&path, old).expect("write");
            let kept = save_keeping(&path, &marks).expect("saved").expect("a copy");
            assert_eq!(kept.file_name().and_then(|f| f.to_str()), Some(format!("prefs-unread-{}.json", n + 1).as_str()));
            assert_eq!(std::fs::read(&kept).expect("the copy"), old, "byte for byte");
            assert!(crate::prefs::load(&path).0.library.tool_is_favorite("shipped:EM-0800-4FL"), "the new file reads");
        }
        assert_eq!(save_keeping(&path, &marks), Ok(None), "a file that reads needs no copy");
        std::fs::write(&path, "").expect("write");
        assert_eq!(save_keeping(&path, &marks), Ok(None), "an empty file holds nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Without the copy the old file stays: here each copy name is taken.
    #[test]
    fn no_copy_no_write() {
        let dir = folder("full");
        let path = dir.join(crate::prefs::FILE_NAME);
        std::fs::write(&path, "{ broken").expect("write");
        for n in 1..=COPIES {
            std::fs::create_dir_all(dir.join(format!("prefs-unread-{n}.json"))).expect("taken");
        }
        assert!(save(&path, &ViewPrefs::default()).is_err_and(|why| why.contains("not saved")));
        assert_eq!(std::fs::read_to_string(&path).expect("reads"), "{ broken");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
