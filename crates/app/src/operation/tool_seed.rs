//! The numbers a NEW operation takes from its tool (flow slice 12d, ops
//! proposal E1, decisions O6, O7 and O17): the feed from the tool's cutting
//! data for the material, else the tool's own feed; the plunge feed a
//! quarter of it; the stepover half the diameter where a pocket clears; the
//! depth per pass one diameter (at most the flute) where the side of the
//! tool cuts and half a diameter where its full width cuts; an arc lead of
//! half the diameter; a helix of a fifth of the diameter; a drill's peck of
//! one diameter.
//!
//! Nothing here runs on load: a saved operation keeps the numbers it
//! stores. A tool change ([`follow_tool`]) moves a number only while it
//! still is the proposal of the old tool, so a typed number stays.
//!
//! Provenance: our own defaults, from general machining practice (half the
//! diameter for a slotting depth and a clearing stepover, one diameter for
//! a side cut); behaviour only, no vendor material.

use crate::cutting_rows::row_in;
use crate::machining2d::Lead;
use crate::operation::OpParams;
use crate::tools::{Tool, ToolKind, WorkMaterial};

/// The plunge feed as a share of the cutting feed (the 300 of 1200 that
/// every kind seeded before).
pub const PLUNGE_SHARE: f64 = 0.25;
/// Stepover where a pocket clears: a share of the diameter.
pub const CLEAR_STEPOVER: f64 = 0.5;
/// Depth per pass where the full width of the tool cuts: a share of the
/// diameter.
pub const FULL_WIDTH_DEPTH: f64 = 0.5;
/// Depth per pass where the side of the tool cuts: a share of the diameter
/// (and never more than the flute).
pub const SIDE_DEPTH: f64 = 1.0;
/// The lead arc radius: a share of the diameter.
pub const LEAD_SHARE: f64 = 0.5;
/// A twist drill's peck: a share of the diameter.
pub const PECK_SHARE: f64 = 1.0;

/// Depth per level of a 3D Finish Waterline with a flat or bull-nose end mill
/// (provisional, 23 Dec): a share of the diameter. A ball-nose keeps "Auto":
/// it spaces its levels by the cusp height.
pub const FINISH_STEP: f64 = 0.05;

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

/// The running feed a tool proposes for `material`: the row that names
/// the material, else the tool's own feed.
#[must_use]
pub fn proposed_feed(tool: &Tool, material: Option<WorkMaterial>) -> Option<f64> {
    let named = row_in(tool, material).filter(|r| r.material.is_some()).and_then(|r| usable(r.feed));
    named.or_else(|| usable(tool.feed))
}

/// The proposal of `tool` for the kind of `params`. Face is not proposed
/// here (its own seed, flow slice 12c); Drill and Thread take their feeds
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
        OpParams::Contour { .. } => (false, Some(Depth::Side), true),
        OpParams::Adaptive2D { .. } => (true, Some(Depth::Side), true),
        OpParams::TrochoidalSlot { .. } => (false, Some(Depth::Side), false),
        OpParams::Pocket { .. } | OpParams::Offset2D { .. } | OpParams::Pocket3D { .. } | OpParams::Circular { .. } | OpParams::Slot { .. } => {
            (true, Some(Depth::FullWidth), true)
        }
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
        plunge: feed.map(|f| (f * PLUNGE_SHARE).round().max(1.0)),
        stepover: stepover.then(|| mm(CLEAR_STEPOVER * d)),
        stepdown,
        // The pocket family's helix law (`seed_helix_for_tool`): 0.4 of
        // the radius on a 0.01 grid, never wider than the radius.
        helix: helix.then(|| (((0.4 * r) * 100.0).round() / 100.0).max(0.01).min(r)),
        lead: matches!(params, OpParams::Contour { .. }).then(|| mm(LEAD_SHARE * d)),
        peck: (matches!(params, OpParams::Drill { .. }) && tool.kind == ToolKind::Drill).then(|| mm(PECK_SHARE * d)),
    }
}

/// The stepdown of a new 3D Finish Waterline with `tool`: [`FINISH_STEP`] of
/// the diameter where the level is cut by an edge that leaves a step, `None`
/// ("Auto") for each other tool.
#[must_use]
pub fn finish_stepdown(tool: &Tool) -> Option<f64> {
    super::finish3d_tool::is_shaped(tool.kind).then(|| usable(tool.diameter)).flatten().map(|d| mm(FINISH_STEP * d))
}

/// The stepdown field of a 3D Finish Waterline, the one pattern that reads it.
fn waterline_step(params: &mut OpParams) -> Option<&mut Option<f64>> {
    match params {
        OpParams::Finish3D { pattern: crate::finishing3d::FinishPattern::Waterline, stepdown, .. } => Some(stepdown),
        _ => None,
    }
}

