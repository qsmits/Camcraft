//! "Stock above the jaws" on a built-in vise's own row (owner test, 22 Dec,
//! point 4): the stock is raised on parallels so that its top stands that
//! far over the jaws, in one undo step, through the existing parallels fit
//! (`AccessoryPlacement::UnderStockInVise`). Before, this lived only in Add
//! workholding > Add accessory > Parallels. A Face whose cut reaches the
//! jaw top says so under its Cut Z at once (`face_jaw_note`).
//! Provenance: our own row over this repo's parallels fit; parallels under
//! a part in a vise are public shop practice.

use egui::Ui;

use camcraft_app::accessory::Accessory;
use camcraft_app::commands::AccessoryPlacement;
use camcraft_app::fixture;

use camcraft_app::operation::{Height, resolve_height};
use camcraft_app::world::World;

use super::fields::num;
use super::layout::{consequence, hint, prop_row, small_button};
use crate::state::{CommandKind, State};

/// The words of the row.
pub(crate) const ABOVE: &str = "Stock above the jaws";
/// The button of the row.
pub(crate) const RAISE: &str = "Raise on parallels";
/// The height a new raise proposes (mm): enough to face and to chamfer.
const PROPOSED_ABOVE: f64 = 5.0;

/// The row under the jaw opening of vise `name` in `setup`.
pub(super) fn row(ui: &mut Ui, state: &mut State, name: &str, setup: Option<String>) {
    let placed = fixture::tagged(&state.world, setup.as_deref())
        .iter()
        .any(|(_, e)| fixture::def_of(&state.world, e).and_then(|d| d.accessory).is_some_and(|a| matches!(a, Accessory::Parallels { .. })));
    if placed {
        hint(ui, "the stock stands on parallels: change their height on their own row");
        return;
    }
    let id = ui.make_persistent_id(("stock-above", name));
    let mut above = ui.data_mut(|d| *d.get_temp_mut_or(id, PROPOSED_ABOVE));
    let u = state.units();
    prop_row(ui, ABOVE, |ui| num(ui, u, &mut above));
    ui.data_mut(|d| d.insert_temp(id, above));
    let hover = "Put parallels under the stock so its top stands this far over the jaws; the vise drops to suit. One undo step";
    if small_button(ui, RAISE).on_hover_text(hover).clicked()
        && let Some(params) = Accessory::default_of("parallels")
    {
        let placement = AccessoryPlacement::UnderStockInVise { vise: name.to_owned(), above };
        state.pending.push_back(CommandKind::InsertAccessory { setup, params, placement });
    }
}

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
