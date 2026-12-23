//! What a new operation starts from: a Face goes from the stock top to the
//! model top in equal steps no deeper than its tool cuts (#7910), a Contour
//! waits for its picks.
//! Provenance: our own tests; no vendor material.

use super::*;
use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use crate::geometry::{Point3, cube};
use crate::model;
use crate::operation::seed_params;
use crate::schema::Location;
use crate::stock::StockShape;
use crate::tools::catalog;
use crate::world::new_world;

const TOOL: &str = "EM-1000-4FL";

/// A block of Z 0 to 10, and a box stock around it with its top at `stock_top`.
fn world_with(part: bool, stock_top: Option<f64>) -> (World, History) {
    let world = new_world();
    let mut history = History::default();
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    history.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    if part {
        history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 40.0, 10.0))));
    }
    if let Some(top) = stock_top {
        let at = Location { pos: Point3::new(20.0, 20.0, 0.0), ..Location::default() };
        history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 44.0, dy: 44.0, dz: top }, at).expect("stock"));
    }
    (world, history)
}

fn face(world: &World) -> OpParams {
    let mut params = seed_params(OpType::Face.ordinal());
    seed_for_part(world, None, &mut params);
    params
}

/// The path of a new Face: its cutting levels, top to bottom.
fn levels(world: &World, history: &mut History, params: OpParams) -> Vec<f64> {
    history.execute(world, CreateOperation::new(world, "Face1", TOOL, SrcRef::Stock, params).expect("the Face"));
    history.execute(world, GenerateOperation::new(world, "Face1").unwrap_or_else(|e| panic!("generate: {e}")));
    let e = model::find_by_name(world, "Face1").expect("Face1");
    let path = model::toolpath_of(world, &e).expect("a path").path;
    let mut z: Vec<f64> = path.moves.iter().filter(|m| m.kind == crate::cl::MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9).map(|m| m.to.z).collect();
    z.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    z
}

#[test]
fn a_new_face_cuts_down_to_the_model_in_equal_steps() {
    // Main's #7910 seed (joined): with no tool read a new Face steps
    // `FACING_STEPDOWN` (0.5 mm) a pass, so 12 mm is 24 equal levels, the
    // last one the model top. (The UI flow's 5 mm cap stands only where a
    // seed states no stepdown: an owner/maintainer choice, reported.)
    let (world, mut history) = world_with(true, Some(22.0));
    let zs = levels(&world, &mut history, face(&world));
    assert_eq!(zs.len(), 24, "12 mm of stock in 0.5 mm levels: {zs:?}");
    assert_eq!(zs.last().copied(), Some(10.0), "the last level is the model top");
}

/// #7910 (F3, F5): a Face seeded from its tool steps over 75 % of it and
/// takes the skin in equal steps no deeper than half its diameter or its
/// flutes (owner, 23 Dec); never a level at or above the stock top.
#[test]
fn a_face_seeded_from_its_tool_takes_the_skin_in_as_few_equal_passes_as_its_step_allows() {
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    for (top, flutes) in [(11.0, None), (22.0, None), (22.0, Some(4.0)), (22.0, Some(12.0))] {
        let (world, mut history) = world_with(true, Some(top));
        let mut t = tool.clone();
        if let Some(f) = flutes {
            t.flute_len = f;
        }
        let mut params = seed_params(OpType::Face.ordinal());
        crate::operation::seed_for_tool(&world, &mut params, &t);
        seed_for_part(&world, None, &mut params);
        let OpParams::Face { stepover, stepdown, .. } = &params else { panic!("a Face") };
        assert!((stepover - 0.75 * t.diameter).abs() < 1e-12, "stepover {stepover}");
        let most = (0.5 * t.diameter).min(t.flute_len);
        assert_eq!(*stepdown, Some(most), "half the diameter, never deeper than the cutting length");
        let zs = levels(&world, &mut history, params);
        let skin = top - 10.0;
        let passes = (skin / most - 1e-9).ceil().max(1.0);
        assert_eq!(zs.len(), passes as usize, "top {top}, flutes {}: {zs:?}", t.flute_len);
        assert_eq!(zs.last(), Some(&10.0), "the last level is the model top: {zs:?}");
        let mut prev = top;
        for z in &zs {
            assert!((prev - z - skin / passes).abs() < 1e-9, "equal steps from the stock top: {zs:?}");
            prev = *z;
        }
    }
}

