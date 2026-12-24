//! The words of a carried-stock hold on a fixture that was judged by the box
//! round it, because its mesh has a known error (#8305): why, and what helps. No
//! verdict is made here.
//! Provenance: our own words over `model_fidelity`.

use std::collections::BTreeSet;

use flecs_ecs::prelude::{Entity, World};

use super::problems;
use crate::model_fidelity::{self, is_unknown};
use crate::schema::CoarseCause;
use crate::stock_sim::{SCAN_WORK_BUDGET, ScanWork};
use crate::{model, setup};

/// A hold on a fixture that was judged by the box round it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoxHold {
    pub fixture: String,
    pub text: String,
    /// The file can be imported again with a finer mesh.
    pub finer: bool,
}

/// The largest known mesh error, mm, before an uncut stock gets a warning.
pub const KNOWN_ERROR: f64 = 0.1;

/// The known error of fixture `e` when the box round it is judged for it.
fn judged_by_box(world: &World, e: &Entity) -> Option<f64> {
    model_fidelity::chord_of(world, e).filter(|c| !is_unknown(*c))
}

/// Can a larger facet budget make the mesh of `e` finer?
fn finer(world: &World, e: &Entity) -> bool {
    model_fidelity::cause_of(world, e) == CoarseCause::General && !model_fidelity::file_tolerance_of(world, e)
}

/// What the hold on fixture `e` says besides; empty when its own mesh judged it.
pub(super) fn of(world: &World, e: &Entity) -> String {
    let Some(chord) = judged_by_box(world, e) else { return String::new() };
    let way = if finer(world, e) {
        "open the fixture, raise the STEP facet budget under Import detail, and import the file again; or export it finer from CAD"
    } else {
        "export it from CAD with a finer tolerance, or as an STL, and import it again"
    };
    format!(
        ". Its mesh is known to {chord:.3} mm only, so the whole box round the fixture was judged, with the room between its jaws. \
         If it stands right: {way}"
    )
}

/// The holds on fixtures with a known mesh error. A document without such a
/// fixture costs nothing.
#[must_use]
pub fn box_holds(world: &World) -> Vec<BoxHold> {
    let coarse = |n: &str| model::find_by_name(world, n).filter(|e| judged_by_box(world, e).is_some());
    let names = setup::names(world);
    let tagged: BTreeSet<String> = names.iter().flat_map(|s| crate::fixture::tagged(world, Some(s))).map(|(n, _)| n).collect();
    if !tagged.iter().any(|n| coarse(n).is_some()) {
        return Vec::new();
    }
    let all = problems(world, ScanWork::new(SCAN_WORK_BUDGET));
    all.into_iter().filter_map(|(fixture, text)| coarse(&fixture).map(|e| BoxHold { finer: finer(world, &e), fixture, text })).collect()
}
