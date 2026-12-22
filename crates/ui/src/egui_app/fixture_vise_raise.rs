//! Owner test 22 Dec (point 4): the stock raised on parallels lives on the
//! vise's own rows ("Above the jaws", `vise_card`). A Face whose cut reaches the
//! jaw top says so under its Cut Z at once (`face_jaw_note`).
//! Provenance: our own row over this repo's parallels fit; parallels under
//! a part in a vise are public shop practice.

use egui::Ui;

use camcraft_app::operation::{Height, resolve_height};
use camcraft_app::world::World;

use super::layout::consequence;

/// The note under a Face's Cut Z when the cut reaches the top of a vise
/// jaw of its setup: the cutter overhangs the stock and meets the jaws.
/// Said at once; the collision check still judges the path.
pub(super) fn face_jaw_note(ui: &mut Ui, world: &World, setup: Option<&str>, cut_z: Height) {
    if let Some(words) = jaw_words(world, setup, cut_z) {
        consequence(ui, &words);
    }
}

/// The words of [`face_jaw_note`], `None` while the cut stays over the jaws.
#[must_use]
pub(crate) fn jaw_words(world: &World, setup: Option<&str>, cut_z: Height) -> Option<String> {
    let jaws = camcraft_app::vise_jaws::jaw_top_z(world, setup)?;
    let cut = resolve_height(world, setup, None, cut_z)?;
    (cut <= jaws + 1e-6).then(|| {
        format!(
            "the cut reaches the vise jaws ({:.3} mm under their top): raise the stock above the jaws on the vise row, or cut less deep",
            jaws - cut
        )
    })
}
