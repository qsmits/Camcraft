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

use crate::interact::HeightPlane;
use crate::state::State;

use super::Row;

/// The card's title for the wire family; the frame follows it.
pub(crate) const PLANES_TITLE: &str = "Planes";
/// The row names, top to bottom: the planes' own names (`wire_planes`).
#[cfg(test)]
pub(crate) use crate::wire_planes::{PART_BOTTOM, PART_TOP, UPPER_GUIDE};

/// Whether the open operation is of the wire family.
pub(crate) fn wire(state: &State) -> bool {
    state.op_ui.params.kind().info().family() == Family::WireEdm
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

/// The rows: the planes of a wire cut as the view draws them (Upper guide
/// when the machine states it, Part top, Part bottom); `value` writes a Z
/// in the card's frame.
pub(super) fn rows(state: &State, setup: Option<&str>, planes: &[HeightPlane], value: &dyn Fn(f64) -> String) -> Vec<Row> {
    let value = |z: f64| value(wire_z(&state.world, setup, z).unwrap_or(z));
    planes.iter().map(|p| Row { rgb: p.rgb, name: p.name.to_owned(), value: value(p.z) }).collect()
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
