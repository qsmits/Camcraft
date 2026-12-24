//! Saved panel setups (#2339): per-user dock arrangements stored in
//! `panel-setups.json` beside `prefs.json`, split from `prefs.rs` along the
//! domain seam for the 400-line law.
//!
//! Provenance: our own design specced from issue #2339; the folder and
//! atomic write are `app::recent`'s (#662).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The saved panel-setup file's name inside the config folder. It is a
/// file of its own: a corrupt or older setup never takes the theme and
/// colour-vision preferences down with it.
pub const SETUPS_FILE_NAME: &str = "panel-setups.json";
/// The format tag the setups file carries; any other tag is refused.
pub const SETUPS_FORMAT: &str = "camcraft-panel-setups/1";
/// The longest setup name the store keeps, in characters.
pub const SETUP_NAME_MAX: usize = 48;

/// One named arrangement: the dock's own JSON, kept opaque here. The
/// surface owns what a dock looks like (splits, tab order, a float rect);
/// this module only keeps the value, writes it and gives it back.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedSetup {
    pub name: String,
    pub dock: serde_json::Value,
}

/// The person's saved panel setups (#2339): which panels are open, where
/// each is attached and how. This is the screen's, not the part's, so it
/// lives beside the theme and colour-vision preferences and never in the
/// project file.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelSetups {
    /// Show `last` at the next start.
    pub auto_load: bool,
    /// The setup the user saved or loaded most recently.
    pub last: Option<String>,
    /// In the order the user saved them.
    pub setups: Vec<SavedSetup>,
    /// The arrangement as it stood when the window last closed (#7841):
    /// the dock's own JSON, kept opaque like a saved setup's. The next
    /// start shows it while `auto_load` is on, so a pane moved by hand
    /// stays where the user put it without a named setup.
    pub at_close: Option<serde_json::Value>,
}

impl Default for PanelSetups {
    fn default() -> Self {
        Self { auto_load: true, last: None, setups: Vec::new(), at_close: None }
    }
}

/// The setups as the file spells them. A dock this module cannot judge is
/// kept as it reads; the surface refuses it by name at the load.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetupsOnDisk {
    format: String,
    /// Written only when off; absent reads as on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auto_load: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last: Option<String>,
    #[serde(default)]
    setups: Vec<SavedOnDisk>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at_close: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize)]
struct SavedOnDisk {
    name: String,
    dock: serde_json::Value,
}

/// Trim and check a setup name as the user typed it. The refusal is one
/// sentence and reads on the status line.
pub fn setup_name(raw: &str) -> Result<&str, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(String::from("the setup needs a name"));
    }
    if name.chars().count() > SETUP_NAME_MAX {
        return Err(format!("the setup name is longer than {SETUP_NAME_MAX} characters"));
    }
    if name.chars().any(char::is_control) {
        return Err(String::from("the setup name has a control character"));
    }
    Ok(name)
}

impl PanelSetups {
    /// The file text: our own `camcraft-panel-setups/1` JSON.
    #[must_use]
    pub fn to_json(&self) -> String {
        let disk = SetupsOnDisk {
            format: SETUPS_FORMAT.to_owned(),
            auto_load: (!self.auto_load).then_some(false),
            last: self.last.clone(),
            setups: self
                .setups
                .iter()
                .map(|s| SavedOnDisk { name: s.name.clone(), dock: s.dock.clone() })
                .collect(),
            at_close: self.at_close.clone(),
        };
        serde_json::to_string_pretty(&disk).unwrap_or_else(|e| {
            tracing::warn!("panel setups not serialised: {e}");
            String::new()
        })
    }

    /// Read the file text. A wrong format tag or broken JSON refuses the
    /// whole file. A setup with a bad name, a dock that is not an object,
    /// or a name that stands twice is dropped, named in the notes.
    pub fn from_json(text: &str) -> Result<(Self, Vec<String>), String> {
        let disk: SetupsOnDisk =
            serde_json::from_str(text).map_err(|e| format!("not a panel setup file ({e})"))?;
        if disk.format != SETUPS_FORMAT {
            return Err(format!("format '{}' is not {SETUPS_FORMAT}", disk.format));
        }
        let mut notes = Vec::new();
        let mut setups: Vec<SavedSetup> = Vec::new();
        for raw in disk.setups {
            let name = match setup_name(&raw.name) {
                Ok(n) => n.to_owned(),
                Err(why) => {
                    notes.push(format!("setup '{}' is dropped: {why}", raw.name));
                    continue;
                }
            };
            if !raw.dock.is_object() {
                notes.push(format!("setup '{name}' is dropped: its arrangement is not a saved dock"));
                continue;
            }
            if setups.iter().any(|s| s.name == name) {
                notes.push(format!("setup '{name}' stands twice - the second one is dropped"));
                continue;
            }
            setups.push(SavedSetup { name, dock: raw.dock });
        }
        let auto_load = disk.auto_load.unwrap_or(true);
        let last = match disk.last.as_deref().map(setup_name) {
            None => None,
            Some(Ok(n)) if setups.iter().any(|s| s.name == n) => Some(n.to_owned()),
            Some(Ok(n)) => {
                notes.push(format!("the last setup '{n}' is not in the file - starting with the default"));
                None
            }
            Some(Err(why)) => {
                notes.push(format!("the last setup name is dropped: {why}"));
                None
            }
        };
        let at_close = match disk.at_close {
            Some(dock) if !dock.is_object() => {
                notes.push(String::from("the arrangement at the last close is dropped: it is not a saved dock"));
                None
            }
            other => other,
        };
        Ok((Self { auto_load, last, setups, at_close }, notes))
    }