#[test]
fn a_thin_skin_is_one_level_at_the_model_top() {
    // Main's 0.5 mm seed (joined): 1 mm of skin is two levels, the last at the model top.
    let (world, mut history) = world_with(true, Some(11.0));
    let zs = levels(&world, &mut history, face(&world));
    assert_eq!(zs, [10.5, 10.0]);
}

/// Nothing to cut down to: the seed stays. Its Cut Z is the model top
/// (main's #7910); a model over its stock makes that Face cut air, and its
/// path says so (`FACE_AIR_NOTE`).
#[test]
fn a_face_with_no_model_no_stock_or_a_model_over_its_stock_keeps_its_seed() {
    for (part, stock) in [(false, Some(20.0)), (true, None), (true, Some(6.0))] {
        let (world, _) = world_with(part, stock);
        assert_eq!(face(&world), seed_params(OpType::Face.ordinal()), "part {part}, stock {stock:?}");
    }
}

#[test]
fn only_a_face_is_seeded_and_what_it_states_stays() {
    let (world, _) = world_with(true, Some(22.0));
    // O11: the marking kinds take their own depth (their own test below);
    // owner test 6: a Drill's, a Bore's and a Thread's R plane follows the
    // standing stock - each feed opens there, so their top is seeded from
    // the stock that stands (new_op_on_part pins it).
    let own = [OpType::Face, OpType::Engrave, OpType::Trace, OpType::Drill, OpType::Bore, OpType::Thread];
    for kind in crate::operation::KindInfo::ALL.iter().map(|k| k.ty).filter(|k| !own.contains(k)) {
        let mut params = seed_params(kind.ordinal());
        seed_for_part(&world, None, &mut params);
        assert_eq!(params, seed_params(kind.ordinal()), "{kind:?}");
    }
    let mut stated = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { top_z, .. } = &mut stated {
        *top_z = Some(Height::of(HeightReference::TopOfStock, -1.0));
    }
    let before = stated.clone();
    seed_for_part(&world, None, &mut stated);
    assert_eq!(stated, before);
}

/// A new Contour has no source, and says so when it is generated. A saved
/// project keeps it that way.
#[test]
fn a_new_contour_waits_for_its_picks() {
    let (world, mut history) = world_with(true, Some(22.0));
    let src = unpicked_source(OpType::Contour);
    assert_eq!(src, SrcRef::Selection(Vec::new()));
    let made = CreateOperation::new(&world, "Contour1", TOOL, src.clone(), seed_params(OpType::Contour.ordinal()));
    history.execute(&world, made.expect("a Contour without picks"));
    let why = GenerateOperation::new(&world, "Contour1").err().expect("nothing to cut");
    assert!(why.to_string().contains("no geometry is picked yet"), "{why}");
    assert_eq!(why.field(), Some("Source"));
    // A kind that never waits still needs a feature in a selection (slice
    // 12e: the 2D pocket, slot and circle kinds wait too, `seed_model`).
    let pocket = CreateOperation::new(&world, "Pocket1", TOOL, src, seed_params(OpType::Pocket3D.ordinal()));
    assert!(pocket.is_err_and(|e| e.to_string().contains("at least one feature")));
}

