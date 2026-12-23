//! The notes of a generated path that ask for nothing: how the generator cut
//! what it was asked to cut. The lines that ask for a look are
//! `approach_page::entry_status_lines`; each other note is here, so no note
//! of a path is out of the window. The operation page and the opened Issues
//! row list them.
//! Provenance: our own design; no vendor material.

use camcraft_app::model;
use flecs_ecs::prelude::{Entity, World};

use crate::egui_app::approach_page::entry_status_lines;

/// The lead of such a line.
const NOTE: &str = "Note: ";

/// The lines of `notes` that `entry_status_lines` does not have. `lost`: the
/// notes about uncut material, which the incomplete state already names.
pub(crate) fn quiet(notes: &[String], lost: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in notes {
        if n.trim().is_empty() || lost.contains(n) || !entry_status_lines(std::slice::from_ref(n)).is_empty() {
            continue;
        }
        let line = format!("{NOTE}{n}");
        if !out.contains(&line) {
            out.push(line);
        }
    }
    out
}

/// [`quiet`] of the path of the operation `e`.
pub(crate) fn quiet_of(w: &World, e: &Entity) -> Vec<String> {
    model::with_toolpath(w, e, |tp| quiet(&tp.path.notes, &tp.path.lost)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::quiet;

    #[test]
    fn each_note_is_a_quiet_line_or_a_line_that_asks_for_a_look() {
        let slow = "adaptive: the op feed 407 mm/min holds chip thinning for an optimal load of 15% of D; the Offset rings cut up to the full tool width, so they run at 288 mm/min".to_owned();
        let unknown = "a words that no filter knows".to_owned();
        let lost = "a pocket was left uncut".to_owned();
        let notes = [slow.clone(), unknown.clone(), unknown.clone(), lost.clone()];
        assert_eq!(quiet(&notes, std::slice::from_ref(&lost)), vec![format!("Note: {unknown}")], "once, and not what another line has");
        // Another feed than the page says asks for a look.
        assert_eq!(crate::egui_app::approach_page::entry_status_lines(std::slice::from_ref(&slow)), vec![format!("warning: {slow}")]);
    }
}