    /// The setup under `name`, if it is saved.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&SavedSetup> {
        self.setups.iter().find(|s| s.name == name)
    }

    /// Save an arrangement under `name`, replacing one of that name, and
    /// remember it as the last one used.
    pub fn upsert(&mut self, name: &str, dock: serde_json::Value) {
        match self.setups.iter_mut().find(|s| s.name == name) {
            Some(saved) => saved.dock = dock,
            None => self.setups.push(SavedSetup { name: name.to_owned(), dock }),
        }
        self.last = Some(name.to_owned());
    }

    /// Forget one setup. The last-used name is forgotten with it.
    pub fn remove(&mut self, name: &str) -> bool {
        let before = self.setups.len();
        self.setups.retain(|s| s.name != name);
        let removed = self.setups.len() != before;
        if removed && self.last.as_deref() == Some(name) {
            self.last = None;
        }
        removed
    }
}

/// This process's saved panel setups file, if a config folder resolves.
#[must_use]
pub fn setups_path() -> Option<PathBuf> {
    crate::recent::config_dir_for(std::env::consts::OS, |k| std::env::var_os(k))
        .map(|d| d.join(SETUPS_FILE_NAME))
}

/// Read the saved panel setups. No file yet is a quiet empty store; an
/// unreadable or corrupt one is an empty store with the reason logged and
/// returned - never a crash.
pub fn load_setups(path: &Path) -> (PanelSetups, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (PanelSetups::default(), None);
        }
        Err(e) => {
            let why = format!("panel setups not read ({}): {e} - the defaults are used", path.display());
            tracing::warn!("{why}");
            return (PanelSetups::default(), Some(why));
        }
    };
    match PanelSetups::from_json(&text) {
        Ok((p, notes)) if notes.is_empty() => (p, None),
        Ok((p, notes)) => {
            let why = format!("panel setups ({}): {}", path.display(), notes.join("; "));
            tracing::warn!("{why}");
            (p, Some(why))
        }
        Err(e) => {
            let why = format!("panel setups ignored ({}): {e} - the defaults are used", path.display());
            tracing::warn!("{why}");
            (PanelSetups::default(), Some(why))
        }
    }
}

