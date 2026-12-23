//! The Planes key of a wire cut (flow slice 52c, frame 24 of flow v2): for
//! an operation of the wire family the heights key card lists the planes
//! the wire is programmed in - the machine's upper guide (only when the
//! machine file states it), the part's top and the part's bottom - each in
//! the work offset's Z, under the title "PLANES · G54". A wire cut has no
//! clearance or retract plane.
//!
//! View state only: it reads the draft planes of `interact::height_planes`
//! and the machine file, and writes nothing.
//!
//! Provenance: our own viewport legend over general wire EDM practice (the
//! guides stand above and below the work, stated by the machine); no
//! vendor material.

use camcraft_app::operation::Family;
use camcraft_app::{model, posting, setup, setup_align, setup_wcs_flip};
use camcraft_app::world::World;

use crate::egui_app::ground_ink::light_ground;
use crate::egui_app::theme::{self, LineInks};
use crate::interact::HeightPlane;
use crate::state::State;

use super::Row;

/// The card's title for the wire family; the frame follows it.
pub(crate) const PLANES_TITLE: &str = "Planes";
/// The row names, top to bottom.
pub(crate) const UPPER_GUIDE: &str = "Upper guide";
pub(crate) const PART_TOP: &str = "Part top";
pub(crate) const PART_BOTTOM: &str = "Part bottom";

/// The upper guide's sample: the ink of the machine, a part of it and no
/// plane of the cut.
fn guide_ink() -> [f32; 3] {
    LineInks::for_ground(light_ground(theme::current().viewport)).machine
}

/// Whether the open operation is of the wire family.
pub(crate) fn wire(state: &State) -> bool {
    state.op_ui.params.kind().info().family() == Family::WireEdm
}

/// The machine's upper guide plane, in the frame of the planes: stated in
/// machine Z and moved by the work offset's Z, as the post and the wire
/// verify place it. `None` when the machine states none.
fn upper_guide(state: &State, setup: Option<&str>) -> Option<f64> {
    let (_, machine) = camcraft_app::machine::of_setup(&state.world, setup);
    let z = machine?.edm?.upper_guide_z.filter(|z| z.is_finite())?;
    let (_, origin) = camcraft_app::posting::wcs_context(&state.world, setup);
    Some(z + origin[2]).filter(|z| z.is_finite())
}

/// The program Z of the world Z `z` on a wire cut: less the work offset's Z,
/// as the wire post writes it, where the work offset stands upright and
/// unflipped; `None` elsewhere (the card then says world Z). The milling
/// conversion (`heights_row::program_z`) claims no frame on a wire machine.
fn wire_z(world: &World, at: Option<&str>, z: f64) -> Option<f64> {
    let upright = setup::wcs_entity(world, at).and_then(|e| model::transform_of(world, &e)).is_none_or(|t| setup_align::is_identity_rot(t.rot));
    let flipped = setup_wcs_flip::of_setup(world, at)[2];
    let z = z - posting::wcs_context(world, at).1[2];
    (upright && !flipped && z.is_finite()).then_some(z)
}

/// The frame of the card's values: the work offset ("G54") where it may be
/// claimed, else "world Z".
pub(crate) fn frame(state: &State, at: Option<&str>) -> String {
    match wire_z(&state.world, at, 0.0) {
        Some(_) => super::super::heights_row::zero_name(&state.world, at),
        None => "world Z".to_owned(),
    }
}

/// The rows: Upper guide (when the machine states it), Part top, Part
/// bottom; `value` writes a Z in the card's frame.
pub(super) fn rows(state: &State, setup: Option<&str>, planes: &[HeightPlane], value: &dyn Fn(f64) -> String) -> Vec<Row> {
    let value = |z: f64| value(wire_z(&state.world, setup, z).unwrap_or(z));
    let mut rows = Vec::with_capacity(3);
    if planes.is_empty() {
        return rows;
    }
    if let Some(z) = upper_guide(state, setup) {
        rows.push(Row { rgb: guide_ink(), name: UPPER_GUIDE.to_owned(), value: value(z) });
    }
    for (plane, name) in [("Top", PART_TOP), ("Bottom", PART_BOTTOM)] {
        if let Some(p) = planes.iter().find(|p| p.name == plane) {
            rows.push(Row { rgb: p.rgb, name: name.to_owned(), value: value(p.z) });
        }
    }
    rows
}

/// The title as painted: "PLANES · G54".
#[must_use]
pub(crate) fn title(frame: Option<&str>) -> String {
    match frame {
        Some(frame) => format!("{PLANES_TITLE} \u{b7} {frame}"),
        None => PLANES_TITLE.to_owned(),
    }
    .to_uppercase()
}

#[cfg(test)]
#[path = "planes_key_tests.rs"]
mod tests;
