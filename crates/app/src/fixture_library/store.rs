//! Where the user's fixture library lives and how it is edited (#339
//! slice 6): one `fixtures.camfixtures` in the user fixtures folder,
//! resolved like the user machines folder (#383 / the #287 decision):
//! `CAMCRAFT_FIXTURES`, else `<platform data dir>/camcraft/fixtures` -
//! a sibling of `camcraft/machines`. Saving an entry and deleting one
//! are file edits, not document commands: nothing here touches a world
//! or the undo history, and every write is all or nothing.
//!
//! Provenance: our own resolver from the platforms' published per-user
//! data locations (Windows `%APPDATA%`, macOS `~/Library/Application
//! Support`, the XDG Base Directory spec's `$XDG_DATA_HOME` /
//! `~/.local/share`); the atomic save is the write-temp-then-rename
//! pattern from the `std::fs::rename` docs.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::file_change::alone;
use super::{FixtureEntry, Library, LibraryItem, VERSION_2, check_entry, check_item, library_text, read_library};

/// The override: an absolute folder holding the library file.
pub const ENV_VAR: &str = "CAMCRAFT_FIXTURES";
/// The library's file name inside the folder.
pub const LIBRARY_FILE: &str = "fixtures.camfixtures";
/// Slice 42a: the copy of a version 1 file, kept beside it before the first
/// write of version 2 (an older CamCraft reads only version 1).
pub const BACKUP_FILE: &str = "fixtures.v1-backup.camfixtures";

/// The user fixtures folder from an environment lookup, for the named
/// platform (`std::env::consts::OS`). Pure, so the order is testable
/// without touching the process environment. `None` = no home to put
/// one in (the dialogs then say why they cannot save).
#[must_use]
pub fn user_dir_for(os: &str, get: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let abs = |k: &str| get(k).map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(dir) = abs(ENV_VAR) {
        return Some(dir);
    }
    let data = match os {
        "windows" => abs("APPDATA"),
        "macos" => abs("HOME").map(|h| h.join("Library").join("Application Support")),
        _ => abs("XDG_DATA_HOME").or_else(|| abs("HOME").map(|h| h.join(".local").join("share"))),
    }?;
    Some(data.join("camcraft").join("fixtures"))
}

/// The user fixtures folder for this process.
#[must_use]
pub fn user_dir() -> Option<PathBuf> {
    user_dir_for(std::env::consts::OS, |k| std::env::var_os(k))
}

/// The library file in `dir`.
#[must_use]
pub fn library_path(dir: &Path) -> PathBuf {
    dir.join(LIBRARY_FILE)
}

/// The version 1 backup beside the library file `path`.
#[must_use]
pub fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name(BACKUP_FILE)
}

/// Why a library edit did not happen. Nothing was written in every case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryError {
    /// The file (or an entry to add) is refused, in words.
    Refused(String),
    /// These names are already in the library: ask before replacing.
    Exists(Vec<String>),
    /// No such entry to delete.
    NotFound(String),
    /// The disk refused (the OS error, in words).
    Io(String),
}

impl fmt::Display for LibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LibraryError::Refused(why) => write!(f, "{why}"),
            LibraryError::Exists(names) => write!(f, "already in the library: {}", names.join(", ")),
            LibraryError::NotFound(n) => write!(f, "no fixture '{n}' in the library"),
            LibraryError::Io(e) => write!(f, "{e}"),
        }
    }
}

/// The library at `path` (its mesh entries). A missing file is the empty
/// library (nothing saved yet); an unreadable or refused one is an error,
/// never "empty".
pub fn load(path: &Path) -> Result<Vec<FixtureEntry>, LibraryError> {
    load_library(path).map(|lib| lib.fixtures)
}

/// The library at `path`, each entry of either version; what does not read is
/// in `Library::unread`.
pub fn load_library(path: &Path) -> Result<Library, LibraryError> {
    match crate::data_dir::read_bounded_text(path, crate::data_dir::MAX_LIBRARY_BYTES) {
        Ok(text) => read_library(&text).map_err(LibraryError::Refused),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Library::default()),
        Err(e) => Err(LibraryError::Io(format!("{}: {e}", path.display()))),
    }
}