/// Make one change of the saved set-ups: in `mine`, this window's, and in the
/// file as it stands now, which another window may have written. Then `mine`
/// has the file's set-ups too; one that only this window knows stays here. A
/// file that does not read (broken, or of a newer CamCraft) is refused by name
/// and not written; a set-up that does not read is written back as it stood.
pub fn change_setups<T>(path: &Path, mine: &mut PanelSetups, change: impl Fn(&mut PanelSetups) -> T) -> (T, Result<(), String>) {
    let out = change(mine);
    let wrote = crate::file_change::alone(path, |why| why, || {
        let (mut now, kept) = match std::fs::read_to_string(path) {
            Ok(text) => read_with_kept(&text).map_err(|why| format!("{}: {why} - the file is not changed", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (PanelSetups::default(), Vec::new()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        change(&mut now);
        // The last one used can be one that this window alone knows.
        if now.last.as_deref().is_some_and(|n| now.find(n).is_none()) {
            now.last = None;
        }
        crate::machine::store::write_atomic(path, &with_kept(&now, kept)?).map_err(|e| e.to_string())?;
        Ok(now)
    });
    if let Err(why) = &wrote {
        tracing::warn!("panel setups not written: {why}");
    }
    let wrote = wrote.map(|now| {
        for theirs in now.setups {
            match mine.setups.iter_mut().find(|s| s.name == theirs.name) {
                Some(s) => *s = theirs,
                None => mine.setups.push(theirs),
            }
        }
    });
    (out, wrote)
}

/// The set-ups of the file text, and the rows that [`PanelSetups::from_json`]
/// drops, as they stand.
fn read_with_kept(text: &str) -> Result<(PanelSetups, Vec<serde_json::Value>), String> {
    let (setups, _) = PanelSetups::from_json(text)?;
    let raw: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut seen: Vec<&str> = Vec::new();
    let rows = raw.get("setups").and_then(serde_json::Value::as_array).map_or(&[][..], Vec::as_slice);
    let kept = rows.iter().filter(|row| {
        let name = row.get("name").and_then(serde_json::Value::as_str).and_then(|n| setup_name(n).ok());
        match name.filter(|n| row.get("dock").is_some_and(serde_json::Value::is_object) && !seen.contains(n)) {
            Some(n) => {
                seen.push(n);
                false
            }
            None => true,
        }
    });
    let kept = kept.cloned().collect();
    Ok((setups, kept))
}

/// The file text of `setups` with the rows `kept` at the end.
fn with_kept(setups: &PanelSetups, kept: Vec<serde_json::Value>) -> Result<String, String> {
    let text = setups.to_json();
    if kept.is_empty() {
        return Ok(text);
    }
    let mut doc: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    doc.get_mut("setups").and_then(serde_json::Value::as_array_mut).ok_or("the panel setups have no list")?.extend(kept);
    serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())
}

/// Write the saved panel setups atomically, like the preferences. A
/// refusal is logged here and returned.
pub fn save_setups(path: &Path, setups: &PanelSetups) -> Result<(), String> {
    crate::machine::store::write_atomic(path, &setups.to_json()).map_err(|e| {
        let why = e.to_string();
        tracing::warn!("panel setups {why} ({})", path.display());
        why
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Two windows that read the same file save, use and delete in turn: the
    /// file keeps what each did.
    #[test]
    fn two_windows_in_turn_keep_the_set_ups_of_both() {
        let dir = std::env::temp_dir().join(format!("camcraft_two_windows_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(SETUPS_FILE_NAME);
        let (mut a, mut b) = (PanelSetups::default(), PanelSetups::default());
        let save = |mine: &mut PanelSetups, name: &str| change_setups(&path, mine, |s| s.upsert(name, json!({ "by": name }))).1.expect("written");
        let names = |s: &PanelSetups| s.setups.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        save(&mut a, "A");
        save(&mut b, "B");
        assert_eq!(names(&load_setups(&path).0), ["A", "B"]);
        assert!(b.find("A").is_some(), "the second window has both now");
        let (gone, wrote) = change_setups(&path, &mut b, |s| s.remove("A"));
        assert!(gone && wrote.is_ok());
        save(&mut a, "C");
        assert_eq!(names(&load_setups(&path).0), ["B", "C"], "a deleted one does not come back");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A broken file and one of a newer CamCraft stay as they are, byte for
    /// byte; the change is in this window only.
    #[test]
    fn a_file_that_does_not_read_is_not_written_over() {
        let dir = std::env::temp_dir().join(format!("camcraft_setups_unread_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let path = dir.join(SETUPS_FILE_NAME);
        for text in ["{ \"format\": \"camcraft-panel-setups/1\", ", "{ \"format\": \"camcraft-panel-setups/2\", \"setups\": [] }", ""] {
            std::fs::write(&path, text).expect("write");
            let mut mine = PanelSetups::default();
            let why = change_setups(&path, &mut mine, |s| s.upsert("A", json!({}))).1.expect_err("refused");
            assert!(why.contains(SETUPS_FILE_NAME) && why.contains("not changed"), "{why}");
            assert_eq!(std::fs::read_to_string(&path).expect("reads"), text);
            assert!(mine.find("A").is_some(), "the window keeps it");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A set-up that this version drops is written back as it stood.
    #[test]
    fn a_dropped_set_up_is_kept_in_the_file() {
        let dir = std::env::temp_dir().join(format!("camcraft_setups_kept_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("folder");
        let path = dir.join(SETUPS_FILE_NAME);
        let odd = [json!({ "name": "New form", "dock": "text" }), json!({ "name": "", "dock": { "x": 0.1 } }), json!({ "name": "A", "dock": { "second": true } })];
        let good = json!({ "name": "A", "dock": { "by": "A" } });
        let doc = json!({ "format": SETUPS_FORMAT, "setups": [odd[0], good, odd[1], odd[2]] });
        std::fs::write(&path, doc.to_string()).expect("write");
        let mut mine = load_setups(&path).0;
        for name in ["B", "C"] {
            change_setups(&path, &mut mine, |s| s.upsert(name, json!({}))).1.expect("written");
        }
        let now: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("reads")).expect("json");
        let rows = now["setups"].as_array().expect("rows");
        assert!(odd.iter().all(|o| rows.iter().filter(|r| *r == o).count() == 1), "{rows:?}");
        assert_eq!(load_setups(&path).0.setups.len(), 3, "A, B and C");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
