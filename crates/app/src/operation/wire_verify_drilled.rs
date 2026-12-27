//! The hold of a tabbed wire cut in a plate that was drilled before (#3183):
//! the wire laws read the stock of the setup as a full block, so the steel
//! beside a tab can be a drilled hole. A tabbed cut that the laws accept is
//! judged one more time with the holes of each earlier drilling taken out of
//! the stock. This judgement can only refuse: it never clears a finding.
//!
//! A hole is taken out at every height, at the widest section that the drill
//! made: the cone of its point for a spot, else its full diameter, rounded up.
//! A depth or a point that is not known takes the full diameter.
//!
//! Provenance: our own glue over the sim crate's wire laws; the point of a
//! drill is a cone of its stated angle (machine-tool handbooks).

use flecs_ecs::prelude::*;

use crate::geo2d::{Loop, Point2, Region};
use crate::model;
use crate::operation::OpParams;
use crate::start_hole_tie::{self as tie, DrilledHole};
use crate::verify::wire::{judge, WireFinding, WireJob, WireVerdict};

/// How much (mm) a hole is rounded up.
const SAFE: f64 = 1e-3;
/// The sides of the polygon round a hole.
const SIDES: u32 = 72;

/// The radius that a drilling takes from the plate; `None` when it reached no
/// steel.
fn footprint(h: &DrilledHole) -> Option<f64> {
    let r = h.diameter * 0.5;
    match (h.reach, h.cone) {
        (Some(reach), _) if reach <= 0.0 => None,
        (Some(reach), Some(cone)) if cone > 0.0 && reach < cone => Some(r * reach / cone + SAFE),
        _ => Some(r + SAFE),
    }
}

/// A polygon round the circle, never inside it.
fn disc(at: [f64; 2], r: f64) -> Result<Loop, String> {
    let out = r / (std::f64::consts::PI / f64::from(SIDES)).cos();
    let point = |i: u32| {
        let a = std::f64::consts::TAU * f64::from(i) / f64::from(SIDES);
        Point2::new(at[0] + out * a.cos(), at[1] + out * a.sin())
    };
    Loop::new((0..SIDES).map(point).collect()).map_err(|e| format!("a hole at X{:.3} Y{:.3} cannot be read: {e}", at[0], at[1]))
}

/// The holes that the drillings before `e` made, in the frame of its setup;
/// `None` when there are none.
///
/// # Errors
/// A drilling whose holes have no place in this setup, by name.
fn holes(world: &World, e: &Entity) -> Result<Option<Region>, String> {
    let setup = crate::program_entry::effective_setup(world, e);
    let mut discs = Vec::new();
    for (name, other) in crate::setup::operation_order(world) {
        if other == *e {
            break;
        }
        let Some(op) = model::operation_of(world, &other).filter(|o| !o.suppressed) else { continue };
        let OpParams::Drill { holes, cross, .. } = &op.params else { continue };
        let made = tie::drilled_by(world, &name, &other);
        let placed: Option<Vec<_>> = made.iter().map(|h| tie::in_setup(world, setup.as_deref(), h.at).map(|at| (at, h))).collect();
        match placed {
            Some(at) if cross.is_empty() && (!at.is_empty() || holes.is_empty()) => {
                for (at, h) in at {
                    if let Some(r) = footprint(h) {
                        discs.push(disc(at, r)?);
                    }
                }
            }
            _ => {
                return Err(format!(
                    "the hold of the tabs is not judged: the holes of {} cannot be placed in this setup (no toolpath, a tilted or a cross drilling, or the part on its side) - generate it, or suppress it",
                    model::operation_label(world, &name, &other)
                ));
            }
        }
    }
    if discs.is_empty() {
        return Ok(None);
    }
    Region::union_all(discs).map(Some).map_err(|e| format!("the drilled holes cannot be read: {e}"))
}

/// Whether `f` says that the tabs do not hold.
fn hold(f: &WireFinding) -> bool {
    matches!(
        f,
        WireFinding::TabsDoNotHold { .. } | WireFinding::HeldByCutOffSteel { .. } | WireFinding::HeldByThinSteel { .. } | WireFinding::Unreadable(_)
    )
}

/// The verdict `v` of the tabbed cut `job`, refused when its tabs do not hold
/// with the drilled holes out of the plate (module head).
///
/// # Errors
/// As [`holes`], and a section that the holes cannot be taken out of.
pub(super) fn judged(world: &World, e: &Entity, job: &WireJob<'_>, v: WireVerdict) -> Result<WireVerdict, String> {
    if job.cutoff_from.is_none() || !v.findings.is_empty() {
        return Ok(v);
    }
    let Some(out) = holes(world, e)? else { return Ok(v) };
    let mut drilled = job.clone();
    for s in &mut drilled.sections {
        if let Some(st) = s.stock.as_mut() {
            *st = st.difference(&out).map_err(|e| format!("the drilled holes cannot be taken out of the stock at Z{:.3}: {e}", s.z))?;
        }
    }
    let findings: Vec<WireFinding> = judge(&drilled).findings.into_iter().filter(hold).collect();
    Ok(if findings.is_empty() { v } else { WireVerdict { findings, held: false, ..v } })
}
