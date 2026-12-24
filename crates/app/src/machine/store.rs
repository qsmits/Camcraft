//! Where the user's machine files live and how one is written (issue
//! #383): the user machines folder, resolved per the #287 decision, and
//! the validated, atomic save.
//!
//! Provenance: our own resolver, specced from the decision recorded on
//! #287 (`CAMCRAFT_MACHINES`, else `<platform data dir>/camcraft/machines`)
//! and the platforms' published per-user data locations (Windows
//! `%APPDATA%`, macOS `~/Library/Application Support`, the XDG Base
//! Directory spec's `$XDG_DATA_HOME` / `~/.local/share`); the atomic save
//! is the write-temp-then-rename pattern from the `std::fs::rename` docs.
//!
//! A save is all or nothing: the text is validated first and a refused
//! file is never written; a good one goes to a temp file beside the
//! target and is renamed over it, so a crash mid-write leaves the old
//! file whole, never half a machine.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use super::validate::{validate_text, Refusal};

/// The override: an absolute folder of user `.mch` files.
pub const ENV_VAR: &str = "CAMCRAFT_MACHINES";

/// The user machines folder from an environment lookup, for the named
/// platform (`std::env::consts::OS`). Pure, so the order is testable
/// without touching the process environment. `None` = no home to put
/// one in (the pane then lists the shipped library only, and Save As
/// says why it cannot save).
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
    Some(data.join("camcraft").join("machines"))
}

/// The user machines folder for this process.
#[must_use]
pub fn user_dir() -> Option<PathBuf> {
    user_dir_for(std::env::consts::OS, |k| std::env::var_os(k))
}

/// Why a save did not happen. Nothing was written in every case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// The validator refused the file; each refusal by name.
    Refused(Vec<Refusal>),
    /// A shipped machine, or one never saved: it needs Save As.
    NeedsSaveAs,
    /// Save As would replace this file; ask before replacing.
    Exists(PathBuf),
    /// The machine on disk is no longer the one the user saw.
    Changed(PathBuf),
    /// No user machines folder could be resolved.
    NoFolder,
    /// The file name is not a plain name.
    BadName(String),
    /// The disk refused (the OS error, in words).
    Io(String),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::Refused(r) => {
                write!(f, "not saved - {} refusal{}", r.len(), if r.len() == 1 { "" } else { "s" })
            }
            SaveError::NeedsSaveAs => write!(f, "a shipped or new machine is saved with Save As"),
            SaveError::Exists(p) => write!(f, "{} already exists", p.display()),
            SaveError::Changed(p) => write!(f, "{} changed or was removed. Reopen the file or save under a new name.", p.display()),
            SaveError::NoFolder => {
                write!(f, "no user machines folder (set {ENV_VAR} or a home folder)")
            }
            SaveError::BadName(why) => write!(f, "file name {why}"),
            SaveError::Io(e) => write!(f, "not saved - {e}"),
        }
    }
}

/// A Save As name made into a `.mch` file name in `dir`, or why it is not one
/// ([`crate::file_name`]), so a save can only ever land in the user machines
/// folder.
pub fn file_in(dir: &Path, name: &str) -> Result<PathBuf, SaveError> {
    crate::file_name::plain(name, "mch").map(|file| dir.join(file)).map_err(|why| SaveError::BadName(why.to_string()))
}

/// The temp file that [`write_atomic`] writes before its rename: a hidden
/// file beside `path`, named for the target, this process and the calling
/// thread. Two saves at the same moment run on two threads (an autosave
/// and a save by the user), so they never share a temp file; the saves of
/// one thread run one after another, so its name can repeat. `None` when
/// `path` names no file.
#[must_use]
pub fn temp_path_for(path: &Path) -> Option<PathBuf> {
    let dir = path.parent()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    Some(dir.join(format!(".{name}.{}.{}.tmp", std::process::id(), thread_number())))
}

/// The names that a save tries for its temp file, in order: the one of
/// [`temp_path_for`], then others beside it.
pub fn temp_paths_for(path: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let first = temp_path_for(path);
    (0..TEMP_TRIES).filter_map(move |n| first.as_ref().map(|t| if n == 0 { t.clone() } else { t.with_extension(format!("{n}.tmp")) }))
}

const TEMP_TRIES: usize = 16;

