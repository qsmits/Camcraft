//! The numbers a NEW operation takes from its tool (flow slice 12d, ops
//! proposal E1, decisions O6, O7 and O17): the feed from the tool's cutting
//! data for the material, else the tool's own feed; the plunge feed a
//! quarter of it; the stepover half the diameter where a pocket clears, and a
//! fifth of it in a 2D Adaptive; the depth per pass one diameter where a small
//! side load is held (Adaptive, Trochoidal slot) and half a diameter where the
//! full width can cut, each at most the flute - a Contour too: it does not know
//! its side load, and in a fresh block it cuts full width; a Face keeps its own
//! start values, at most half the diameter wide; an arc lead of
//! half the diameter; a helix of a fifth of the diameter; a drill's peck of
//! one diameter.
//!
//! Nothing here runs on load: a saved operation keeps the numbers it
//! stores. A change of tool or material moves only a number that nobody
//! typed (`super::origins`).
//!
//! Provenance: our own defaults, from general machining practice (half the
//! diameter for a slotting depth and a clearing stepover; a light side load
//! with one diameter of depth for an adaptive cut); behaviour only, no vendor
//! material.

use crate::cutting_rows::row_in;
use crate::machining2d::Lead;
use crate::operation::OpParams;
use crate::operation::origins::{self, Number};
use crate::tools::{Tool, ToolKind, WorkMaterial};

/// The plunge feed as a share of the cutting feed (the 300 of 1200 that
/// every kind seeded before).
pub const PLUNGE_SHARE: f64 = 0.25;
/// Stepover where a pocket clears: a share of the diameter.
pub const CLEAR_STEPOVER: f64 = 0.5;
/// Stepover of a 2D Adaptive: a light side load for its depth, a share of the
/// diameter.
pub const ADAPTIVE_STEPOVER: f64 = 0.2;
/// Depth per pass where the full width of the tool can cut: a share of the
/// diameter.
pub const FULL_WIDTH_DEPTH: f64 = 0.5;
/// Depth per pass where the kind holds a small side load: a share of the diameter
/// (and never more than the flute).
pub const SIDE_DEPTH: f64 = 1.0;
/// The lead arc radius: a share of the diameter.
pub const LEAD_SHARE: f64 = 0.5;
/// A twist drill's peck: a share of the diameter.
pub const PECK_SHARE: f64 = 1.0;

/// What a tool proposes for one operation; `None` where the kind or the
/// tool does not take that number.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Proposal {
    pub feed: Option<f64>,
    pub plunge: Option<f64>,
    pub stepover: Option<f64>,
    pub stepdown: Option<f64>,
    pub helix: Option<f64>,
    pub lead: Option<f64>,
    pub peck: Option<f64>,
}

/// How the tool engages the material in a kind's levels.
enum Depth {
    Side,
    FullWidth,
}

/// A positive finite number, else `None`.
fn usable(v: f64) -> Option<f64> {
    (v.is_finite() && v > 0.0).then_some(v)
}

/// `v` on a 0.001 mm grid, never below the grid.
fn mm(v: f64) -> f64 {
    ((v * 1000.0).round() / 1000.0).max(0.001)
}

/// The running feed a tool proposes for `material`: of the row in force, the
/// one that gives the speed (`cutting_rows::rpm_in`), else the tool's own.
#[must_use]
pub fn proposed_feed(tool: &Tool, material: Option<WorkMaterial>) -> Option<f64> {
    row_in(tool, material).and_then(|r| usable(r.feed)).or_else(|| usable(tool.feed))
}

/// The plunge feed that belongs to the cutting feed `f`, rounded as each feed that
/// is made from another one.
pub(crate) fn plunge_of(f: f64) -> f64 {
    crate::commands::tool::clamp::whole_down(f * PLUNGE_SHARE)
}

