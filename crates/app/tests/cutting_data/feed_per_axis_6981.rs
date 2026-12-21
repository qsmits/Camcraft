//! #6981: the feed that the cutting data suggests on the shipped "Grbl
//! 3-axis" machine (X and Y 4000, Z 1500 mm/min) posts through that
//! machine's own check when a helix entry drives Z well under 1500, and a
//! move that drives Z past 1500 is still refused. The suggestion (the X/Y
//! ceiling) and the post check (each axis's share) agree.
//! Provenance: our own tests.

use super::*;
use camcraft_app::machining3d::Entry3D;

const BIT: &str = "Router up-cut 1/4 in";

/// A 12 mm slot 6 mm deep in hardwood, cut with a 1/4 in router bit
/// that enters on a helix, on the shipped Grbl machine.
fn grbl_helix_slot() -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::builtin(&world, "Grbl 3-axis").expect("the shipped machine mounts"));
    h.execute(&world, SetWorkMaterial::new(&world, Some(WorkMaterial::Hardwood)).expect("material"));
    h.execute(&world, AddTool::new(&world, BIT, catalog_tool(BIT)).expect("tool"));
    let stock = SetStock::new(&world, StockShape::Box { dx: 100.0, dy: 100.0, dz: 20.0 }, Default::default());
    h.execute(&world, stock.expect("stock"));
    let mut params = slot_params();
    if let OpParams::Slot { entry, helix_radius, .. } = &mut params {
        *entry = Entry3D::Helix;
        *helix_radius = 2.0;
    }
    h.execute(&world, CreateOperation::new(&world, "Slot1", BIT, SrcRef::Stock, params).expect("create"));
    (world, h)
}

fn shipped_grbl(world: &World) -> Machine {
    camcraft_app::machine::of_setup(world, None).1.expect("the Grbl machine is mounted")
}

/// The suggestion is held to the X/Y ceiling, and the helix entry at that
/// feed posts: each half turn drives Z at about 0.30 of the feed (one turn
/// per two radii of drop), about 1210 mm/min under Z's 1500. Before #6981
/// the check charged every such move Z's 1500 and refused the post.
#[test]
fn the_suggested_feed_posts_a_helix_entry_on_the_grbl_machine() {
    let (world, mut h) = grbl_helix_slot();
    let apply = ApplyCuttingData::new(&world, "Slot1").expect("a suggestion");
    let s = apply.suggestion();
    assert_eq!(s.feed, 4000.0, "held to the machine's X/Y ceiling: {s:?}");
    assert!(s.notes.iter().any(|n| n.contains("held to the machine's 4000")), "{:?}", s.notes);
    h.execute(&world, apply);
    h.execute(&world, GenerateOperation::new(&world, "Slot1").expect("generate"));
    let path = model::find_by_name(&world, "Slot1")
        .and_then(|e| model::toolpath_of(&world, &e))
        .expect("a generated path")
        .path;
    // The case under test is in the path: helix arcs at 4000 that move Z.
    let helix: Vec<_> = path
        .moves
        .iter()
        .filter(|m| m.arc.is_some() && m.feed == Some(4000.0) && (m.to.z - m.from.z).abs() > 1e-6)
        .collect();
    assert!(!helix.is_empty(), "the slot enters on a helix at the suggested feed");
    let m = shipped_grbl(&world);
    for mv in &helix {
        let z = 4000.0 * camcraft_app::machine::axis_shares(mv)[2];
        assert!(z > 0.0 && z < 1500.0, "Z runs inside its own limit: {z}");
    }
    let c = check_document(&world, &m).expect("checks");
    assert!(c.is_ok(), "the suggested feed passes the machine check: {:?}", c.problems);
    posting::post_setup_unwritten(&world).expect("the suggested feed posts on the Grbl machine");
}

/// The check still refuses what Z cannot do on the same machine: a
/// 45-degree feed move at the suggested 4000 drives Z at 2828.
#[test]
fn a_move_that_drives_z_past_its_limit_is_still_refused_on_the_grbl_machine() {
    let (world, _h) = grbl_helix_slot();
    let m = shipped_grbl(&world);
    let steep = camcraft_app::cl::Move::new(
        camcraft_app::cl::MoveKind::Feed,
        camcraft_app::geometry::Point3::new(0.0, 0.0, 0.0),
        camcraft_app::geometry::Point3::new(5.0, 0.0, -5.0),
        Some(4000.0),
    );
    let why = camcraft_app::machine::feed_problem(&m, 3, &steep).expect("refused");
    assert_eq!(
        why,
        "move 3 feeds 4000 mm/min, which drives Z at 2828; Z tops out at 1500, so this move may feed at most 2121"
    );
    // The suggested feed on a move in the X/Y plane is always inside.
    let flat = camcraft_app::cl::Move::new(
        camcraft_app::cl::MoveKind::Feed,
        camcraft_app::geometry::Point3::new(0.0, 0.0, 0.0),
        camcraft_app::geometry::Point3::new(3.0, 4.0, 0.0),
        Some(4000.0),
    );
    assert_eq!(camcraft_app::machine::feed_problem(&m, 0, &flat), None);
}
