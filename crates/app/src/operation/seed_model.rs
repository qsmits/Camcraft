//! What a NEW operation cuts when nothing is picked (flow slice 12e, ops
//! proposal E2 and E3, decisions O1, O2, O3, O5 and O10): the part, not the
//! stock outline. A pocket kind takes the first pocket of the part that its
//! tool fits; a Slot the first slot it fits; a Circular the first round
//! pocket; a Drill one remaining diameter; the 3D kinds, the chamfer
//! and the deburr the whole part; a Contour the outside outline (O4,
//! `seed_contour`). A kind that needs a place and finds none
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

use crate::geo2d::{Loop, Point2, Region};
use crate::model;
use crate::recognize::{self, Pocket, PocketKind};
use crate::tools::Tool;

use super::{hole_proposal::Sizes, resolve_height, unpicked_source, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType, SrcRef};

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
    let src = source_for_new(world, setup, tool, params);
    if super::hole_proposal::list(params).is_some() {
        super::hole_proposal::propose(world, setup, &src, tool, params, false);
    }
    src
}

/// Resolve the source before the command applies any explicit fields.
/// The command proposes holes after the patch (including external Thread).
pub fn source_for_new(world: &World, setup: Option<&str>, tool: Option<&Tool>, params: &mut OpParams) -> SrcRef {
    let kind = params.kind();
    let unpicked = unpicked_source(kind);
    // With no part (or several) the stock is all there is to cut: the
    // source of every kind before this slice (a Contour waits, slice 12).
    let before = if kind == OpType::Contour { unpicked.clone() } else { SrcRef::Stock };
    if kind == OpType::Face {
        return SrcRef::Stock;
    }
    // #8332: a lathe Drill keeps the stock. Only turning kinds take the
    // lone part there. Milling drills still propose the part's holes.
    if kind.info().section == super::Section::Turning
        || (kind == OpType::Drill && crate::part_in_spindle::work_kind(world, setup) == crate::machine::Kind::Lathe)
    {
        return super::seed_source(world, kind);
    }
    let Some(part) = the_part(world) else { return before };
    let d = diameter(tool);
    let src = match kind {
        OpType::Pocket | OpType::Adaptive2D | OpType::Offset2D | OpType::Circular | OpType::Slot => {
            d.and_then(|d| from_pocket(world, setup, &part, d, params))
        }
        // The holes are in the part, not in its stock: Detect holes reads it.
        // Auto runs a mounted tap as a tap and follows a later tool change.
        OpType::Drill | OpType::Bore | OpType::Thread => Some(SrcRef::Entity(part)),
        OpType::Pocket3D => {
            stock_top(world, setup, params);
            Some(SrcRef::Entity(part))
        }
        OpType::Finish3D | OpType::Chamfer2D | OpType::Deburr => Some(SrcRef::Entity(part)),
        OpType::Contour => super::seed_contour::from_outline(world, &part)
            .inspect(|_| stock_top(world, setup, params))
            .or(Some(SrcRef::Entity(part))),
        _ => Some(SrcRef::Stock),
    };
    src.unwrap_or(unpicked)
}

/// Owner test 22 Dec (6): a new Drill's, Bore's or Thread's R plane (the
/// `top_z` where each feed opens) stands over the stock that stands there
/// (an earlier whole-top Face's plane, else the stock top). Called by
/// `seed_for_part`, so the window's New and MCP `add_operation` agree. The
/// pocket kinds and the Slot take the same plane as their top in
/// `from_pocket` (O10), a Contour on its outline pick in `propose_source`.
/// A Contour on a whole model keeps its top: its generator slices the model
/// at Top, and a Top over the model has no section ("no material at z").
/// A Chamfer keeps its top: it is the edge the cone rides, not a start.
pub(super) fn standing_top(world: &World, setup: Option<&str>, params: &mut OpParams) {
    if matches!(params.kind(), OpType::Drill | OpType::Bore | OpType::Thread) {
        r_plane(world, setup, params);
    }
}

/// Owner test 22 Dec (6): a new Drill's R plane (its `top_z`) stands the
/// usual clearance over the stock that stands at the holes: the plane an
/// earlier whole-top Face of the setup leaves, else the stock top - never
/// under the model top. Before, it stood over the model top whatever stock
/// stood there: in the air after a Face, or under a stock that stands
/// higher than the clearance.
fn r_plane(world: &World, setup: Option<&str>, params: &mut OpParams) {
    let (OpParams::Drill { top_z, .. } | OpParams::Bore { top_z, .. } | OpParams::Thread { top_z, .. }) = params else { return };
    let z = |r| resolve_height(world, setup, None, Height::of(r, 0.0));
    let (Some(model), Some(stock)) = (z(HeightReference::TopOfModel), z(HeightReference::TopOfStock)) else { return };
    let standing = faced_z(world, setup).filter(|&f| f < stock - Z_TOL).unwrap_or(stock).max(model);
    *top_z = Height::of(HeightReference::TopOfModel, standing - model + crate::drilling::DEFAULT_R_CLEARANCE);
}

