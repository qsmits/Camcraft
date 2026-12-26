//! The scoped salt of #9001 and #9049. The shank and the holder on a lateral rapid are
//! now read against the standing stock. A cache made before can hold such a
//! rapid with a clean verdict, so it reads Stale once and cannot post. The law
//! reads only a shank or a holder that is wider than the cutter. So an op whose
//! first such band is at or over the stock top at the lowest tip height never
//! had one in question, and it keeps its stamp. The lowest tip height is the lower plane of an upright
//! Drill's rapids, the bottom of each other kind, and the bottom of the stock
//! where a kind states none. A fine bore shifts off the wall by a rapid at the
//! bottom of its hole, so it is always salted. A 3+2 op is measured along its tool axis, as
//! generate measures it. The law reads the tip lower by the excess of a coarse
//! model, and so does this rule. An op whose heights, tool or stock can not be read is
//! salted. The modes that the law does not read keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the #8825
//! pattern); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{OpParams, SrcRef};
use crate::geometry::Point3;
use crate::verify::Mode;

/// Whether this op can hold a rapid that #9281 judges at a copy of its folder:
/// the cutter counts too, and a drill goes at rapid down to its R plane.
fn at_a_copy(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if matches!(params.kind().info().mode, Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return false;
    }
    let excess = super::material::judged_excess(world, setup, src).max(0.0);
    matches!(params, OpParams::Drill { .. }) || !lowest_and_top(world, setup, src, params).is_some_and(|(low, top)| low - excess >= top)
}

/// Whether this op can hold a rapid that #9001 judges.
fn applies(world: &World, tool_name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> bool {
    if matches!(params.kind().info().mode, Mode::Undercut | Mode::Radial | Mode::Rotary | Mode::Revolve) {
        return false;
    }
    let reach = first_wide(world, tool_name).zip(lowest_and_top(world, setup, src, params));
    // A number that is not finite proves nothing: salted.
    let excess = super::material::judged_excess(world, setup, src).max(0.0);
    !reach.is_some_and(|(above, (low, top))| low - excess + above >= top)
}

/// How far over the tip the first shank or holder band starts that is wider
/// than the cutter, as the law reads it; infinite when the tool has none. A
/// tool with a drawn neck or body is read from the end of its flutes, under
/// which no band starts. `None`: a height that is no number.
fn first_wide(world: &World, tool_name: &str) -> Option<f64> {
    let entity = crate::model::find_by_name(world, tool_name)?;
    let tool = crate::model::tool_of(world, &entity)?;
    if !crate::tool_cutter::neck_of(world, &entity, &tool).is_empty() || crate::tool_body::body_of(world, &entity).is_some() {
        return Some(tool.flute_len);
    }
    let bands = crate::verify::wide_bands(&tool.geom(), None, 0.0);
    bands.iter().all(|(above, _)| above.is_finite()).then(|| bands.iter().map(|&(above, _)| above).fold(f64::INFINITY, f64::min))
}

/// The lowest height that a rapid's tip can have, and the highest that the
/// stock or the part stands, both along the op's tool axis.
fn lowest_and_top(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams) -> Option<(f64, f64)> {
    let frame = match params.tilt() {
        Some(t) => Some(t.frame()?),
        None => None,
    };
    let boxes = super::stamp_8959::judged_boxes(world, setup, src)?;
    // `resolve_params_folded` reads a height as `z_local + origin.z`.
    let along = |p: Point3| frame.as_ref().map_or(p.z, |f| f.z_local(p) + f.origin.z);
    let corners = boxes.iter().flat_map(|(lo, hi)| {
        [lo.x, hi.x].into_iter().flat_map(move |x| [lo.y, hi.y].into_iter().flat_map(move |y| [lo.z, hi.z].map(|z| Point3::new(x, y, z))))
    });
    let (floor, top) = corners.map(along).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), z| (lo.min(z), hi.max(z)));
    let hl = super::resolve_params_folded(world, setup, Some(src), params, frame.as_ref()).ok()?;
    let low = match params {
        // Its shift off the wall is a rapid at the hole's bottom, whatever the
        // Retract is: no plane bounds it, so it is salted.
        OpParams::Drill { cycle: crate::drilling::CycleChoice::FineBore { .. }, .. } => return None,
        OpParams::Drill { cross, .. } if cross.is_empty() => hl.retract.map_or(hl.clearance, |r| r.min(hl.clearance)),
        _ => hl.bottom.unwrap_or(floor),
    };
    (low.is_finite() && top.is_finite()).then_some((low, top))
}

