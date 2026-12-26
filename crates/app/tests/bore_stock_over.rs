//! #9019: a rings bore under stock that stands over its mouth. The bore
//! keeps its plain plan unless a rapid of that plan ends in stock. Then
//! only that hole starts above the stock over it. A hole that an operation
//! ahead cleared keeps the short rapid, for each cutter, also beside a
//! hole that is raised. The cut levels never move. Where the raised entry
//! is refused, the plain plan stays, says why, and the rapid law blocks
//! the post.
//!
//! Provenance: our own fixtures, specced from the Prime Directive and the
//! shop rule "never rapid into uncut stock"; no vendor material.
//!
//! Gate map (#9019): covers app::operation (the Bore arm, top_stock,
//! level_stock, bore_carry), motion::machining2d (bore), sim::verify
//! (rapids, prior), app::posting (the gate).
//! Lane shape: all tests here run in seconds.

use camcraft_app::cl::{MoveKind, Toolpath};
use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, SetStock};
use camcraft_app::drilling::Hole;
use camcraft_app::geo2d::Point2;
use camcraft_app::model;
use camcraft_app::operation::{CARRIED_STOCK_NOTE, Height, OpParams, SrcRef};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::verify::Warning;
use camcraft_app::world::new_world;

/// The top of the 60 x 60 x 20 block (X and Y -30 to 30).
const TOP: f64 = 20.0;
/// The default plunge height.
const PLUNGE: f64 = 2.0;

fn hole(x: f64, radius: f64, mouth: f64) -> Hole {
    Hole { xy: Point2::new(x, 15.0), radius, entry_z: mouth, floor_z: 4.0, through: false, stepped: false }
}

fn bore(holes: Vec<Hole>) -> OpParams {
    OpParams::Bore {
        entry: camcraft_app::machining3d::Entry3D::Plunge,
        pass_start: camcraft_app::machining2d::PassStart::Auto,
        break_through: None,
        strategy: Default::default(),
        links: camcraft_app::links::Links::PLANAR,
        clearance_z: Height::fixed(30.0),
        retract_z: None,
        top_z: Height::fixed(TOP),
        bottom_z: None,
        stock_to_leave: 0.0,
        stepdown: 2.0,
        feed: 500.0,
        plunge_feed: 150.0,
        climb: true,
        tolerance: 0.01,
        holes,
        picks: Default::default(),
    }
}

/// The rings bore of `holes` with cutter `tool` ("CC" cuts at its centre,
/// "NC" does not), behind a bore of `ahead` from the top of the block: its
/// path, its rapids into stock, and the verdict of the post.
fn run(tool: &str, ahead: Option<Hole>, holes: Vec<Hole>) -> (Toolpath, Vec<Warning>, Result<(), String>) {
    let world = new_world();
    let mut h = History::default();
    let block = StockShape::Box { dx: 60.0, dy: 60.0, dz: TOP };
    h.execute(&world, SetStock::new(&world, block, Location::default()).expect("stock"));
    let t = catalog().into_iter().find(|(n, _)| *n == "EM-0800-4FL").map(|(_, t)| t).expect("catalog entry");
    h.execute(&world, AddTool::new(&world, "CC", t.clone()).expect("tool"));
    h.execute(&world, AddTool::new(&world, "NC", Tool { center_cutting: false, ..t }).expect("tool"));
    if let Some(first) = ahead {
        h.execute(&world, CreateOperation::new(&world, "Op1", "CC", SrcRef::Stock, bore(vec![first])).expect("create"));
        h.execute(&world, GenerateOperation::new(&world, "Op1").expect("generate the bore ahead"));
    }
    h.execute(&world, CreateOperation::new(&world, "Op2", tool, SrcRef::Stock, bore(holes)).expect("create"));
    h.execute(&world, GenerateOperation::new(&world, "Op2").expect("generate"));
    let e = model::find_by_name(&world, "Op2").expect("op");
    let cache = model::toolpath_of(&world, &e).expect("a path");
    let rapids = cache.warnings.iter().filter(|w| matches!(w, Warning::RapidInStock { .. })).cloned().collect();
    (cache.path.clone(), rapids, posting::post_setup_unwritten(&world).map(|_| ()))
}

