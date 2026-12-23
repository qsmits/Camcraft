//! The height planes of the view, by family (flow slice 52d): a wire cut
//! has no clearance or retract plane; its planes are the machine's upper
//! guide (when the machine file states it), the part's top and the part's
//! bottom, named so at the planes and in the Planes key alike. Every other
//! operation keeps the planes of `interact::height_planes_of` as they are.
//! The guide's plane is drawn and tagged; the view's Fit reads the
//! document's bounds, not the planes, so a guide high above the part does
//! not shrink it.
//!
//! Provenance: our own viewport law over general wire EDM practice (the
//! guides stand above and below the work, stated by the machine); no
//! vendor material.

use camcraft_app::operation::Family;

use crate::egui_app::ground_ink::light_ground;
use crate::egui_app::theme::{self, LineInks};
use crate::interact::HeightPlane;
use crate::state::State;

/// The plane names of a wire cut, top to bottom.
pub(crate) const UPPER_GUIDE: &str = "Upper guide";
pub(crate) const PART_TOP: &str = "Part top";
pub(crate) const PART_BOTTOM: &str = "Part bottom";
/// The upper guide's colour: the ink of the machine, a part of it and no
/// plane of the cut.
pub(crate) fn guide_ink() -> [f32; 3] {
    LineInks::for_ground(light_ground(theme::current().viewport)).machine
}

/// Whether the open operation is of the wire family.
pub(crate) fn wire(state: &State) -> bool {
    state.op_ui.params.kind().info().family() == Family::WireEdm
}

/// The machine's upper guide plane in the planes' frame: stated in machine
/// Z and moved by the work offset's Z, as the post and the wire verify
/// place it. `None` when the machine states none.
fn upper_guide(state: &State) -> Option<f64> {
    let setup = crate::interact::shown_setup(state);
    let (_, machine) = camcraft_app::machine::of_setup(&state.world, setup.as_deref());
    let z = machine?.edm?.upper_guide_z.filter(|z| z.is_finite())?;
    let (_, origin) = camcraft_app::posting::wcs_context(&state.world, setup.as_deref());
    Some(z + origin[2]).filter(|z| z.is_finite())
}

/// The planes of the open operation: a wire cut's own three, else the
/// planes of its kind.
pub(crate) fn height_planes(state: &State) -> Vec<HeightPlane> {
    let planes = crate::interact::height_planes_of(state);
    if !wire(state) || planes.is_empty() {
        return planes;
    }
    let mut out = Vec::with_capacity(3);
    if let Some(z) = upper_guide(state) {
        out.push(HeightPlane { z, rgb: guide_ink(), name: UPPER_GUIDE, skip_rect: false });
    }
    for p in planes {
        let name = match p.name {
            "Top" => PART_TOP,
            "Bottom" => PART_BOTTOM,
            // No clearance or retract plane on a wire cut.
            _ => continue,
        };
        out.push(HeightPlane { name, ..p });
    }
    out
}
