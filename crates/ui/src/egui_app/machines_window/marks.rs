//! #6570: the favourite marks of the machine library: the star cell of a row
//! and the detail card's star button. A mark is a line of the user's
//! preferences (`LibraryPrefs`): clicking one writes the file and queues no
//! command, and the row stays where it is selected.
//! Provenance: our own cell over the SolidCraft kit's icon painter; no
//! HSMWorks material involved.

use egui::{Rect, Sense, Ui, Vec2};
use solidcraft_ui_kit::icons::paint_ink;

use super::rows::Row;
use crate::egui_app::layout::button;
use crate::state::State;

/// The star's side. The cell is wider, so the hit target is easy to reach.
const SIDE: f32 = 16.0;
/// A star that is off stands back until the pointer is over it.
const OFF_OPACITY: f32 = 0.45;
/// The words of the star button of the detail card.
pub(crate) const ADD: &str = "Add to favourites";
pub(crate) const REMOVE: &str = "Remove from favourites";

/// The star cell of `r`. Returns whether it was clicked. The cell takes the
/// pointer but not the keyboard: the row is the one Tab stop, and the detail
/// card's button is the keyboard's way to star a machine.
pub(super) fn star_cell(ui: &mut Ui, r: &Row) -> bool {
    let rect = Rect::from_center_size(ui.max_rect().center(), Vec2::splat(SIDE));
    let sense = Sense::CLICK;
    let response = ui.interact(rect.expand(4.0), ui.scope_id().with(("star", r.index)), sense);
    let hot = response.hovered() || r.favorite;
    // The ink is the theme's own text colour: the kit's palette pick left the star
    // pale on a light row (seen in the light picture of the selected row).
    let ink = if r.favorite { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
    let ink = if hot { ink } else { ink.gamma_multiply(OFF_OPACITY) };
    paint_ink(ui.painter(), rect, if r.favorite { "star_filled" } else { "star" }, ink);
    response.on_hover_text(if r.favorite { REMOVE } else { ADD }).clicked()
}

/// Star or unstar machine `id` and write the preferences.
pub(super) fn toggle(state: &mut State, id: &str) {
    state.session_prefs.library.toggle_machine(id);
    state.persist_prefs();
}

/// The detail card's star button. Returns the id to toggle, if it was clicked.
pub(super) fn card_button(ui: &mut Ui, state: &State, id: &str) -> Option<String> {
    let words = if state.session_prefs.library.machine_is_favorite(id) { REMOVE } else { ADD };
    button(ui, words).clicked().then(|| id.to_owned())
}