/// Where the first vertical rapid down in the hole at `x` ends.
fn first_stop(path: &Toolpath, x: f64) -> f64 {
    path.moves
        .iter()
        .find(|m| m.kind == MoveKind::Rapid && (m.to.x - x).abs() < 9.0 && m.from.x == m.to.x && m.from.y == m.to.y && m.to.z < m.from.z)
        .map(|m| m.to.z)
        .expect("an entry rapid")
}

/// The heights of the level cuts in the hole at `x`, from the top down.
fn levels(path: &Toolpath, x: f64) -> Vec<f64> {
    let mut zs: Vec<f64> = path
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed&& (m.to.x - x).abs() < 9.0 && (m.from.z - m.to.z).abs() < 1e-9)
        .map(|m| m.to.z)
        .collect();
    zs.dedup();
    zs
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn a_hole_cleared_ahead_keeps_the_short_rapid_and_posts() {
    // The bore ahead opened the same hole to its floor. No stock stands in
    // it, but the block stands to Z 20 all round its rim.
    for tool in ["CC", "NC"] {
        let (path, rapids, posted) = run(tool, Some(hole(15.0, 5.0, TOP)), vec![hole(15.0, 5.0, 10.0)]);
        let z = first_stop(&path, 15.0);
        assert!(near(z, 10.0 + PLUNGE), "{tool}: the rapid stops at Z {z}, and the tool feeds through air");
        assert!(rapids.is_empty(), "{tool}: {rapids:?}");
        assert!(posted.is_ok(), "{tool}: {posted:?}");
        assert_eq!(levels(&path, 15.0), [10.0, 8.0, 6.0, 4.0], "{tool}");
    }
}

#[test]
fn an_uncut_hole_starts_above_the_block_with_the_same_levels() {
    let (path, rapids, posted) = run("CC", None, vec![hole(15.0, 5.0, 10.0)]);
    let z = first_stop(&path, 15.0);
    assert!(near(z, TOP + PLUNGE), "the rapid stops at Z {z}");
    assert!(rapids.is_empty(), "{rapids:?}");
    assert!(posted.is_ok(), "{posted:?}");
    assert_eq!(levels(&path, 15.0), [10.0, 8.0, 6.0, 4.0]);
    assert!(
        path.notes.iter().any(|n| n.starts_with(CARRIED_STOCK_NOTE) && n.contains("Z20.000 over the mouth")),
        "{:?}",
        path.notes
    );
}

#[test]
fn only_the_hole_under_stock_is_raised() {
    // One operation, two holes: X 15 is cleared, X -12 is not. The order
    // of the holes does not matter.
    let (cleared, uncut) = (hole(15.0, 5.0, 10.0), hole(-12.0, 8.0, 15.0));
    for (tool, holes) in [("CC", vec![cleared, uncut]), ("CC", vec![uncut, cleared]), ("NC", vec![cleared, uncut])] {
        let (path, rapids, posted) = run(tool, Some(hole(15.0, 5.0, TOP)), holes);
        let (low, high) = (first_stop(&path, 15.0), first_stop(&path, -12.0));
        assert!(near(low, 10.0 + PLUNGE), "{tool}: the cleared hole starts at Z {low}");
        assert!(near(high, TOP + PLUNGE), "{tool}: the uncut hole starts at Z {high}");
        assert!(rapids.is_empty(), "{tool}: {rapids:?}");
        assert!(posted.is_ok(), "{tool}: {posted:?}");
    }
}

#[test]
fn a_refused_raise_keeps_the_plain_plan_says_why_and_blocks_the_post() {
    // The hole is too narrow for a ramp of a cutter that does not cut at
    // its centre, so it cannot start above the block.
    let (path, rapids, posted) = run("NC", None, vec![hole(15.0, 5.0, 10.0)]);
    let z = first_stop(&path, 15.0);
    assert!(near(z, 10.0 + PLUNGE), "the plain plan stays, not Z {z}");
    assert!(!rapids.is_empty(), "the rapid into the block went unnamed");
    assert!(
        path.notes.iter().any(|n| n.starts_with(CARRIED_STOCK_NOTE) && n.contains("cannot start above it") && n.contains("Z20.000")),
        "{:?}",
        path.notes
    );
    match posted {
        Ok(()) => panic!("a program with a rapid into the block posted"),
        Err(e) => assert!(e.contains("post blocked") && e.contains("rapid move"), "{e}"),
    }
}