/// The fields of `params` that a [`Proposal`] speaks to.
struct Fields<'a> {
    feed: Option<&'a mut f64>,
    plunge: Option<&'a mut f64>,
    stepover: Option<&'a mut f64>,
    stepdown: Option<&'a mut f64>,
    helix: Option<&'a mut f64>,
    lead: Option<&'a mut Lead>,
    peck: Option<&'a mut f64>,
}

fn fields(p: &mut OpParams) -> Fields<'_> {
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
        OpParams::TrochoidalSlot { feed, plunge_feed, stepdown, .. } => {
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
        OpParams::VCarve { feed, plunge_feed, .. }
        | OpParams::Engrave { feed, plunge_feed, .. }
        | OpParams::Chamfer2D { feed, plunge_feed, .. }
        | OpParams::Trace { feed, plunge_feed, .. }
        | OpParams::Finish3D { feed, plunge_feed, .. }
        | OpParams::Deburr { feed, plunge_feed, .. }
        | OpParams::MultiAxisDeburr { feed, plunge_feed, .. }
        | OpParams::Contour5D { feed, plunge_feed, .. }
        | OpParams::Parallel5D { feed, plunge_feed, .. }
        | OpParams::Swarf { feed, plunge_feed, .. }
        | OpParams::AdvancedSwarf { feed, plunge_feed, .. }
        | OpParams::RotaryContour { feed, plunge_feed, .. }
        | OpParams::RotaryParallel { feed, plunge_feed, .. }
        | OpParams::RotaryOffset { feed, plunge_feed, .. }
        | OpParams::MultiAxisRough { feed, plunge_feed, .. }
        | OpParams::Flow5D { feed, plunge_feed, .. }
        | OpParams::MultiAxisContour { feed, plunge_feed, .. }
        | OpParams::RotaryFlow { feed, plunge_feed, .. }
        | OpParams::RotaryGuided { feed, plunge_feed, .. }
        | OpParams::Bore { feed, plunge_feed, .. } => (Some(feed), Some(plunge_feed)),
        _ => (None, None),
    }
}

/// The lead length of a lead shape, `None` for no lead.
fn lead_size(l: &Lead) -> Option<f64> {
    match *l {
        Lead::None => None,
        Lead::Linear { length } | Lead::Perpendicular { length } => Some(length),
        Lead::Arc { radius } | Lead::Tangential { radius } => Some(radius),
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
    if let Some(step) = waterline_step(params) {
        *step = finish_stepdown(tool);
    }
}

/// A material stated after the operation exists (the reader of the joined
/// trial, 23 Dec): a plunge feed that still is the tool's proposal for the
/// earlier material becomes its proposal for the new one, as an operation
/// made under the new material starts; a typed one stays. `true` when it
/// moved.
pub(crate) fn plunge_follows_material(params: &mut OpParams, tool: &Tool, prev: Option<WorkMaterial>, material: Option<WorkMaterial>) -> bool {
    let (was, now) = (proposal(params, tool, prev).plunge, proposal(params, tool, material).plunge);
    let f = fields(params);
    if let (Some(field), Some(now)) = (f.plunge, now)
        && is(*field, was)
        && *field != now
    {
        *field = now;
        return true;
    }
    false
}

/// Is `v` the proposed number `want` (to the grid)?
fn is(v: f64, want: Option<f64>) -> bool {
    want.is_some_and(|w| (v - w).abs() <= 1e-6)
}

/// `tool` takes the place of `old` (O7): each number that still is what
/// `old` proposed becomes what `tool` proposes; a typed number stays.
/// `true` when anything moved.
pub fn follow_tool(params: &mut OpParams, old: &Tool, tool: &Tool, material: Option<WorkMaterial>) -> bool {
    let was = proposal(params, old, material);
    let now = proposal(params, tool, material);
    let f = fields(params);
    let mut moved = false;
    let pairs = [
        (f.feed, was.feed, now.feed),
        (f.plunge, was.plunge, now.plunge),
        (f.stepover, was.stepover, now.stepover),
        (f.stepdown, was.stepdown, now.stepdown),
        (f.helix, was.helix, now.helix),
        (f.peck, was.peck, now.peck),
    ];
    for (field, before, after) in pairs {
        if let (Some(field), Some(after)) = (field, after)
            && is(*field, before)
            && *field != after
        {
            *field = after;
            moved = true;
        }
    }
    if let (Some(lead), Some(after)) = (f.lead, now.lead)
        && matches!(lead, Lead::Arc { .. })
        && lead_size(lead).is_some_and(|v| is(v, was.lead))
        && *lead != (Lead::Arc { radius: after })
    {
        *lead = Lead::Arc { radius: after };
        moved = true;
    }
    moved |= super::face_step::stepover_follows(params, old, tool);
    moved |= super::face_step::follow(params, (old, material), (tool, material));
    let (was, now) = (finish_stepdown(old), finish_stepdown(tool));
    if let Some(step) = waterline_step(params)
        && *step != now
        && step.map_or(was.is_none(), |v| is(v, was))
    {
        *step = now;
        moved = true;
    }
    moved
}

#[cfg(test)]
#[path = "tool_seed_tests.rs"]
mod tests;
