//! The stock as left before the selected operation (owner test, 22 Dec, 7):
//! with an operation selected or open, the view draws the stock cut down to
//! the plane an earlier whole-top Face of its setup leaves, not the raw box.
//! The same plane gives a new operation its top (`operation::faced_plane`).
//! "Show the raw stock" in the View door turns it off. View only: no
//! document change.
//! Provenance: our own design notes (flow v2 4.3, the stock a step leaves).

use std::sync::Arc;

use camcraft_app::{model, program_entry};

use crate::state::{State, UiTarget};

/// The operation whose incoming stock the view shows: the open page's,
/// else the selected one.
pub(crate) fn operation(state: &State) -> Option<String> {
    match state.pane_target() {
        UiTarget::Operation(name) => Some(name),
        _ => state.selected_operation(),
    }
}

/// The plane (world Z) the stock stands at before that operation, `None`
/// to draw the raw stock.
#[must_use]
pub(crate) fn plane(state: &State) -> Option<f64> {
    if state.session_prefs.library.raw_stock {
        return None;
    }
    let name = operation(state)?;
    let e = model::find_by_name(&state.world, &name)?;
    let setup = program_entry::effective_setup(&state.world, &e);
    camcraft_app::operation::faced_plane(&state.world, setup.as_deref(), Some(&name))
}

/// `src` (world vertices of the stock) with every vertex over [`plane`]
/// brought down to it: exact for the upright prism stocks a whole-top Face
/// cuts. The same allocation when there is nothing to cut.
#[must_use]
pub(crate) fn verts(state: &State, src: &Arc<Vec<[f32; 3]>>) -> Arc<Vec<[f32; 3]>> {
    #[allow(clippy::cast_possible_truncation)]
    let Some(z) = plane(state).map(|z| z as f32).filter(|z| src.iter().any(|v| v[2] > *z)) else {
        return Arc::clone(src);
    };
    Arc::new(src.iter().map(|v| [v[0], v[1], v[2].min(z)]).collect())
}
