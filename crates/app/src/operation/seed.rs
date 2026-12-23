//! The draft every new operation is seeded from (#511, moved out of the
//! MCP tool surface so the GUI and the agent share one seed): a facing
//! pass in references (25 above the stock top), carried into the kind
//! through the registry's retype law; a Face itself runs from the stock
//! top down to the part top in steps (#7910). Plus the one seed
//! chain every "new operation for its tool" site applies (#6882).
//!
//! Provenance: our own defaults over this repo's operation registry.

use super::finish3d_tool::seed_finish3d_for_tool;
use super::kinds::seed_helix_for_tool;
use super::slot_pick::seed_slot_for_tool;
use super::{retype_params, Height, HeightReference, OpParams};
use super::wire_op::{condition_of, conditions_of};
use crate::cutting_rows::seed_feed_for_tool;
use crate::tools::Tool;
use flecs_ecs::prelude::World;

// #6882: one free-name rule for every new-operation naming site.
#[path = "naming.rs"]
mod naming;
pub use naming::{free_name, free_name_avoiding};

/// The seed params of operation kind `kind` (an index into `KindInfo::ALL`).
#[must_use]
pub fn seed_params(kind: usize) -> OpParams {
    let base = OpParams::Face {
        floor_stock: 0.0,
        holes: crate::machining2d::FaceHoles::CutAir,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::of(HeightReference::TopOfStock, 25.0),
        cut_z: Height::of(HeightReference::TopOfStock, 0.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        blend_turns: false, blend_radius: None,
        picks: super::LadderPicks::auto_rows(),
    };
    retype_params(&base, kind)
}

/// #7910: a new Face finishes at the part top (`kinds::seed_face`). A
/// document whose `setup` holds no part has no such plane, so there the
/// Face keeps the stock top: it generates, cuts air, and `FACE_AIR_NOTE`
/// says so, instead of a refusal for a model that is not wanted. Only the
/// seeded plane moves; a no-op for every other plane and kind.
pub fn seed_face_plane(world: &World, setup: Option<&str>, params: &mut OpParams) {
    let part_top = Height::of(HeightReference::TopOfModel, 0.0);
    if let OpParams::Face { cut_z, .. } = params
        && *cut_z == part_top
        && part_top.z_for(world, setup).is_none()
    {
        *cut_z = Height::of(HeightReference::TopOfStock, 0.0);
    }
}

/// The one seed chain of a NEW operation made for its tool (#6882): the
/// finish plane of a Face (#7910, from the active setup, where a new
/// operation lands), the helix radius (M11.3), the slot width (#3475), the 3D Finish pattern
/// (#1531) and the cutting feed (#890), each from the tool, in this
/// order. Every seed is a no-op for a kind it does not speak to, so the
/// full chain gives every site the same params for the same tool; the
/// sites that chained a subset before land on the numbers they had.
/// A retype is not a creation: it keeps its own rule
/// (`commands::operation::ChangeOperationKind`).
pub fn seed_for_tool(world: &World, params: &mut OpParams, tool: &Tool) {
    seed_face_for_tool(params, tool);
    seed_face_plane(world, crate::setup::active(world).as_deref(), params);
    seed_helix_for_tool(params, tool.diameter);
    seed_slot_for_tool(params, tool.diameter);
    seed_finish3d_for_tool(params, tool.kind);
    // Flow slice 12d: the feeds, steps, lead, helix and peck from the
    // tool, before the cutting-data rows (a row's step still wins).
    let material = crate::stock_material::in_force(world, crate::setup::active(world).as_deref());
    super::tool_seed::seed_from_tool(params, tool, material);
    seed_feed_for_tool(world, params, tool);
}

/// #7910 (F3, F5): a new Face steps over 75 % of the real cutter, and
/// takes at most the tool's cutting length (its flutes or inserts) per pass:
/// `seed_for_part` lays equal steps under it. A tool's stated cutting-data
/// row, seeded after this, still wins.
pub(crate) fn seed_face_for_tool(params: &mut OpParams, tool: &Tool) {
    let OpParams::Face { stepover, stepdown, .. } = params else { return };
    if tool.diameter.is_finite() && tool.diameter > 0.0 {
        *stepover = FACE_STEPOVER * tool.diameter;
    }
    if tool.flute_len.is_finite() && tool.flute_len > 0.0 {
        *stepdown = Some(tool.flute_len);
    }
}

/// The numbers a NEW operation of `params`' kind took from `tool` under
/// `material`, without the world's seeds (the Face plane, the rows): what
/// a later material change may still read as seeded, not typed.
#[must_use]
pub(crate) fn tool_seeded(params: &OpParams, tool: &Tool, material: Option<crate::tools::WorkMaterial>) -> Option<OpParams> {
    let kind = super::KindInfo::ALL.iter().position(|k| k.ty == params.kind())?;
    let mut p = seed_params(kind);
    seed_face_for_tool(&mut p, tool);
    super::tool_seed::seed_from_tool(&mut p, tool, material);
    Some(p)
}

/// A new Face's stepover as a share of the cutter diameter (#7910, F3).
pub const FACE_STEPOVER: f64 = 0.75;


/// #535 / #2011 / #6882: the seed condition of a NEW Wire Contour - the
/// first condition compatible with its mounted wire tool, else the first
/// stated condition, else the seed's own. One door for the ribbon's
/// quick-add and MCP `add_operation`, so both give the same operation for
/// the same request. A no-op for every other kind.
pub fn seed_condition(world: &World, tool: &str, params: &mut OpParams) {
    let OpParams::WireContour(w) = params else {
        return;
    };
    let setup = crate::setup::active(world);
    let conds = conditions_of(world, setup.as_deref());
    w.condition = conds
        .iter()
        .find(|id| {
            let mut probe = w.clone();
            probe.condition.clone_from(id);
            condition_of(world, setup.as_deref(), tool, &probe).is_ok()
        })
        .cloned()
        .or_else(|| conds.into_iter().next())
        .unwrap_or_default();
}

#[cfg(test)]
#[path = "seed_tests.rs"]
mod tests;