/// Replace just the meshes. A caller of the mesh-only API has never
/// seen the parameter entries or the user's set of parallels.
pub fn save(path: &Path, entries: &[FixtureEntry]) -> Result<(), LibraryError> {
    change_library(path, |lib| {
        for entry in entries {
            readable(lib, &entry.name)?;
        }
        lib.fixtures = entries.to_vec();
        Ok(())
    })
}

/// Write `lib` to `path` atomically: a temp file in the same folder,
/// flushed, then renamed over the target. The folder is created when
/// missing; on any failure the temp file is removed and the target is
/// as it was. Before the first write of version 2 over a version 1 file,
/// that file is copied to the backup beside it (an existing backup stays).
pub fn save_library(path: &Path, lib: &Library) -> Result<(), LibraryError> {
    save_within(path, lib, crate::data_dir::MAX_LIBRARY_BYTES)
}

fn save_within(path: &Path, lib: &Library, max_bytes: u64) -> Result<(), LibraryError> {
    let text = library_text(lib).map_err(LibraryError::Refused)?;
    crate::data_dir::check_written_size(path, text.len(), max_bytes)
        .map_err(|e| LibraryError::Refused(e.to_string()))?;
    let io = |e: std::io::Error| LibraryError::Io(format!("{}: {e}", path.display()));
    if lib.is_v2() {
        keep_v1(path).map_err(io)?;
    }
    crate::machine::store::write_atomic(path, &text).map_err(|e| LibraryError::Io(format!("{}: {e}", path.display())))
}

/// Copy the file at `path` to its backup when it is a version 1 library and
/// no backup exists yet. A missing file, or one of version 2, needs none.
fn keep_v1(path: &Path) -> std::io::Result<()> {
    let backup = backup_path(path);
    if backup.exists() {
        return Ok(());
    }
    let text = match crate::data_dir::read_bounded_text(path, crate::data_dir::MAX_LIBRARY_BYTES) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let v1 = serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v.get("version")?.as_u64()).is_some_and(|v| v < VERSION_2);
    if !v1 {
        return Ok(());
    }
    match crate::machine::store::write_atomic_new(&backup, &text) {
        // One that came a moment ago is a backup, too.
        Err(_) if backup.is_file() => Ok(()),
        done => done.map_err(|e| std::io::Error::new(e.kind(), format!("the backup {} is not written: {e}", backup.display()))),
    }
}

/// Make one `change` of the library at `path` while no other window changes it;
/// nothing is written when it is refused.
pub fn change_library<T>(path: &Path, change: impl FnOnce(&mut Library) -> Result<T, LibraryError>) -> Result<T, LibraryError> {
    alone(path, LibraryError::Io, || {
        let mut lib = load_library(path)?;
        let out = change(&mut lib)?;
        save_library(path, &lib)?;
        Ok(out)
    })
}

/// Refuse `name` when it is an entry that this version cannot read: a second
/// entry under it would shut the file for the version that can.
fn readable(lib: &Library, name: &str) -> Result<(), LibraryError> {
    if lib.cannot_read(name) {
        return Err(LibraryError::Refused(format!("'{name}' is in the library and this version cannot read it: take another name")));
    }
    Ok(())
}

/// Add `new` to the library at `path`. A name already there is refused
/// as `Exists` (every clashing name) unless `replace` - the dialog asks
/// first; there is no silent "(2)" in a library, where the name is the
/// only handle the user has. Two entries of `new` with one name are
/// refused outright.
pub fn add_entries(path: &Path, new: Vec<FixtureEntry>, replace: bool) -> Result<(), LibraryError> {
    add_after(path, new, |_, names| {
        if replace || names.is_empty() { Ok(()) } else { Err(LibraryError::Exists(names)) }
    })
}