/// The proposal of `tool` for the kind of `params`. Face is not proposed
/// here ([`seed_from_tool`] holds its start value); Drill and Thread take their feeds
/// from the tool's rating (`feed_rating`); the turning, wire and other
/// kinds without a milling feed take nothing.
#[must_use]
pub fn proposal(params: &OpParams, tool: &Tool, material: Option<WorkMaterial>) -> Proposal {
    let Some(d) = usable(tool.diameter) else { return Proposal::default() };
    let flute = usable(tool.flute_len).unwrap_or(d);
    let mut feed_kind = crate::cutting::feed_of(params).is_some();
    let (stepover, depth, helix) = match params {
        OpParams::Face { .. } => return Proposal::default(),
        OpParams::Drill { .. } | OpParams::Thread { .. } => {
            feed_kind = false;
            (false, None, false)
        }
        OpParams::Contour { .. } => (false, Some(Depth::FullWidth), true),
        OpParams::Adaptive2D { .. } => (true, Some(Depth::Side), true),
        OpParams::TrochoidalSlot { .. } => (false, Some(Depth::Side), false),
        OpParams::Pocket { .. } | OpParams::Offset2D { .. } | OpParams::Pocket3D { .. } | OpParams::Circular { .. } | OpParams::Slot { .. } => {
            (true, Some(Depth::FullWidth), true)
        }
        OpParams::RotaryOffset { .. } | OpParams::MultiAxisRough { .. } => (true, Some(Depth::FullWidth), false),
        // The tool can stand in the material at its full width.
        OpParams::Trace { .. } | OpParams::Engrave { .. } | OpParams::VCarve { .. } | OpParams::Bore { .. } => (false, Some(Depth::FullWidth), false),
        _ => (false, None, false),
    };
    let feed = if feed_kind { proposed_feed(tool, material) } else { None };
    let stepdown = depth.map(|k| match k {
        Depth::Side => mm((SIDE_DEPTH * d).min(flute)),
        Depth::FullWidth => mm((FULL_WIDTH_DEPTH * d).min(flute)),
    });
    let r = 0.5 * d;
    Proposal {
        feed,
        plunge: feed.map(plunge_of),
        stepover: stepover.then(|| mm(if matches!(params, OpParams::Adaptive2D { .. }) { ADAPTIVE_STEPOVER } else { CLEAR_STEPOVER } * d)),
        stepdown,
        // The pocket family's helix law (`seed_helix_for_tool`): 0.4 of
        // the radius on a 0.01 grid, never wider than the radius.
        helix: helix.then(|| (((0.4 * r) * 100.0).round() / 100.0).max(0.01).min(r)),
        lead: matches!(params, OpParams::Contour { .. }).then(|| mm(LEAD_SHARE * d)),
        peck: (matches!(params, OpParams::Drill { .. }) && tool.kind == ToolKind::Drill).then(|| mm(PECK_SHARE * d)),
    }
}

/// The fields of `params` that a [`Proposal`] speaks to.
pub(super) struct Fields<'a> {
    pub feed: Option<&'a mut f64>,
    pub plunge: Option<&'a mut f64>,
    pub stepover: Option<&'a mut f64>,
    pub stepdown: Option<&'a mut f64>,
    pub helix: Option<&'a mut f64>,
    pub lead: Option<&'a mut Lead>,
    pub peck: Option<&'a mut f64>,
}