/// The temp file, new and ours: a name that something has already (a file
/// that a crash left, a link to a file elsewhere) is passed over, never
/// opened. A `private` one is for the user only (Unix).
fn create_temp(path: &Path, private: bool) -> std::io::Result<(std::fs::File, PathBuf)> {
    use std::io::{Error, ErrorKind};
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    for tmp in temp_paths_for(path) {
        match options.open(&tmp) {
            Ok(f) => return Ok((f, tmp)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    Err(Error::new(ErrorKind::AlreadyExists, format!("no free name for the temp file of {}", path.display())))
}

/// A number for the calling thread, taken from one counter the first time
/// the thread asks and kept for the thread's life: different threads of
/// this process never get the same number.
fn thread_number() -> usize {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    thread_local! {
        static NUMBER: usize = NEXT.fetch_add(1, Ordering::Relaxed);
    }
    NUMBER.with(|n| *n)
}

/// Write `text` to `path` atomically: a temp file in the same folder,
/// flushed, then renamed over the target. The folder is created when
/// missing. On any failure the temp file is removed and the target is
/// as it was. Machine files, preferences, recent files, view settings
/// and project files all save through here.
pub fn write_atomic(path: &Path, text: &str) -> Result<(), SaveError> {
    replace_atomic(path, text).map_err(|e| SaveError::Io(e.to_string()))
}

/// [`write_atomic`], with the error of the disk as it is.
pub(crate) fn replace_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    publish_atomic(path, text, false, |tmp, path| std::fs::rename(tmp, path))
}

/// [`replace_atomic`] for a file that only the user reads (mode 0600 on Unix),
/// in a folder that is there already.
pub(crate) fn replace_atomic_private(path: &Path, text: &str) -> std::io::Result<()> {
    publish_atomic(path, text, true, |tmp, path| std::fs::rename(tmp, path))
}

/// Publish a complete file only if its name is still available. Linking
/// the staged file checks for an existing name at the point of publication.
pub(crate) fn write_atomic_new(path: &Path, text: &str) -> std::io::Result<()> {
    publish_atomic(path, text, false, |tmp, path| link_or_create(tmp, path, text, |a, b| std::fs::hard_link(a, b)))
}

/// Link `tmp` to `path`. A disk without links (exFAT, some shares) gets the
/// text in a file that is new, too: neither way writes over a file.
fn link_or_create(tmp: &Path, path: &Path, text: &str, link: impl FnOnce(&Path, &Path) -> std::io::Result<()>) -> std::io::Result<()> {
    use std::io::Write;
    match link(tmp, path) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {}
        done => return done,
    }
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    let wrote = f.write_all(text.as_bytes()).and_then(|()| f.sync_all());
    drop(f);
    if wrote.is_err() {
        let _ = std::fs::remove_file(path);
    }
    wrote
}

fn publish_atomic(
    path: &Path,
    text: &str,
    private: bool,
    publish: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind, Write};

    let dir = path.parent().ok_or_else(|| Error::new(ErrorKind::InvalidInput, format!("{} has no folder", path.display())))?;
    if path.file_name().is_none() {
        return Err(Error::new(ErrorKind::InvalidInput, format!("{} names no file", path.display())));
    }
    if !private {
        std::fs::create_dir_all(dir)?;
    }
    let (mut f, tmp) = create_temp(path, private)?;
    let wrote = (|| {
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        publish(&tmp, path)
    })();
    let _ = std::fs::remove_file(&tmp);
    wrote
}

/// Delete the user's machine file `path`. Only a `.mch` directly inside the
/// user machines folder `dir` is the user's to delete here: a shipped file or
/// a file elsewhere on the disk is refused by name.
pub fn remove(dir: &Path, path: &Path) -> Result<(), String> {
    let mch = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("mch"));
    if path.parent() != Some(dir) || !mch {
        return Err(format!("{} is not a machine file in {}", path.display(), dir.display()));
    }
    std::fs::remove_file(path).map_err(|e| e.to_string())
}

/// Remove exactly the machine shown when the window asked.
pub fn remove_shown(dir: &Path, entry: &super::library::MachineEntry) -> Result<(), String> {
    let super::library::MachineSource::File(path) = &entry.source else {
        return Err("A shipped machine cannot be removed".into());
    };
    crate::file_change::alone(path, |why| why, || {
        let seen = entry.text.as_deref().ok_or("Cannot check this machine. Read the file again.")?;
        if crate::data_dir::read_bounded_text(path, crate::data_dir::MAX_BYTES).as_deref().ok() != Some(seen) {
            return Err(format!("{} changed or was removed. Refresh the list and check the machine.", path.display()));
        }
        remove(dir, path)
    })
}

/// Export has no preview of a file at the chosen destination. Only
/// publish under a free name, keeping the original text verbatim.
pub fn export_new(path: &Path, text: &str) -> Result<(), String> {
    crate::data_dir::check_written_size(path, text.len(), crate::data_dir::MAX_BYTES).map_err(|e| e.to_string())?;
    crate::file_change::alone(path, |why| why, || {
        write_atomic_new(path, text).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => "File already exists. Choose a new name.".to_owned(),
            _ => e.to_string(),
        })
    })
}

/// Validate, then write atomically. A refused file is not written.
pub fn save_text(path: &Path, text: &str) -> Result<(), SaveError> {
    checked(path, text)?;
    write_atomic(path, text)
}

/// [`save_text`] for a name that must be free: a file that is there, also one
/// that came a moment ago, stays as it is.
pub fn save_text_new(path: &Path, text: &str) -> Result<(), SaveError> {
    checked(path, text)?;
    write_atomic_new(path, text).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => SaveError::Exists(path.to_owned()),
        _ => SaveError::Io(e.to_string()),
    })
}

