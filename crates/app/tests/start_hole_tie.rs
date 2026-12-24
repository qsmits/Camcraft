//! Flow slice 50 (flow v2 4.3, 4.4): a start hole of a wire EDM setup is tied
//! to the drilled hole of an earlier setup that makes it. A rename keeps the
//! tie, a copy makes no hole, and a deleted, suppressed or changed operation
//! breaks it by name; the tie never moves to another hole, and undo makes it
//! whole again. A wire that starts at a tied hole is refused while the hole is
//! not made.
//! Provenance: our own fixtures over our own commands; no vendor material.
//!
//! Gate map: covers app::start_hole_tie, app::commands (SetStartHoles), app::mcp::start_holes_tools, app::operation (wire_verify).

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, DeleteEntity, EditOperationParams, GenerateOperation, History, ImportModel, RenameOperation,
    SetOperationSetup, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup_start_holes::{self as store, HoleTie, StartHole};
use camcraft_app::start_hole_tie::{made, sources, threading_problem};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use camcraft_app::{model, project};
use flecs_ecs::prelude::World;

const TOOL: &str = "DR-0400";

fn holes(at: &[[f64; 2]], floor: f64) -> OpParams {
    let hole = |[x, y]: &[f64; 2]| Hole { xy: Point2::new(*x, *y), radius: 2.0, entry_z: 12.0, floor_z: floor, through: floor <= 0.0, stepped: false };
    OpParams::Drill {
        deep_peck: None,
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(22.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        // The point of a 4 mm drill is 1.2 mm high: -2 is through a plate at 0.
        bottom_z: Some(Height::fixed(floor)),
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: at.iter().map(hole).collect(),
        cross: vec![],
        picks: Default::default(),
    }
}

/// A plate of 60 x 60 x 12 about X0 Y0, "Drill1" in Setup1 with two holes, and
/// Setup2 for the wire.
fn job() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 12.0))));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 12.0 }, Location::default()).expect("stock"));
    // Flutes that go through the plate.
    let drill = Tool { flute_len: 20.0, ..catalog().into_iter().find(|(n, _)| *n == TOOL).expect("the drill").1 };
    h.execute(&world, AddTool::new(&world, TOOL, drill).expect("tool"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    drill_op(&world, &mut h, "Drill1", &[[10.0, 5.0], [-10.0, 5.0]], -2.0);
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    (world, h)
}

fn drill_op(world: &World, h: &mut History, name: &str, at: &[[f64; 2]], floor: f64) {
    h.execute(world, CreateOperation::new(world, name, TOOL, SrcRef::Entity("plate".into()), holes(at, floor)).expect("the operation"));
    h.execute(world, GenerateOperation::new(world, name).expect("generates"));
}

fn tied(op: &str, at: [f64; 2]) -> StartHole {
    StartHole { at, made_by: Some(HoleTie { op: op.into(), at }), legacy: false }
}

/// Setup2 with one start hole, tied to the first hole of Drill1.
fn tied_job() -> (World, History) {
    let (world, mut h) = job();
    h.execute(&world, SetStartHoles::new(&world, "Setup2", vec![tied("Drill1", [10.0, 5.0])]).expect("the tie"));
    (world, h)
}

/// `Ok` with the shown name of the operation, or why the tie does not hold.
fn state(world: &World) -> Result<String, String> {
    let hole = store::of(world, "Setup2").remove(0);
    made(world, "Setup2", &hole).expect("a tie").map(|m| m.label)
}

#[test]
fn a_start_hole_is_tied_to_a_through_hole_of_an_earlier_setup() {
    let (world, mut h) = job();
    let found = sources(&world, "Setup2");
    assert_eq!(found.iter().map(|s| (s.label.as_str(), s.setup.as_str(), s.at)).collect::<Vec<_>>(), [("Drill1", "Setup1", [10.0, 5.0]), ("Drill1", "Setup1", [-10.0, 5.0])]);
    assert!(found.iter().all(|s| (s.diameter - 4.0).abs() < 1e-9 && s.through));
    assert!(sources(&world, "Setup1").is_empty(), "nothing is drilled before Setup1");
    // A blind hole and a hole of the wire setup itself make no start hole.
    h.execute(&world, SetOperationSetup::new(&world, "Drill1", Some("Setup2")).expect("moved"));
    assert!(sources(&world, "Setup2").is_empty(), "not before it");
    h.undo(&world);
    drill_op(&world, &mut h, "Blind", &[[0.0, 20.0]], 4.0);
    h.execute(&world, SetOperationSetup::new(&world, "Blind", Some("Setup1")).expect("to Setup1"));
    assert_eq!(sources(&world, "Setup2").len(), 2, "a blind hole is no start hole");
    let refused = |holes: Vec<StartHole>| SetStartHoles::new(&world, "Setup2", holes).expect_err("refused").to_string();
    assert!(refused(vec![tied("Blind", [0.0, 20.0])]).contains("'Blind' does not go through the stock: it ends 4.000 mm above the bottom"));
    assert!(refused(vec![tied("Drill1", [11.0, 5.0])]).contains("'Drill1' has no hole at X11.000 Y5.000"));
    let beside = StartHole { at: [12.0, 5.0], made_by: Some(HoleTie { op: "Drill1".into(), at: [10.0, 5.0] }), legacy: false };
    assert!(refused(vec![beside]).contains("does not stand on the hole"));
    assert!(refused(vec![tied("plate", [10.0, 5.0])]).contains("'plate' is gone"), "a model drills nothing");
}

#[test]
fn a_rename_keeps_the_tie_and_a_copy_makes_no_hole() {
    let (world, mut h) = tied_job();
    assert_eq!(state(&world).as_deref(), Ok("Drill1"));
    h.execute(&world, RenameOperation::new(&world, "Drill1", "Start holes for the wire").expect("a name"));
    assert_eq!(state(&world).as_deref(), Ok("Start holes for the wire"), "the tie follows the name");
    h.undo(&world);
    assert_eq!(state(&world).as_deref(), Ok("Drill1"));
    // A second operation with the same holes changes nothing of the tie, and
    // does not take over when the first one goes.
    drill_op(&world, &mut h, "Drill2", &[[10.0, 5.0]], -2.0);
    h.execute(&world, SetOperationSetup::new(&world, "Drill2", Some("Setup1")).expect("to Setup1"));
    let before = store::of(&world, "Setup2");
    h.execute(&world, DeleteEntity::new(&world, "Drill1").expect("delete"));
    assert_eq!(state(&world), Err("the hole operation 'Drill1' is gone".into()));
    assert_eq!(store::of(&world, "Setup2"), before, "the tie stays as it is");
    h.undo(&world);
    assert_eq!(state(&world).as_deref(), Ok("Drill1"), "undo makes it whole again");
}

#[test]
fn a_broken_tie_is_said_by_name_and_never_moves_to_another_hole() {
    let (world, mut h) = tied_job();
    h.execute(&world, EditOperationParams::with_suppressed(&world, "Drill1", true).expect("suppressed"));
    assert!(state(&world).expect_err("no hole").contains("'Drill1' is suppressed"));
    h.undo(&world);
    // The hole moves by 1 mm: the other one and the moved one stay what they are.
    h.execute(&world, EditOperationParams::new(&world, "Drill1", holes(&[[11.0, 5.0], [-10.0, 5.0]], -2.0)).expect("moved"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    assert!(state(&world).expect_err("moved away").contains("'Drill1' has no hole at X10.000 Y5.000 any more"));
    assert_eq!(store::of(&world, "Setup2"), [tied("Drill1", [10.0, 5.0])]);
    h.undo(&world);
    h.undo(&world);
    assert!(state(&world).is_ok());
    h.execute(&world, EditOperationParams::new(&world, "Drill1", holes(&[[10.0, 5.0], [-10.0, 5.0]], 4.0)).expect("shallower"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    assert!(state(&world).expect_err("blind now").contains("does not go through"));
    // The file keeps the tie, broken or not.
    let back = new_world();
    project::open(&back, &project::save_text(&world).expect("save")).expect("open");
    assert_eq!(state(&back), state(&world));
}

/// Setup1 holds the plate turned over X: the hole is where the drill goes in
/// the part, not where it is on that table. On its side it names no hole.
#[test]
fn the_tie_is_in_the_frame_of_the_part() {
    let (world, mut h) = job();
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [180.0, 0.0, 0.0]).expect("turned over"));
    // The plate has no modelled holes. State the two places afresh on the turned plate.
    let why = GenerateOperation::new(&world, "Drill1").err().expect("old places").to_string();
    assert!(why.contains("Drill1") && why.contains("pick them again"), "{why}");
    h.execute(&world, EditOperationParams::new(&world, "Drill1", holes(&[], -2.0)).expect("clear the list"));
    let fresh = holes(&[[10.0, 5.0], [-10.0, 5.0]], -2.0);
    h.execute(&world, EditOperationParams::new(&world, "Drill1", fresh).expect("places on the turned plate"));
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("generates"));
    let at: Vec<[f64; 2]> = sources(&world, "Setup2").into_iter().map(|s| s.at).collect();
    assert_eq!(at.len(), 2);
    for (got, want) in at.iter().zip([[10.0, -5.0], [-10.0, -5.0]]) {
        assert!((got[0] - want[0]).hypot(got[1] - want[1]) < 1e-9, "{got:?} for {want:?}");
    }
    h.execute(&world, AlignPartToSetup::angles(&world, "Setup1", [90.0, 0.0, 0.0]).expect("on its side"));
    assert!(sources(&world, "Setup2").is_empty());
}

/// The wire that starts at a tied hole is checked against the hole that is
/// made; a start point without a tie is not.
#[test]
fn a_wire_is_not_threaded_through_a_hole_that_is_not_made() {
    let (world, mut h) = tied_job();
    let at = |xy: [f64; 2], wire: f64| threading_problem(&world, Some("Setup2"), xy, wire);
    assert_eq!(at([10.0, 5.0], 0.25), None);
    assert!(at([10.0, 5.0], 4.0).expect("too thick").contains("does not go through"));
    assert_eq!(at([-10.0, 5.0], 0.25), None, "no start hole is stated there");
    h.execute(&world, DeleteEntity::new(&world, "Drill1").expect("delete"));
    let why = threading_problem(&world, Some("Setup2"), [10.0, 5.0], 0.25).expect("held");
    assert_eq!(why, "the start hole at X10.000 Y5.000: the hole operation 'Drill1' is gone");
    h.undo(&world);
    assert_eq!(threading_problem(&world, Some("Setup2"), [10.0, 5.0], 0.25), None);
    assert!(model::find_by_name(&world, "Drill1").is_some());
}