/// Save from the model picker. A first clash returns precisely the entries
/// to ask about. A later confirmation must match all and only those
/// entries, including the contents of meshes and parameter entries.
/// A changed list requires a fresh Save, even if a clash disappeared.
pub fn add_checked(path: &Path, new: Vec<FixtureEntry>, seen: &mut Option<Library>) -> Result<(), LibraryError> {
    let confirmed = seen.take();
    add_after(path, new, |lib, names| {
        if let Some(old) = confirmed {
            if old.fixtures.len() + old.items.len() != names.len()
                || old.fixtures.iter().any(|e| !names.contains(&e.name) || !lib.fixtures.contains(e))
                || old.items.iter().any(|e| !names.contains(&e.name) || !lib.items.contains(e))
            {
                return Err(LibraryError::Refused("The fixtures changed. Choose Save to check the list again.".into()));
            }
        } else if !names.is_empty() {
            // Nothing is written on refusal. Move just the clashing entries
            // out of this read rather than copying all the mesh data.
            lib.fixtures.retain(|e| names.contains(&e.name));
            lib.items.retain(|e| names.contains(&e.name));
            lib.unread.clear();
            *seen = Some(std::mem::take(lib));
            return Err(LibraryError::Exists(names));
        }
        Ok(())
    })
}

fn add_after(
    path: &Path,
    new: Vec<FixtureEntry>,
    confirm: impl FnOnce(&mut Library, Vec<String>) -> Result<(), LibraryError>,
) -> Result<(), LibraryError> {
    if new.is_empty() {
        return Err(LibraryError::Refused("no fixture to save".into()));
    }
    for (i, e) in new.iter().enumerate() {
        check_entry(e).map_err(LibraryError::Refused)?;
        if new[..i].iter().any(|o| o.name == e.name) {
            return Err(LibraryError::Refused(format!("fixture '{}' is saved twice", e.name)));
        }
    }
    alone(path, LibraryError::Io, || {
        let mut lib = load_library(path)?;
        new.iter().try_for_each(|e| readable(&lib, &e.name))?;
        let clash: Vec<String> = new.iter().filter(|e| lib.has(&e.name)).map(|e| e.name.clone()).collect();
        confirm(&mut lib, clash)?;
        lib.fixtures.retain(|o| !new.iter().any(|e| e.name == o.name));
        lib.items.retain(|o| !new.iter().any(|e| e.name == o.name));
        lib.fixtures.extend(new);
        save_library(path, &lib)
    })
}

/// Add the parameter entry `new` to the library at `path` (slice 42a): the
/// same rules as `add_entries` (a name already there is `Exists` unless
/// `replace`). The file becomes version 2.
pub fn add_item(path: &Path, new: LibraryItem, replace: bool) -> Result<(), LibraryError> {
    check_item(&new).map_err(LibraryError::Refused)?;
    alone(path, LibraryError::Io, || {
        let mut lib = load_library(path)?;
        readable(&lib, &new.name)?;
        if lib.has(&new.name) && !replace {
            return Err(LibraryError::Exists(vec![new.name]));
        }
        lib.fixtures.retain(|o| o.name != new.name);
        lib.items.retain(|o| o.name != new.name);
        lib.items.push(new);
        save_library(path, &lib)
    })
}

/// Remove entry `name` from the library at `path` (a confirmed file
/// edit; there is no undo, as for a deleted machine file).
pub fn delete_entry(path: &Path, name: &str) -> Result<(), LibraryError> {
    alone(path, LibraryError::Io, || {
        let mut lib = load_library(path)?;
        let before = lib.fixtures.len() + lib.items.len();
        lib.fixtures.retain(|e| e.name != name);
        lib.items.retain(|e| e.name != name);
        if lib.fixtures.len() + lib.items.len() == before {
            return Err(LibraryError::NotFound(name.to_owned()));
        }
        save_library(path, &lib)
    })
}

#[cfg(test)]
mod tests {
    use super::{load, save_within};

    /// #8341: a library that would not open again never replaces the old one.
    #[test]
    fn a_library_over_the_read_limit_keeps_the_old_file() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("fixtures.camfixtures");
        save_within(&path, &super::Library::default(), u64::MAX).expect("the empty library");
        let old = std::fs::read(&path).expect("old file");
        let limit = u64::try_from(old.len()).expect("small") - 1;
        let err = save_within(&path, &super::Library::default(), limit).expect_err("one byte over").to_string();
        assert!(err.contains("fixtures.camfixtures") && err.contains("byte limit"), "{err}");
        assert_eq!(std::fs::read(&path).expect("old file"), old);
        assert_eq!(load(&path), Ok(Vec::new()));
    }
}