/// The tool a NEW operation of kind `kind` (an index into `KindInfo::ALL`)
/// proposes among the `fitting` tools, newest last: the newest one for which
/// the part offers the kind its geometry ([`propose_source`] finds a pocket,
/// a slot, a round pocket or holes that fit it), else the newest one. So a
/// new Pocket takes the end mill that fits the part's pocket, not a wider
/// surfacing cutter added later, and a new Drill the drill of the holes.
#[must_use]
pub fn proposed_tool(world: &World, setup: Option<&str>, kind: usize, fitting: &[String]) -> Option<String> {
    let mut base = super::seed_params(kind);
    if base.kind() == OpType::Drill {
        let src = source_for_new(world, setup, None, &mut base);
        return super::hole_proposal::drill_for(world, setup, &src, &base, fitting)
            .or_else(|| super::hole_proposal::thread_tool(world, setup, &src, &base, fitting))
            .or_else(|| fitting.last().cloned());
    }
    if matches!(base.kind(), OpType::Bore | OpType::Thread) {
        return fitting.last().cloned();
    }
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
            stock_top(world, setup, params);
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

/// The lowest plane a whole-stock Face of `setup` leaves (its Cut Z plus
/// its floor allowance), `None` with no such Face. A suppressed Face, a
/// Face with a pick or an area control, a tilted Face, and a height that
/// does not resolve without a pick are not read: the stock top then stands
/// for it (a cut that starts in the air, never one that starts under the
/// material).
fn faced_z(world: &World, setup: Option<&str>) -> Option<f64> {
    faced_plane(world, setup, None)
}

/// [`faced_z`] over the operations that come before operation `before`
/// (all of them with `None`): the plane the stock stands at when `before`
/// starts (owner test 22 Dec, 7: the view draws the stock so).
#[must_use]
pub fn faced_plane(world: &World, setup: Option<&str>, before: Option<&str>) -> Option<f64> {
    let here = crate::setup::effective(world, setup);
    crate::setup::operation_order(world)
        .iter()
        .take_while(|(name, _)| before != Some(name.as_str()))
        .filter_map(|(_, e)| model::operation_of(world, e))
        .filter(|op| !op.suppressed && op.src == SrcRef::Stock && op.area == Default::default())
        .filter(|op| crate::setup::effective(world, op.setup.as_deref()) == here)
        .filter_map(|op| match &op.params {
            OpParams::Face { cut_z, floor_stock, tilt: None, .. } => {
                resolve_height(world, setup, None, *cut_z).map(|z| z + floor_stock).filter(|z| z.is_finite())
            }
            _ => None,
        })
        .reduce(f64::min)
}

/// O10: the top of a cut is the stock that stands there when it starts:
/// the stock top, or, where a whole-stock Face of the same setup comes
/// first, the plane that Face leaves (#7910 walk: Face1 to Z20, so a new
/// Pocket starts at Z20, not at the Z22 stock top). Where that stands over
/// the top of `params`, the top becomes it, so the skin above is cut in the
/// same steps; else nothing moves.
fn stock_top(world: &World, setup: Option<&str>, params: &mut OpParams) {
    let top_of_stock = Height::of(HeightReference::TopOfStock, 0.0);
    let Some(raw_stock_z) = resolve_height(world, setup, None, top_of_stock) else { return };
    let faced = faced_z(world, setup).filter(|&f| f < raw_stock_z - Z_TOL);
    let stock_z = faced.unwrap_or(raw_stock_z);
    let (OpParams::Pocket { top_z, .. }
    | OpParams::Adaptive2D { top_z, .. }
    | OpParams::Offset2D { top_z, .. }
    | OpParams::Circular { top_z, .. }
    | OpParams::Slot { top_z, .. }
    | OpParams::Contour { top_z, .. }
    | OpParams::Pocket3D { top_z, .. }) = params
    else {
        return;
    };
    // A top read from a selection resolves only with that selection: the
    // model top stands for it here, the highest a pocket of the part reaches.
    let model = resolve_height(world, setup, None, Height::of(HeightReference::TopOfModel, 0.0));
    let now = if top_z.reference.is_selection() { model } else { resolve_height(world, setup, None, *top_z) };
    let Some(m) = model else { return };
    if now.is_some_and(|z| stock_z > z + Z_TOL) && stock_z > m + Z_TOL {
        // The faced plane is read off the model top, the reference a Face
        // cuts to; the stock top keeps its own reference.
        *top_z = if faced.is_some() { Height::of(HeightReference::TopOfModel, stock_z - m) } else { top_of_stock };
    }
}

/// Walk 4 (c): which tools of the job fit a hole of the part, or which
/// drill sizes would, so the user knows what to choose.
fn fitting_words(world: &World, groups: &Sizes) -> String {
    let fit: Vec<String> = model::named_entities(world)
        .into_iter()
        .filter_map(|(n, e)| model::tool_of(world, &e).map(|t| (n, t)))
        .filter(|(_, t)| groups.any_drill_cycle(t))
        .map(|(n, _)| n)
        .collect();
    if fit.is_empty() {
        let sizes: Vec<String> = groups.rows.iter().map(|g| format!("Ø{:.3}", g.drill)).collect();
        format!("no tool of the job fits them: a drill of {} would", sizes.join(" or "))
    } else {
        format!("{} of the job fit{}", fit.join(", "), if fit.len() == 1 { "s" } else { "" })
    }
}

/// A Drill, a Bore or an inside Thread without one hole in its lists.
pub(super) fn holes_are_empty(op: &crate::schema::Operation) -> bool {
    no_holes(&op.params)
}

pub(super) fn no_holes(params: &OpParams) -> bool {
    match params {
        OpParams::Drill { holes, cross, .. } => holes.is_empty() && cross.is_empty(),
        OpParams::Bore { holes, .. } | OpParams::Thread { external: false, holes, .. } => holes.is_empty(),
        _ => false,
    }
}

/// The refusal of a Drill that has no hole to drill (#7910 walk): it waits
/// for holes, on the Source row, as a Contour waits for its picks, and the
/// line names what the part has - "no holes to drill yet: no hole of the
/// part fits DR-0680 (Ø6.800); the part has 1 hole Ø25.000. Pick holes, or
/// choose a tool that fits". `None` for a Drill with holes (or cross holes) and every other
/// kind; such a Drill reached "nothing to machine: no holes to drill"
/// before, so no path changes.
pub(super) fn holes_wait(world: &World, op: &crate::schema::Operation) -> Option<crate::machining2d::GenError> {
    if !holes_are_empty(op) {
        return None;
    }
    let tool = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e));
    let remaining = super::hole_proposal::Remaining::read(world, op.setup.as_deref(), &op.src, None, &op.params);
    let remaining = remaining.openable(world, "", op.setup.as_deref(), &op.src, &op.params, tool.as_ref(), false);
    if let Some(line) = remaining.threads_line() {
        return Some(crate::machining2d::GenError::invalid_field(line, "Source"));
    }
    if remaining.all_made() {
        return Some(crate::machining2d::GenError::invalid_field(super::hole_proposal::ALL_MADE.to_owned(), "Source"));
    }
    let groups = if matches!(op.src, SrcRef::Entity(_)) {
        remaining.sizes
    } else {
        the_part(world).map(|part| Sizes::read(world, op.setup.as_deref(), &SrcRef::Entity(part), &op.params)).unwrap_or_default()
    };
    let has = match groups.rows.as_slice() {
        [] => "the part has no hole".to_owned(),
        gs => {
            let n: usize = gs.iter().map(|g| g.holes.len()).sum();
            let sizes: Vec<String> = gs.iter().map(|g| g.label.clone()).collect();
            format!("the part has {n} hole{} {}", if n == 1 { "" } else { "s" }, sizes.join(", "))
        }
    };
    let verb = match &op.params {
        OpParams::Bore { .. } => "bore",
        OpParams::Thread { .. } => "thread",
        _ => "drill",
    };
    let msg = match &tool {
        // Which hole a Bore or a Thread fits is the user's choice.
        _ if verb != "drill" => format!("no holes to {verb} yet: {has}. Detect holes, or pick them"),
        Some(t) if groups.any_drill_cycle(t) => {
            format!("no holes to drill yet: {has}, and {} fits. Detect holes, or pick them", op.tool)
        }
        Some(t) => {
            let fits = if groups.rows.is_empty() { String::new() } else { format!(" {}.", fitting_words(world, &groups)) };
            format!(
                "no holes to drill yet: no hole of the part fits {} (Ø{:.3}); {has}.{fits} Pick holes, or choose a tool that fits",
                op.tool, t.diameter
            )
        }
        None => format!("no holes to drill yet: {has}. Pick holes"),
    };
    Some(crate::machining2d::GenError::invalid_field(msg, "Source"))
}
