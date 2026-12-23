//! Flow slice 30b (flow v1 step 12, "re-open where you left"): a project
//! opens at the place where it was saved: the same selected row and page,
//! and the same view and Browser folds. The place is view state, so it is not in the
//! project file (a shared job does not carry one user's view, and a look
//! never makes the document unsaved). It is kept per user, next to the
//! preferences, in `places.json`: one entry for each project path, the
//! newest first, at most [`MAX`]. A place that does not fit the document
//! any more (a deleted operation, a broken number) is not used: the
//! project opens as before, framed, on the Setup home.
//! Provenance: our own design (flow v1/v2 design notes); no vendor material.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::state::{SetupPage, State, UiTarget};

/// How many projects keep a place.
pub(crate) const MAX: usize = 20;

/// The row that was selected, by its name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name")]
pub(crate) enum Spot {
    Home,
    Operation(String),
    Tool(String),
    Model(String),
    Setup(String),
}

impl Spot {
    pub(crate) fn of(t: &UiTarget) -> Spot {
        match t {
            UiTarget::Operation(n) => Spot::Operation(n.clone()),
            UiTarget::Tool(n) if !n.is_empty() => Spot::Tool(n.clone()),
            UiTarget::Model(n) => Spot::Model(n.clone()),
            UiTarget::SetupNode(n, _) if !n.is_empty() => Spot::Setup(n.clone()),
            _ => Spot::Home,
        }
    }

    pub(crate) fn target(&self) -> UiTarget {
        match self {
            Spot::Home => UiTarget::None,
            Spot::Operation(n) => UiTarget::Operation(n.clone()),
            Spot::Tool(n) => UiTarget::Tool(n.clone()),
            Spot::Model(n) => UiTarget::Model(n.clone()),
            Spot::Setup(n) => UiTarget::SetupNode(n.clone(), SetupPage::Settings),
        }
    }
}

/// The place of one project: the row and the orbit of the view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Place {
    pub(crate) spot: Spot,
    /// Earlier places predate Browser folds. Every branch starts open.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub(crate) collapsed: std::collections::BTreeSet<String>,
    /// Target X, Y, Z, yaw, pitch and distance of the orbit camera.
    pub(crate) camera: [f64; 6],
}

impl Place {
    /// A camera that can be used: every number finite, a distance above zero.
    pub(crate) fn camera_ok(&self) -> bool {
        self.camera.iter().all(|v| v.is_finite()) && self.camera[5] > 0.0
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Places {
    entries: Vec<(String, Place)>,
}

/// The file of the places: beside the preferences file. `None` when the
/// session keeps no preferences file (tests, a browser build).
pub(crate) fn file_of(prefs: Option<&Path>) -> Option<PathBuf> {
    prefs?.parent().map(|d| d.join("places.json"))
}

/// The key of a project: its path, made absolute where the file exists.
fn key_of(project: &Path) -> String {
    std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf()).to_string_lossy().into_owned()
}

fn read_all(file: &Path) -> Places {
    std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// The place kept for `project`, if any.
pub(crate) fn read(file: &Path, project: &Path) -> Option<Place> {
    let key = key_of(project);
    read_all(file).entries.into_iter().find(|(k, _)| *k == key).map(|(_, p)| p)
}

/// Keep `place` for `project`: it becomes the newest entry; the oldest
/// entries past [`MAX`] go. The write is atomic (temp file, then rename).
pub(crate) fn write(file: &Path, project: &Path, place: Place) -> Result<(), String> {
    let key = key_of(project);
    let mut all = read_all(file);
    all.entries.retain(|(k, _)| *k != key);
    all.entries.insert(0, (key, place));
    all.entries.truncate(MAX);
    let text = serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?;
    camcraft_app::machine::store::write_atomic(file, &text).map_err(|e| format!("{e:?}"))
}

impl State {
    /// The place of the window now.
    pub(crate) fn place_now(&self) -> Place {
        let c = &self.cam;
        Place {
            spot: Spot::of(&self.ui_target),
            collapsed: self.browser_folds.collapsed.clone(),
            camera: [c.target[0], c.target[1], c.target[2], c.yaw, c.pitch, c.dist],
        }
    }

    /// After a save: keep the place for `project`. A failed write is logged
    /// and changes nothing else (the save itself stands).
    pub(crate) fn remember_place(&mut self, project: &Path) {
        let Some(file) = file_of(self.prefs_store.as_deref()) else { return };
        if let Err(why) = write(&file, project, self.place_now()) {
            diag_warn!("the place of {} was not kept: {why}", project.display());
        }
    }

    /// After an open: go to the place kept for `project`, when it still fits
    /// the document. View state only: no command, no unsaved mark.
    pub(crate) fn restore_place(&mut self, project: &Path) {
        let Some(place) = file_of(self.prefs_store.as_deref()).and_then(|f| read(&f, project)) else { return };
        if place.camera_ok() {
            let [x, y, z, yaw, pitch, dist] = place.camera;
            self.cam.target = [x, y, z];
            (self.cam.yaw, self.cam.pitch, self.cam.dist) = (yaw, pitch, dist);
        }
        let t = place.spot.target();
        if t != UiTarget::None && t.resolves_in(&self.world) {
            crate::actions::target(self, t);
        }
        // Restoring the page is not a new selection. Keep the user's last
        // folds even if they intentionally hid the selected row.
        self.restore_browser_folds(place.collapsed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: usize) -> Place {
        Place { spot: Spot::Operation(format!("Op{n}")), collapsed: Default::default(), camera: [1.0, 2.0, 3.0, 0.5, 0.25, 90.0 + n as f64] }
    }

    #[test]
    fn a_place_round_trips_and_the_newest_wins() {
        let dir = std::env::temp_dir().join(format!("camcraft-places-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("places.json");
        let _ = std::fs::remove_file(&file);
        let job = dir.join("job.camproj");
        assert_eq!(read(&file, &job), None, "no place before a save");
        assert!(write(&file, &job, place(1)).is_ok());
        assert!(write(&file, &job, place(2)).is_ok());
        assert_eq!(read(&file, &job), Some(place(2)), "the newest place of a project");
        for n in 0..MAX + 3 {
            assert!(write(&file, &dir.join(format!("other{n}.camproj")), place(n)).is_ok());
        }
        assert_eq!(read(&file, &job), None, "the oldest entries past MAX go");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_camera_is_not_used() {
        let mut p = place(1);
        assert!(p.camera_ok());
        p.camera[5] = 0.0;
        assert!(!p.camera_ok(), "a distance of zero");
        p.camera[5] = 10.0;
        p.camera[0] = f64::NAN;
        assert!(!p.camera_ok(), "a number that is not finite");
    }

    #[test]
    fn a_spot_names_the_row_and_comes_back_as_its_target() {
        for t in [UiTarget::Operation("Pocket1".into()), UiTarget::Tool("EM-6".into()), UiTarget::Model("Block".into())] {
            assert_eq!(Spot::of(&t).target(), t);
        }
        assert_eq!(Spot::of(&UiTarget::SetupNode("Setup1".into(), SetupPage::Post)), Spot::Setup("Setup1".into()));
        assert_eq!(Spot::of(&UiTarget::Stock), Spot::Home, "a page with no row of its own opens the Setup home");
        assert_eq!(Spot::of(&UiTarget::Tool(String::new())), Spot::Home);
    }
}
