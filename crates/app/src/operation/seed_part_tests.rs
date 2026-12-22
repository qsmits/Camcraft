//! What a new operation starts from: a Face goes from the stock top to the
//! model top in steps, a Contour waits for its picks.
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
fn a_new_face_cuts_down_to_the_model_in_steps() {
    let (world, mut history) = world_with(true, Some(22.0));
    let zs = levels(&world, &mut history, face(&world));
    assert_eq!(zs, [17.0, 12.0, 10.0], "12 mm of stock is three levels, and the last one is the model top");
}

#[test]
fn a_thin_skin_is_one_level_at_the_model_top() {
    let (world, mut history) = world_with(true, Some(11.0));
    let zs = levels(&world, &mut history, face(&world));
    assert_eq!(zs, [10.0]);
}

/// Nothing to cut down to: the Face skims the stock, as it did.
#[test]
fn a_face_without_a_model_or_under_its_top_stays_at_the_stock_top() {
    for (part, stock) in [(false, Some(20.0)), (true, None), (true, Some(6.0))] {
        let (world, _) = world_with(part, stock);
        assert_eq!(face(&world), seed_params(OpType::Face.ordinal()), "part {part}, stock {stock:?}");
    }
}

#[test]
fn only_a_face_is_seeded_and_what_it_states_stays() {
    let (world, _) = world_with(true, Some(22.0));
    for kind in crate::operation::KindInfo::ALL.iter().map(|k| k.ty).filter(|k| *k != OpType::Face) {
        let mut params = seed_params(kind.ordinal());
        seed_for_part(&world, None, &mut params);
        assert_eq!(params, seed_params(kind.ordinal()), "{kind:?}");
    }
    let mut stated = seed_params(OpType::Face.ordinal());
    if let OpParams::Face { stepdown, .. } = &mut stated {
        *stepdown = Some(0.5);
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