pub(super) fn fields(p: &mut OpParams) -> Fields<'_> {
    let mut f = Fields { feed: None, plunge: None, stepover: None, stepdown: None, helix: None, lead: None, peck: None };
    match p {
        OpParams::Contour { feed, plunge_feed, stepdown, helix_radius, lead, .. } => {
            (f.feed, f.plunge, f.stepdown, f.helix, f.lead) = (Some(feed), Some(plunge_feed), Some(stepdown), Some(helix_radius), Some(lead));
        }
        OpParams::Pocket { feed, plunge_feed, stepover, stepdown, helix_radius, .. }
        | OpParams::Adaptive2D { feed, plunge_feed, stepover, stepdown, helix_radius, .. }
        | OpParams::Offset2D { feed, plunge_feed, stepover, stepdown, helix_radius, .. }
        | OpParams::Pocket3D { feed, plunge_feed, stepover, stepdown, helix_radius, .. }
        | OpParams::Circular { feed, plunge_feed, stepover, stepdown, helix_radius, .. }
        | OpParams::Slot { feed, plunge_feed, stepover, stepdown, helix_radius, .. } => {
            (f.feed, f.plunge, f.stepover, f.stepdown, f.helix) =
                (Some(feed), Some(plunge_feed), Some(stepover), Some(stepdown), Some(helix_radius));
        }
        OpParams::RotaryOffset { feed, plunge_feed, stepover, stepdown, .. } | OpParams::MultiAxisRough { feed, plunge_feed, stepover, stepdown, .. } => {
            (f.feed, f.plunge, f.stepover, f.stepdown) = (Some(feed), Some(plunge_feed), Some(stepover), Some(stepdown));
        }
        OpParams::TrochoidalSlot { feed, plunge_feed, stepdown, .. }
        | OpParams::Trace { feed, plunge_feed, stepdown, .. }
        | OpParams::Engrave { feed, plunge_feed, stepdown, .. }
        | OpParams::VCarve { feed, plunge_feed, stepdown, .. }
        | OpParams::Bore { feed, plunge_feed, stepdown, .. } => {
            (f.feed, f.plunge, f.stepdown) = (Some(feed), Some(plunge_feed), Some(stepdown));
        }
        OpParams::Drill { peck, .. } => f.peck = Some(peck),
        OpParams::Face { .. } | OpParams::Thread { .. } => {}
        other => (f.feed, f.plunge) = feed_and_plunge(other),
    }
    f
}

/// The cutting and plunge feeds of the other milling kinds with a cutting
/// feed ([`crate::cutting::feed_mut`]); the turning kinds feed per
/// revolution and take nothing.
fn feed_and_plunge(p: &mut OpParams) -> (Option<&mut f64>, Option<&mut f64>) {
    match p {
        OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Finish3D { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. } => (Some(feed), Some(plunge_feed)),
        _ => (None, None),
    }
}

/// Set every field of `params` that `p` proposes (a NEW operation).
fn put(params: &mut OpParams, p: &Proposal) {
    let f = fields(params);
    for (field, v) in [(f.feed, p.feed), (f.plunge, p.plunge), (f.stepover, p.stepover), (f.stepdown, p.stepdown), (f.helix, p.helix), (f.peck, p.peck)] {
        if let (Some(field), Some(v)) = (field, v) {
            *field = v;
        }
    }
    if let (Some(lead), Some(r)) = (f.lead, p.lead) {
        *lead = Lead::Arc { radius: r };
    }
}

/// Seed a NEW operation's numbers from its tool for `material`. Before
/// the cutting-data rows' own seed, so a row that states a stepdown or a
/// stepover still wins.
pub fn seed_from_tool(params: &mut OpParams, tool: &Tool, material: Option<WorkMaterial>) {
    let p = proposal(params, tool, material);
    put(params, &p);
    // The rows of a Face: 3 mm, and on a small cutter half of it.
    if let (OpParams::Face { stepover, .. }, Some(d)) = (&mut *params, usable(tool.diameter)) {
        *stepover = stepover.min(mm(CLEAR_STEPOVER * d));
    }
    // #8798: last, so that no proposal gives rows that the tip cannot clear.
    super::waterline_reach::seed_stepover_for_tool(params, tool);
}

/// The steps of `params`, from the start values or from a row of the tool, held
/// to what the tool can cut: never deeper than its flutes, never wider than the
/// cutter, and what its tip clears.
pub(super) fn fit_steps(params: &mut OpParams, tool: &Tool) {
    let flat = matches!(params, OpParams::Face { .. }).then(|| tool.face_width()).and_then(usable);
    for (n, most) in [(Number::Stepdown, usable(tool.flute_len)), (Number::Stepover, flat.or_else(|| usable(tool.diameter)))] {
        if let (Some(v), Some(most)) = (origins::number(params, n), most)
            && v > most
        {
            origins::set(params, n, most);
        }
    }
    super::waterline_reach::seed_stepover_for_tool(params, tool);
}

#[cfg(test)]
#[path = "tool_seed_tests.rs"]
mod tests;
