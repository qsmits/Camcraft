//! What a NEW operation cuts when nothing is picked (flow slice 12e, ops
//! proposal E2 and E3, decisions O1, O2, O3, O5 and O10): the part, not the
//! stock outline. A pocket kind takes the first pocket of the part that its
//! tool fits; a Slot the first slot it fits; a Circular the first round
//! pocket; a Drill the holes that fit its tool; the 3D kinds, the chamfer
//! and the deburr the whole part. A kind that needs a place and finds none
//! gets no fixed coordinates: it waits for one pick and says which
//! (`seed_part::nothing_picked`). Face keeps the stock.
//!
//! Only with exactly one part in the document: with none or several, the
//! operation keeps the source it had before this slice (the stock; a
//! Contour waits for its picks). A saved operation is never touched: this runs only
//! where an operation is created.
//!
//! Provenance: our own defaults over this repo's pocket recognition
//! (`recognize`) and hole recognition (`hole_groups`); that a CAM operation
//! proposes the features of the part is public practice, behaviour only.

use flecs_ecs::prelude::World;

use crate::drilling::{CycleChoice, DIAMETER_GROUP_TOL};
use crate::geo2d::{Loop, Point2, Region};
use crate::model;
use crate::recognize::{self, Pocket, PocketKind};
use crate::tools::{Tool, ToolKind};

use super::{detect_hole_groups, matches_tap_diameter, resolve_height, unpicked_source, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType, SrcRef};

/// How far apart (mm) two heights may stand and still be one.
const Z_TOL: f64 = 1e-6;

/// The one part of the document (a model that is not workholding), or
/// `None` with none or several.
fn the_part(world: &World) -> Option<String> {
    let mut parts = model::model_entities(world).into_iter().filter(|(_, e)| crate::setup_align::is_part(world, e));
    let (name, _) = parts.next()?;
    parts.next().is_none().then_some(name)
}

/// A usable tool diameter.
fn diameter(tool: Option<&Tool>) -> Option<f64> {
    tool.map(|t| t.diameter).filter(|d| d.is_finite() && *d > 0.0)
}

/// The source a NEW operation of `params`' kind proposes in `setup`, with
/// `params` brought to it (the picked floor's heights, the slot's ends,
/// the holes). Every kind not named below keeps [`unpicked_source`]: the
/// stock, or (a pocket, slot or circle the part does not offer) the one
/// pick it waits for.
pub fn propose_source(world: &World, setup: Option<&str>, tool: Option<&Tool>, params: &mut OpParams) -> SrcRef {
    let kind = params.kind();
    let unpicked = unpicked_source(kind);
    // With no part (or several) the stock is all there is to cut: the
    // source of every kind before this slice (a Contour waits, slice 12).
    let before = if kind == OpType::Contour { unpicked.clone() } else { SrcRef::Stock };
    if kind == OpType::Face {
        return SrcRef::Stock;
    }
    let Some(part) = the_part(world) else { return before };
    let d = diameter(tool);
    let src = match kind {
        OpType::Pocket | OpType::Adaptive2D | OpType::Offset2D | OpType::Circular | OpType::Slot => {
            d.and_then(|d| from_pocket(world, setup, &part, d, params))
        }
        OpType::Drill => tool.and_then(|t| from_holes(world, setup, &part, t, params)),
        OpType::Pocket3D => {
            stock_top(world, setup, params);
            Some(SrcRef::Entity(part))
        }
        OpType::Finish3D | OpType::Chamfer2D | OpType::Deburr => Some(SrcRef::Entity(part)),
        _ => None,
    };
    src.unwrap_or(unpicked)
}

/// The tool a NEW operation of kind `kind` (an index into `KindInfo::ALL`)
/// proposes among the `fitting` tools, newest last: the newest one for which
/// the part offers the kind its geometry ([`propose_source`] finds a pocket,
/// a slot, a round pocket or holes that fit it), else the newest one. So a
/// new Pocket takes the end mill that fits the part's pocket, not a wider
/// surfacing cutter added later, and a new Drill the drill of the holes.
#[must_use]
pub fn proposed_tool(world: &World, setup: Option<&str>, kind: usize, fitting: &[String]) -> Option<String> {
    let base = super::seed_params(kind);
    let unpicked = unpicked_source(base.kind());
    let offers = |name: &&String| {
        let Some(tool) = model::find_by_name(world, name).and_then(|e| model::tool_of(world, &e)) else { return false };
        let mut params = base.clone();
        super::seed_for_tool(world, &mut params, &tool);
        let src = propose_source(world, setup, Some(&tool), &mut params);
        src != unpicked && src != SrcRef::Stock
    };
    fitting.iter().rev().find(offers).or_else(|| fitting.last()).cloned()
}

/// The bounding box sides of a ring.
fn sides(ring: &[Point2]) -> (f64, f64) {
    let (mut lo, mut hi) = ((f64::INFINITY, f64::INFINITY), (f64::NEG_INFINITY, f64::NEG_INFINITY));
    for p in ring {
        lo = (lo.0.min(p.x), lo.1.min(p.y));
        hi = (hi.0.max(p.x), hi.1.max(p.y));
    }
    (hi.0 - lo.0, hi.1 - lo.1)
}

