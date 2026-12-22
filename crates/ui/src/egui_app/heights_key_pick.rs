//! #6367 slice 1 (the UI audit of 10 December 2026): the heights key shows
//! the picked face beside the Cut row, so the active selection and the cut
//! reference are read side by side. A Face whose Cut Z reads the stock top
//! while the picked face stands lower showed only "Cut 17.00 mm"; the
//! key now adds "Picked face 15.00 mm (2.00 mm under the stock top)",
//! or the short reason the pick names no finish plane.
//!
//! View only: it reads [`camcraft_app::operation::face_plane`] over the
//! draft and changes no height.
//!
//! Provenance: our own design (issue #6367); no vendor material.

use camcraft_app::operation::face_plane::{self as fp, finish_plane};
use camcraft_app::operation::{OpParams, SrcRef};

use super::Row;
use crate::state::State;

/// The row's name.
pub(crate) const PICKED_FACE: &str = "Picked face";
/// The row's line colour: the viewport's pick ink, as the row names the
/// picked face (it marks no plane the scene draws).
pub(crate) const RGB: [f32; 3] = crate::egui_app::theme::LineInks::DARK_GROUND.pick;

/// The picked-face row of the open Face, or None: not a Face, a Face
/// over its whole source, or a pick list that is empty. `program_z` puts a setup Z in the
/// frame of the key's other rows.
pub(crate) fn row(state: &State, setup: Option<&str>, program_z: impl Fn(f64) -> f64) -> Option<Row> {
    let params = &state.op_ui.params;
    // An empty pick list names nothing yet: no row, as for a whole source.
    if !matches!(params, OpParams::Face { .. }) || state.op_ui.src_kind != 2 || state.op_ui.geo.is_empty() {
        return None;
    }
    let src = SrcRef::Selection(state.op_ui.geo.clone());
    let value = match finish_plane(&state.world, setup, &src, params) {
        Ok(plane) => {
            let mut v = crate::height_display::value_with_unit(state, program_z(plane.face_z));
            if let Some(removal) = plane.removal {
                let u = state.units();
                v.push_str(&format!(" ({} {} under the stock top)", camcraft_app::units::len(removal, u, 2), u.suffix()));
            }
            v
        }
        Err(why) => short(&why).to_owned(),
    };
    Some(Row { rgb: RGB, name: PICKED_FACE.to_owned(), value })
}

/// The few words a key row has room for; the operation page and the
/// headless tools carry the full reason.
#[must_use]
pub(crate) fn short(why: &str) -> &'static str {
    match why {
        fp::SLOPING => "slopes - no plane",
        fp::FACES_DOWN => "faces down - no plane",
        fp::NOT_A_FACE => "not a face - no plane",
        fp::ABOVE_STOCK => "above the stock",
        fp::BELOW_STOCK => "below the stock",
        fp::OUTSIDE_STOCK => "outside the stock",
        fp::TILTED => "tilted - not proposed",
        w if w.starts_with(fp::SEVERAL_LEVELS) => "several heights",
        _ => "no plane",
    }
}

#[cfg(test)]
#[path = "heights_key_pick_tests.rs"]
pub(crate) mod tests;