fn checked(path: &Path, text: &str) -> Result<(), SaveError> {
    crate::data_dir::check_written_size(path, text.len(), crate::data_dir::MAX_BYTES)
        .map_err(|e| SaveError::Io(e.to_string()))?;
    let refusals = validate_text(text);
    if refusals.is_empty() { Ok(()) } else { Err(SaveError::Refused(refusals)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("camcraft_store_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        dir
    }

    /// A link under the name of the temp file is not followed: the file that it
    /// points at stays, and the save takes the next name.
    #[cfg(unix)]
    #[test]
    fn a_link_in_the_place_of_the_temp_file_is_not_written_through() {
        let dir = folder("link");
        let (target, other) = (dir.join("a.mch"), dir.join("other.txt"));
        std::fs::write(&other, "not yours").expect("write");
        let tmp = temp_path_for(&target).expect("a name");
        std::os::unix::fs::symlink(&other, &tmp).expect("link");
        for write in [replace_atomic, write_atomic_new, replace_atomic_private] {
            let _ = std::fs::remove_file(&target);
            write(&target, "machine").expect("saved");
            assert_eq!(std::fs::read_to_string(&target).expect("read"), "machine");
            assert_eq!(std::fs::read_to_string(&other).expect("read"), "not yours");
            assert!(target.symlink_metadata().is_ok_and(|m| m.is_file()), "a file, not the link");
        }
        assert_eq!(std::fs::read_dir(&dir).expect("list").count(), 3, "the link, its file and the target");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The private file is the user's from its first byte, also over one that
    /// was open to others, and it makes no folder.
    #[cfg(unix)]
    #[test]
    fn a_private_file_is_for_the_user_only() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("private");
        let path = dir.join("1.json");
        std::fs::write(&path, "old").expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("open to others");
        replace_atomic_private(&path, "token").expect("saved");
        assert_eq!(std::fs::metadata(&path).expect("there").permissions().mode() & 0o777, 0o600);
        let (_, tmp) = create_temp(&path, true).expect("a temp file");
        assert_eq!(std::fs::metadata(&tmp).expect("there").permissions().mode() & 0o777, 0o600, "before the rename, too");
        assert!(replace_atomic_private(&dir.join("none").join("1.json"), "token").is_err() && !dir.join("none").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Save As without a confirmed replacement: a name that is taken stays as it
    /// is, also one that a look at the folder does not see (a link to a file
    /// that is gone, like a file that comes between the look and the save).
    #[cfg(unix)]
    #[test]
    fn save_as_never_replaces_a_name_that_was_not_confirmed() {
        use crate::machine::{draft::MachineDraft, library::MachineSource};
        let dir = folder("taken");
        let taken = dir.join("mine.mch");
        std::os::unix::fs::symlink(dir.join("gone"), &taken).expect("link");
        assert!(!taken.exists(), "a look does not see it");
        let mut m = MachineDraft::from_template(&MachineSource::Builtin("Lathe")).expect("a copy");
        assert_eq!(m.save_as(Some(&dir), "mine", false), Err(SaveError::Exists(taken.clone())));
        assert!(taken.is_symlink() && m.path.is_none(), "nothing is written");
        assert_eq!(m.save_as(Some(&dir), "mine", true), Ok(taken.clone()), "a confirmed one is replaced");
        assert!(!taken.is_symlink() && taken.is_file());
        assert_eq!(m.save_as(Some(&dir), "mine", false), Ok(taken), "its own file needs no question");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_machine_file_has_no_name_of_a_windows_device() {
        for bad in ["NUL", "com1.mch", "a\nb", "a?b", &"a".repeat(300)] {
            assert!(matches!(file_in(Path::new("m"), bad), Err(SaveError::BadName(_))), "{bad:?}");
        }
        assert_eq!(file_in(Path::new("m"), "shop mill"), Ok(Path::new("m").join("shop mill.mch")));
    }

    #[test]
    fn a_disk_without_links_still_gets_a_new_file_and_keeps_an_old_one() {
        let dir = folder("nolink");
        let (tmp, path) = (dir.join("t"), dir.join("a.mch"));
        let no_links = |_: &Path, _: &Path| Err(std::io::Error::from(std::io::ErrorKind::Unsupported));
        link_or_create(&tmp, &path, "one", no_links).expect("a new file");
        let again = link_or_create(&tmp, &path, "two", no_links).expect_err("it is there");
        assert_eq!(again.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "one");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Only a `.mch` directly in the user's folder is deleted.
    #[test]
    fn remove_deletes_a_machine_file_of_the_users_folder_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("camcraft_store_remove_{}", std::process::id()));
        let below = dir.join("below");
        std::fs::create_dir_all(&below).expect("folder");
        let (mine, other, deep) = (dir.join("shop.mch"), dir.join("notes.txt"), below.join("deep.mch"));
        for f in [&mine, &other, &deep] {
            std::fs::write(f, "{}").expect("write");
        }
        assert!(remove(&dir, &other).is_err_and(|why| why.contains("notes.txt")), "not a machine file");
        assert!(remove(&dir, &deep).is_err(), "not directly in the folder");
        assert!(remove(&dir, &mine).is_ok() && !mine.exists());
        assert!(other.exists() && deep.exists(), "the refused files stay");
        assert!(remove(&dir, &mine).is_err(), "a file that is gone is said");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