/// #7910 (F1, F4, F6): the report's plate - 48 x 183 stock, top Z 17, a
/// part top at Z 15 - under a 50 mm cutter. A new Face, seeded as the
/// ribbon seeds it, faces the whole stock top in one centre row along Y at
/// the part top, and cuts across holes (its hole law is "cut across air").
#[test]
fn a_new_face_on_a_long_plate_runs_one_row_along_its_long_side() {
    let world = new_world();
    let mut history = History::default();
    let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    tool.diameter = 50.0;
    history.execute(&world, AddTool::new(&world, TOOL, tool.clone()).expect("tool"));
    history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(2.0, 2.0, 0.0), Point3::new(46.0, 181.0, 15.0))));
    let at = Location { pos: Point3::new(24.0, 91.5, 0.0), ..Location::default() };
    history.execute(&world, SetStock::new(&world, StockShape::Box { dx: 48.0, dy: 183.0, dz: 17.0 }, at).expect("stock"));
    let mut params = seed_params(OpType::Face.ordinal());
    crate::operation::seed_for_tool(&world, &mut params, &tool);
    seed_for_part(&world, None, &mut params);
    let OpParams::Face { holes, picks, stepover, .. } = &params else { panic!("a Face") };
    assert_eq!(*holes, crate::machining2d::FaceHoles::CutAir);
    assert_eq!(picks.face_rows, crate::machining2d::FaceRows::Auto);
    assert!(picks.fitted, "a new Face is fitted (#7910 walk)");
    assert!((stepover - 37.5).abs() < 1e-12);
    history.execute(&world, CreateOperation::new(&world, "Face1", TOOL, unpicked_source(OpType::Face), params).expect("the Face"));
    history.execute(&world, GenerateOperation::new(&world, "Face1").unwrap_or_else(|e| panic!("generate: {e}")));
    let e = model::find_by_name(&world, "Face1").expect("Face1");
    let path = model::toolpath_of(&world, &e).expect("a path").path;
    let rows: Vec<_> = path.moves.iter().filter(|m| m.kind == crate::cl::MoveKind::Feed && (m.from.z - m.to.z).abs() < 1e-9).collect();
    assert!(!rows.is_empty());
    for m in &rows {
        assert!((m.to.z - 15.0).abs() < 1e-9, "one level, at the part top: {m:?}");
        assert!((m.from.x - 24.0).abs() < 1e-6 && (m.to.x - 24.0).abs() < 1e-6, "one centre row along Y: {m:?}");
    }
    let (lo, hi) = rows.iter().flat_map(|m| [m.from.y, m.to.y]).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), y| (a.min(y), b.max(y)));
    assert!(lo <= 0.0 && hi >= 183.0, "the row runs the whole stock top: {lo} .. {hi}");
    // #7910 walk: the entry rapids down to 2 mm over the stock top (Z17)
    // and feeds only from there to the cut, never 25 mm of air at feed.
    let plunge = path.moves.iter().position(|m| m.kind == crate::cl::MoveKind::Plunge).expect("a plunge");
    let before = &path.moves[plunge - 1];
    assert_eq!(before.kind, crate::cl::MoveKind::Rapid, "{before:?}");
    assert!((before.to.z - 19.0).abs() < 1e-6, "rapid to the feed height: {before:?}");
    assert!(path.moves.iter().filter(|m| m.kind == crate::cl::MoveKind::Rapid).all(|m| m.to.z >= 17.0), "no rapid into the stock");
}

/// O11 (provisional): a new Engrave and a new Trace cut a shallow depth below
/// the top they run on, read as one reference less the depth.
#[test]
fn a_new_marking_operation_cuts_a_depth_below_its_top() {
    let (world, _) = world_with(true, Some(12.0));
    for (kind, depth) in [(OpType::Engrave, ENGRAVE_DEPTH), (OpType::Trace, TRACE_DEPTH)] {
        let mut params = seed_params(kind.ordinal());
        seed_for_part(&world, None, &mut params);
        let (OpParams::Engrave { top_z, bottom_z, .. } | OpParams::Trace { top_z, bottom_z, .. }) = params else { panic!("{kind:?}") };
        assert_eq!(bottom_z.reference, top_z.reference, "{kind:?}");
        assert!((top_z.offset - bottom_z.offset - depth).abs() < 1e-9, "{kind:?}: {top_z:?} {bottom_z:?}");
    }
}
