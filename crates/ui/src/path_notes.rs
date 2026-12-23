//! The notes of a generated path, in two groups (coordinator, 23 Dec):
//! - a note to look at: the generator could not cut as asked, or cuts with
//!   another number than the page shows (`approach_page::entry_status_lines`),
//!   and each note whose text is not known here, because nobody can say that
//!   it is harmless;
//! - a quiet note: a report of a cut that went as asked ([`HARMLESS`]).
//!
//! The first group counts in the status line and in the Issues pill. Both
//! stand in the opened Issues row and under the details of the operation page,
//! so no note of a path is out of the window.
//! Provenance: our own design; no vendor material.

use camcraft_app::model;
use camcraft_app::world::{Entity, World};

use crate::egui_app::approach_page::entry_status_lines;

/// The lead of a line that is a note as the generator wrote it.
const NOTE: &str = "Note: ";

/// Words of the notes that only report what was asked. A new note text is not
/// in this list, so it counts until somebody has read it.
const HARMLESS: &[&str] = &[
    // The depth of the through holes, as the page states it.
    "through holes run ",
    // How many loops and passes, and the measured engagement under its limit.
    "deg engagement (limit",
    "corner/wall clean-up pass(es) emitted",
    "3D Finish boundary pass: one pass at",
    "rest machining reads the stock that the previous operations leave",
    // A cut deeper than the flutes in small steps is a normal way to work
    // (owner, 21 Dec); the shank that touches has its own finding.
    " has a flute length of ",
    // Where the first level of a Face stands when no Top Z is set.
    "facing staged from the stock top by the stepdown",
    // The levels, the bands and the sides of a rotary cut.
    ": radial stepdown ",
    " air moves (outside the stock, or the level above's own)",
    " mm developed at R ",
    "the picked chains group into ",
    // The facts of a burn and of a jet, from the numbers of the page.
    "sinker orbit: ",
    "sinker burn: ",
    "sinker side burn: ",
    "laser: requested power ",
    "past its start (overcut)",
];

/// The lines of `notes` to look at and the quiet ones, each text once. `lost`:
/// the notes about uncut material, which the incomplete state names itself.
pub(crate) fn split(notes: &[String], lost: &[String]) -> (Vec<String>, Vec<String>) {
    let (mut look, mut quiet): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for n in notes {
        if n.trim().is_empty() || lost.contains(n) {
            continue;
        }
        let known = entry_status_lines(std::slice::from_ref(n));
        let harmless = known.is_empty() && HARMLESS.iter().any(|w| n.contains(w));
        let lines = if known.is_empty() { vec![format!("{NOTE}{n}")] } else { known };
        let to = if harmless { &mut quiet } else { &mut look };
        for line in lines {
            if !to.contains(&line) {
                to.push(line);
            }
        }
    }
    (look, quiet)
}

/// Each line of the path of the operation `e` for its page: the ones to look
/// at, then the quiet ones. The notes about uncut material are among them.
pub(crate) fn page_lines(w: &World, e: &Entity) -> Vec<String> {
    let (look, quiet) = model::with_toolpath(w, e, |tp| split(&tp.path.notes, &[])).unwrap_or_default();
    look.into_iter().chain(quiet).collect()
}

/// [`split`] of the path of the operation `e`.
pub(crate) fn of(w: &World, e: &Entity) -> (Vec<String>, Vec<String>) {
    model::with_toolpath(w, e, |tp| split(&tp.path.notes, &tp.path.lost)).unwrap_or_default()
}

/// A line without its lead, as the end of a title.
pub(crate) fn plain(line: &str) -> &str {
    line.trim_start_matches("warning: ").trim_start_matches(NOTE).trim_end_matches('.')
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn a_known_harmless_note_is_quiet_and_an_unknown_or_a_changed_feed_asks_for_a_look() {
        let slow = "adaptive: the op feed 407 mm/min holds chip thinning for an optimal load of 15% of D; the Offset rings cut up to the full tool width, so they run at 288 mm/min".to_owned();
        let unknown = "words that no filter knows".to_owned();
        let known = "through holes run 1.500 mm past the part bottom (Break-through), the deepest to Z-16.500".to_owned();
        let lost = "a pocket was left uncut".to_owned();
        let notes = [slow.clone(), unknown.clone(), unknown.clone(), known.clone(), lost.clone()];
        let (look, quiet) = split(&notes, std::slice::from_ref(&lost));
        assert_eq!(look, vec![format!("warning: {slow}"), format!("Note: {unknown}")], "once, and not what another line has");
        assert_eq!(quiet, vec![format!("Note: {known}")]);
    }
}
