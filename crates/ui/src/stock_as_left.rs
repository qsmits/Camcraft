//! The stock as left before the selected operation (owner test, 22 Dec, 7):
//! with an operation selected or open, the view draws the stock cut down to
//! the plane an earlier whole-top Face of its setup leaves, not the raw box.
//! The same plane gives a new operation its top (`operation::faced_plane`).
//! "Show the raw stock" in the View door turns it off. View only: no
//! document change.
//!
//! A setup whose stock is "What <previous setup> leaves behind" starts from
//! the body the setups before it leave (#317, the program sim): with one of
//! its operations selected or open the view draws that body (the teal
//! incoming sheet of `incoming_view`) in place of the setup's own raw box.
//! Where the simulation view cannot draw a program of several setups
//! (`stock_view`, one setup's stock only), [`carried_note`] says so in
//! plain words on the Stock group and the playback card.
//! Provenance: our own design notes (flow v2 4.3, the stock a step leaves).

use std::sync::Arc;

use camcraft_app::{model, program_entry};

use crate::state::{State, UiTarget};

/// The operation whose incoming stock the view shows: the playing one of a job
/// with more setups, the open page's, else the selected one.
pub(crate) fn operation(state: &State) -> Option<String> {
    if let Some((op, _)) = crate::play_setup::playing(state) {
        return Some(op);
    }
    match state.pane_target() {
        UiTarget::Operation(name) => Some(name),
        _ => state.selected_operation(),
    }
}

/// Another page is open and no operation is selected: the draft of the
/// operation that was left stays in memory, but its picks are not what is on
/// screen (as its heights, `interact_heights::operation_shown`).
pub(crate) fn page_left(state: &State) -> bool {
    state.ui_target != UiTarget::None && operation(state).is_none()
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

/// The setup of the operation the view follows, when its stock is carried
/// from the setup before it ("What <previous> leaves behind").
#[must_use]
pub(crate) fn carried_setup(state: &State) -> Option<String> {
    if state.session_prefs.library.raw_stock {
        return None;
    }
    let name = operation(state)?;
    let e = model::find_by_name(&state.world, &name)?;
    let setup = program_entry::effective_setup(&state.world, &e)?;
    (camcraft_app::setup_stock::effective(&state.world, &setup) == Some(camcraft_app::setup_stock::StockSource::FromPrevious)).then_some(setup)
}

/// The words for a program whose toolpaths stand in several setups while a
/// setup takes the stock the one before it leaves (`None`: any setup of the
/// program); during a playback, what the view does not show (`play_setup::uncut_note`). `None` when neither applies.
#[must_use]
pub(crate) fn carried_note(state: &State, setup: Option<&str>) -> Option<String> {
    if crate::play_setup::playing(state).is_some() {
        return crate::play_setup::uncut_note(state);
    }
    let w = &state.world;
    let carried = |s: &str| camcraft_app::setup_stock::effective(w, s) == Some(camcraft_app::setup_stock::StockSource::FromPrevious);
    // A setup on its own blank takes nothing over, whatever the others do.
    let setup = match setup {
        Some(s) => Some(s.to_owned()).filter(|s| carried(s)),
        None => camcraft_app::setup::names(w).into_iter().find(|s| carried(s)),
    }?;
    let mut with_paths: Vec<Option<String>> = Vec::new();
    for (_, e) in model::named_entities(w) {
        if model::is_operation(w, &e) && model::has_toolpath(w, &e) {
            let s = camcraft_app::setup::effective(w, program_entry::effective_setup(w, &e).as_deref());
            if !with_paths.contains(&s) {
                with_paths.push(s);
            }
        }
    }
    if with_paths.len() < 2 {
        return None;
    }
    let prev = camcraft_app::setup_stock::previous(w, &setup).unwrap_or_else(|| "the setup before".to_owned());
    Some(format!("The operations and the simulation start from the stock left by {prev}."))
}

/// The status line when the simulation view refuses: for a program of
/// several setups with a carried stock, [`carried_note`]'s plain words.
#[must_use]
pub(crate) fn sim_words(state: &State, err: &str) -> String {
    let active = camcraft_app::setup::active(&state.world);
    carried_note(state, active.as_deref()).or_else(|| carried_note(state, None)).unwrap_or_else(|| format!("simulation shows the uncut stock: {err}"))
}

/// `src` (world vertices of the stock) with every vertex over [`plane`]
/// brought down to it: exact for the upright prism stocks a whole-top Face
/// cuts. The same allocation when there is nothing to cut.
#[must_use]
pub(crate) fn verts(state: &State, src: &Arc<Vec<[f32; 3]>>) -> Arc<Vec<[f32; 3]>> {
    // A carried setup: the incoming body stands in the view; the own raw box goes.
    if carried_setup(state).is_some() && crate::incoming_view::mesh(state).is_some() {
        return Arc::new(Vec::new());
    }
    #[allow(clippy::cast_possible_truncation)]
    let Some(z) = plane(state).map(|z| z as f32).filter(|z| src.iter().any(|v| v[2] > *z)) else {
        return Arc::clone(src);
    };
    Arc::new(src.iter().map(|v| [v[0], v[1], v[2].min(z)]).collect())
}
