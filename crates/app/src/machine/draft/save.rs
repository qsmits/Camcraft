//! Machine file edits from the #383 editor. Compare the exact file the
//! user saw under CamCraft's shared file lock before atomic publication.

use std::path::{Path, PathBuf};

use super::{FieldKind, MachineDraft, is_shipped_path};
use crate::file_change::alone;
use crate::machine::store::{self, SaveError};

/// What Save As found at a different name. A broken link still occupies
/// its name and needs confirmation before the link itself can be replaced.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Revision {
    File(Vec<u8>),
    Link(PathBuf),
}

impl Revision {
    fn read(path: &Path) -> Result<Self, SaveError> {
        let read = if path.is_symlink() {
            std::fs::read_link(path).map(Self::Link)
        } else {
            std::fs::read(path).map(Self::File)
        };
        read.map_err(|e| SaveError::Io(format!("{}: {e}", path.display())))
    }
}

impl MachineDraft {
    /// Save over the file the draft came from.
    pub fn save(&mut self) -> Result<PathBuf, SaveError> {
        let Some(path) = self.path.clone().filter(|_| !self.read_only) else {
            return Err(SaveError::NeedsSaveAs);
        };
        self.publish(path, false)
    }

    /// Save under a name in the user folder. Only a previous Exists for
    /// that file allows a replacement, and then only until it changes.
    pub fn save_as(&mut self, dir: Option<&Path>, name: &str, replace: bool) -> Result<PathBuf, SaveError> {
        let path = store::file_in(dir.ok_or(SaveError::NoFolder)?, name)?;
        self.publish(path, replace)
    }

    /// The file editor can propose a new model name for the copy. A
    /// refusal keeps the draft intact, including a half-written field.
    pub fn save_as_named(&mut self, dir: Option<&Path>, name: &str, replace: bool, model: Option<&str>) -> Result<PathBuf, SaveError> {
        let Some(model) = model else { return self.save_as(dir, name, replace) };
        let mut copy = self.clone();
        copy.set("/general/model", FieldKind::Text, model).map_err(SaveError::BadName)?;
        let result = copy.save_as(dir, name, replace);
        if result.is_ok() {
            *self = copy;
        } else {
            self.replacement = copy.replacement;
        }
        result
    }

    fn publish(&mut self, path: PathBuf, replace: bool) -> Result<PathBuf, SaveError> {
        if is_shipped_path(&path) {
            return Err(SaveError::NeedsSaveAs);
        }
        let refusals = self.refusals();
        if !refusals.is_empty() {
            return Err(SaveError::Refused(refusals));
        }
        let text = self.text();
        let confirmed = self.replacement.take().filter(|_| replace);
        alone(&path, SaveError::Io, || {
            let own = self.path.as_ref().is_some_and(|p| {
                p == &path || matches!((p.canonicalize(), path.canonicalize()), (Ok(a), Ok(b)) if a == b)
            });
            if own {
                if self.read_only {
                    return Err(SaveError::NeedsSaveAs);
                }
                let current = std::fs::read_to_string(&path).map_err(|_| SaveError::Changed(path.clone()))?;
                if self.original.as_deref() != Some(current.as_str()) {
                    return Err(SaveError::Changed(path.clone()));
                }
                store::save_text(&path, &text)
            } else if let Some((target, seen)) = confirmed {
                if target != path || Revision::read(&path).ok().as_ref() != Some(&seen) {
                    return Err(SaveError::Changed(path.clone()));
                }
                store::save_text(&path, &text)
            } else {
                let result = store::save_text_new(&path, &text);
                if matches!(result, Err(SaveError::Exists(_))) {
                    self.replacement = Some((path.clone(), Revision::read(&path)?));
                }
                result
            }
        })?;
        self.original = Some(text.into());
        self.path = Some(path.clone());
        self.read_only = false;
        self.dirty = false;
        Ok(path)
    }
}