/// Write the salt into `h` where [`applies`] holds.
pub(in crate::operation) fn write(
    world: &World,
    (op_name, tool_name): (&str, &str),
    setup: Option<&str>,
    src: &SrcRef,
    params: &OpParams,
    h: &mut std::hash::DefaultHasher,
) {
    let places = crate::rest::places(world, op_name);
    let copies = places != [[0.0; 3]];
    if !skip_salt() && copies && at_a_copy(world, setup, src, params) {
        // #9281: each rapid of the whole tool is read at each copy.
        h.write(b"each-rapid-at-each-copy-9281");
        places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
        crate::rest::write_places_ahead(world, op_name, setup, h);
    }
    if !skip_salt() && applies(world, tool_name, setup, src, params) {
        // #9049 changed the text: a verdict of the law before it can miss a
        // contact at the corner of a cell.
        h.write(b"rapid-stack-standing-stock-9049");
        // #9212: the stock is read as each copy of a pattern folder has it.
        if copies {
            places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_RAPID_STACK_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RAPID_STACK_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, History, SetStock};
    use crate::operation::{Height, OpType, Tilt, current_stamp, seed_params};
    use crate::schema::Location;
    use crate::stock::StockShape;

    /// A 30 mm block and an 8 mm end mill with a flute of `flute` mm and a
    /// 10 mm shank.
    fn world(flute: f64) -> World {
        world_with(flute, 10.0, 40.0)
    }

    fn world_with(flute: f64, shank_d: f64, shank_len: f64) -> World {
        let world = crate::world::new_world();
        let mut h = History::default();
        let mill = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("end mill");
        h.execute(&world, AddTool::new(&world, "EM8", crate::tools::Tool { flute_len: flute, shank_d, shank_len, ..mill }).expect("tool"));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 50.0, dz: 30.0 }, Location::default()).expect("stock"));
        world
    }

    /// Whether the salt moves the stamp of `p` on the stock.
    fn salted(world: &World, p: &OpParams) -> bool {
        salted_on(world, &SrcRef::Stock, p)
    }

    fn salted_on(world: &World, src: &SrcRef, p: &OpParams) -> bool {
        let stamp = |before: bool| {
            SKIP_RAPID_STACK_SALT.with(|c| c.set(before));
            let s = current_stamp(world, "EM8", src, p, "Op", None).expect("digest");
            SKIP_RAPID_STACK_SALT.with(|c| c.set(false));
            s
        };
        stamp(true) != stamp(false)
    }

    fn drill(clearance: f64, hop: Option<f64>) -> OpParams {
        let mut p = seed_params(OpType::Drill.ordinal());
        if let OpParams::Drill { clearance_z, retract_z, top_z, .. } = &mut p {
            (*clearance_z, *retract_z, *top_z) = (Height::fixed(clearance), hop.map(Height::fixed), Height::fixed(5.0));
        }
        p
    }

    fn face(cut: f64, lean: Option<Tilt>) -> OpParams {
        let mut p = seed_params(OpType::Face.ordinal());
        if let OpParams::Face { cut_z, clearance_z, tilt, .. } = &mut p {
            (*cut_z, *clearance_z, *tilt) = (Height::fixed(cut), Height::fixed(50.0), lean);
        }
        p
    }

    #[test]
    fn only_an_op_whose_stack_can_ride_under_the_stock_top_reads_stale() {
        let w = world(19.0);
        assert!(salted(&w, &drill(50.0, Some(10.0))), "the shank starts at Z29: stale");
        assert!(!salted(&w, &drill(50.0, Some(11.0))), "the shank starts at the top: kept");
        assert!(!salted(&w, &drill(50.0, None)), "no hop: kept");
        assert!(salted(&w, &drill(10.0, None)), "a Clearance in the stock: stale");
        assert!(salted(&w, &face(10.0, None)), "a cut deeper than the flutes: stale");
        assert!(!salted(&w, &face(11.0, None)), "a cut as deep as the flutes: kept");
    }

    /// A shank no wider than the cutter is under the cutter's own reading: the
    /// holder over it decides, as in the law.
    #[test]
    fn a_shank_as_thin_as_the_cutter_leaves_the_holder_to_decide() {
        let thin = |shank_len: f64| world_with(5.0, 8.0, shank_len);
        assert!(salted(&thin(14.0), &face(10.0, None)), "the holder starts at Z29: stale");
        assert!(!salted(&thin(15.0), &face(10.0, None)), "the holder starts at the top: kept");
        assert!(salted(&world_with(5.0, 8.1, 40.0), &face(10.0, None)), "a wider shank at Z15: stale");
    }

    /// A fine bore's shift is a rapid at the bottom of the hole: a Retract over
    /// the stock, or none, says nothing about it.
    #[test]
    fn a_fine_bore_reads_stale_at_each_retract() {
        let w = world(19.0);
        for hop in [None, Some(10.0), Some(31.0)] {
            let mut p = drill(50.0, hop);
            if let OpParams::Drill { cycle, .. } = &mut p {
                *cycle = crate::drilling::CycleChoice::FineBore { shift_x_um: 0, shift_y_um: -300 };
            }
            assert!(salted(&w, &p), "Retract {hop:?}: stale");
        }
        assert!(!salted(&w, &drill(50.0, Some(31.0))), "a plain drill there: kept");
    }

    /// #9049: the law reads the tip lower by the excess of a coarse model, of
    /// the source or of the stock. A stack level with the top is then in
    /// question, and one that is over it by more than the excess is not.
    #[test]
    fn a_stack_level_with_the_top_of_a_coarse_model_reads_stale() {
        use crate::commands::ImportModel;
        use crate::geometry::cube;
        use crate::operation::material::{judged_excess, judged_material};
        use crate::operation::{FeatureSel, GeoSel};
        let w = world(19.0);
        let mut h = History::default();
        h.execute(&w, ImportModel::from_mesh("boss", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 30.0))));
        let boss = SrcRef::Entity("boss".into());
        let pick = SrcRef::Selection(vec![GeoSel { entity: "boss".into(), feature: FeatureSel::Chain(7) }]);
        let coarse = |name: &str, chord: Option<f64>| {
            let entity = crate::model::find_by_name(&w, name).expect("entity");
            crate::model_fidelity::set(&w, &entity, chord);
            // Generation's own number, for each source.
            for src in [&SrcRef::Stock, &boss, &pick] {
                let judged = judged_material(&w, None, src).expect("material").excess;
                assert!((judged_excess(&w, None, src) - judged).abs() < 1e-12, "{src:?}");
            }
        };
        let stock = crate::setup::stock_entity_name(&w, None);
        let (level, over) = (face(11.0, None), face(11.02, None));
        assert!(!salted_on(&w, &boss, &level), "full fidelity: kept");
        coarse("boss", Some(0.015));
        assert!(judged_excess(&w, None, &pick) > 0.0, "a pick on a coarse model reads its excess");
        assert!(salted_on(&w, &boss, &level), "a coarse source: stale");
        assert!(!salted_on(&w, &boss, &over), "0.02 mm over the top: kept");
        assert!(!salted(&w, &level), "the stock is exact: kept");
        coarse("boss", None);
        coarse(&stock, Some(0.015));
        assert!(salted_on(&w, &boss, &level), "a coarse stock under an exact source: stale");
        assert!(salted(&w, &level), "a coarse stock: stale");
    }

    /// A vouch or a fresh import clears the mark of a model of unknown fidelity
    /// and moves no input of the path. So the mark must not move the stamp: not
    /// of the source, of a pick, or of the stock, and not beside a stock whose
    /// own chord is known.
    #[test]
    fn a_cleared_mark_of_unknown_fidelity_moves_no_stamp() {
        use crate::commands::ImportModel;
        use crate::geometry::cube;
        use crate::model_fidelity::{UNKNOWN_MM, set};
        use crate::operation::{FeatureSel, GeoSel};
        let w = world(19.0);
        let mut h = History::default();
        h.execute(&w, ImportModel::from_mesh("boss", cube(Point3::new(-5.0, -5.0, 0.0), Point3::new(5.0, 5.0, 30.0))));
        let find = |name: &str| crate::model::find_by_name(&w, name).expect("entity");
        let (boss, stock) = (find("boss"), find(&crate::setup::stock_entity_name(&w, None)));
        let pick = SrcRef::Selection(vec![GeoSel { entity: "boss".into(), feature: FeatureSel::Chain(7) }]);
        for src in [SrcRef::Stock, SrcRef::Entity("boss".into()), pick] {
            for (marked, cleared) in [(None, None), (Some(0.015), Some(0.015)), (Some(UNKNOWN_MM), None)] {
                for (cut, stale) in [(10.0, true), (11.0, cleared.is_some()), (11.02, false)] {
                    let p = face(cut, None);
                    let stamp = || current_stamp(&w, "EM8", &src, &p, "Op", None).expect("digest");
                    set(&w, &boss, Some(UNKNOWN_MM));
                    set(&w, &stock, marked);
                    let before = stamp();
                    assert_eq!(salted_on(&w, &src, &p), stale, "marked: {src:?}, stock {marked:?}, cut {cut}");
                    set(&w, &boss, None);
                    set(&w, &stock, cleared);
                    assert_eq!(before, stamp(), "{src:?}, stock {marked:?}, cut {cut}");
                    assert_eq!(salted_on(&w, &src, &p), stale, "cleared: {src:?}, stock {marked:?}, cut {cut}");
                }
            }
        }
    }

    /// A side plane reads the block's own height along the tool: 50 mm of
    /// block over the plane at Y -25, whatever the world Z of the top.
    #[test]
    fn a_tilted_op_is_measured_along_its_tool() {
        let lean = Tilt { basis_version: 1, a_deg: 90.0, b_deg: 0.0, origin: [0.0, 0.0, 0.0] };
        assert!(salted(&world(19.0), &face(0.0, Some(lean))), "25 mm of block over the cut: stale");
        assert!(!salted(&world(26.0), &face(0.0, Some(lean))), "flutes longer than that: kept");
    }
}