/// The radius of a round pocket's floor ring, `None` for any other ring.
fn round(world: &World, p: &Pocket) -> Option<f64> {
    let ring = Loop::new(p.boundary.clone()).ok()?;
    let region = Region::new(vec![ring]).ok()?;
    let (c, r) = super::circle_of_region(&region, crate::units::of(world)).ok()?;
    // The fit reads the vertices only, and the four corners of a rectangle
    // stand on one circle too: every chord's middle must stand on it as well
    // (a tessellated arc's chord sags inside it by far less than 1 % of r).
    let n = p.boundary.len();
    let on = |a: Point2, b: Point2| {
        let m = Point2::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y));
        ((m.x - c.x).hypot(m.y - c.y) - r).abs() <= super::CIRCLE_FIT_TOL + 0.01 * r
    };
    let chords_on = (0..n).all(|i| on(p.boundary[i], p.boundary[(i + 1) % n]));
    (n >= 8 && chords_on && r.is_finite() && r > 0.0).then_some(r)
}

/// Does the tool of diameter `d` fit `p` for the kind of `params`?
fn fits(world: &World, p: &Pocket, d: f64, params: &OpParams) -> bool {
    match params {
        OpParams::Slot { .. } => p.slot.is_some_and(|s| s.width + Z_TOL >= d) && recognize::op_kind_of(p) == OpType::Slot,
        OpParams::Circular { .. } => p.kind == PocketKind::Closed && round(world, p).is_some_and(|r| 2.0 * r > d),
        _ => {
            let (w, h) = sides(&p.boundary);
            recognize::op_kind_of(p) == OpType::Pocket && w.min(h) > d
        }
    }
}

/// The first pocket (deepest first, `recognize::pockets_of`) of `part` that
/// the tool fits, as the source of `params`.
fn from_pocket(world: &World, setup: Option<&str>, part: &str, d: f64, params: &mut OpParams) -> Option<SrcRef> {
    let pockets = recognize::pockets_of(world, part).ok()?;
    let p = pockets.iter().find(|p| fits(world, p, d, params))?;
    if p.depth.is_finite() && p.depth > 0.0 {
        if let OpParams::Slot { .. } = params {
            let (src, slot) = recognize::operation_for(p, params).ok()?;
            *params = slot;
            return Some(src);
        }
        let floor = Height::of(HeightReference::BottomOfSelection, 0.0);
        let top = Height::of(HeightReference::BottomOfSelection, p.depth);
        match params {
            OpParams::Pocket { top_z, bottom_z, .. }
            | OpParams::Adaptive2D { top_z, bottom_z, .. }
            | OpParams::Offset2D { top_z, bottom_z, .. }
            | OpParams::Circular { top_z, bottom_z, .. } => {
                (*top_z, *bottom_z) = (top, floor);
            }
            _ => return None,
        }
        stock_top(world, setup, params);
        return Some(SrcRef::Selection(vec![GeoSel { entity: p.model.clone(), feature: FeatureSel::Face(p.floor) }]));
    }
    None
}

/// O10: the top of a cut is the stock that stands there. Where the stock
/// top stands over the top of `params`, the top becomes the stock top, so
/// the skin above is cut in the same steps; else nothing moves.
fn stock_top(world: &World, setup: Option<&str>, params: &mut OpParams) {
    let stock = Height::of(HeightReference::TopOfStock, 0.0);
    let Some(stock_z) = resolve_height(world, setup, None, stock) else { return };
    let (OpParams::Pocket { top_z, .. }
    | OpParams::Adaptive2D { top_z, .. }
    | OpParams::Offset2D { top_z, .. }
    | OpParams::Circular { top_z, .. }
    | OpParams::Pocket3D { top_z, .. }) = params
    else {
        return;
    };
    // A top read from a selection resolves only with that selection: the
    // model top stands for it here, the highest a pocket of the part reaches.
    let model = resolve_height(world, setup, None, Height::of(HeightReference::TopOfModel, 0.0));
    let now = if top_z.reference.is_selection() { model } else { resolve_height(world, setup, None, *top_z) };
    if now.is_some_and(|z| stock_z > z + Z_TOL) && model.is_some_and(|m| stock_z > m + Z_TOL) {
        *top_z = stock;
    }
}

/// Does the hole group of diameter `hole` fit `tool`?
fn hole_fits(tool: &Tool, hole: f64) -> bool {
    match tool.kind {
        ToolKind::Drill | ToolKind::Reamer => (tool.diameter - hole).abs() <= DIAMETER_GROUP_TOL,
        ToolKind::Tap => matches_tap_diameter(hole, tool.diameter - tool.pitch) || matches_tap_diameter(hole, tool.diameter),
        ToolKind::SpotDrill | ToolKind::CenterDrill => true,
        _ => false,
    }
}

/// The holes of `part` that fit `tool`, as a Drill's holes; `None` when
/// none fits (the Drill then keeps its source and names that no hole was
/// found).
fn from_holes(world: &World, setup: Option<&str>, part: &str, tool: &Tool, params: &mut OpParams) -> Option<SrcRef> {
    let src = SrcRef::Entity(part.to_owned());
    let groups = detect_hole_groups(world, setup, &src).ok()?;
    let taken: Vec<_> = groups.into_iter().filter(|g| hole_fits(tool, g.diameter)).flat_map(|g| g.holes).collect();
    if taken.is_empty() {
        return None;
    }
    let OpParams::Drill { holes, cycle, .. } = params else { return None };
    *holes = taken;
    if tool.kind == ToolKind::Tap {
        *cycle = CycleChoice::Tap;
    }
    Some(src)
}

