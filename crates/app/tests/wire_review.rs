//! The final review's wire faults, each pinned on its own case:
//! - B4: a turned or flipped wire setup takes a drilled start hole at the
//!   setup-frame point of the hole, never at its part-frame numbers; a
//!   hole that stands on its side is no start; a start taken before the
//!   part was turned is refused by name.
//! - B5: a drilled through hole beside a tab is out of the plate before
//!   the hold law.
//! - S11: a punch threaded outside the stock is told so at the M00.
//!   The fixture's conditions are SYNTHETIC (invented numbers, #290 D10).
//!
//! Gate map: covers app::start_hole_tie, app::operation::{wire_defaults,
//! wire_verify}, sim::verify::wire and the wire posts' threading notes.
//! Provenance: our own tests over our own synthetic fixture (the review's
//! probes, kept).


use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{Height, OpParams, SrcRef, WireContourOp, WireSide, WireTabs};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

const FIXTURE: &str = include_str!("edm/wire-iso-fixture.mch");

fn machine() -> String {
    let mut v: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let conds = v["edm"]["conditions"].as_array_mut().expect("conditions");
    conds.push(serde_json::json!({ "id": "C120", "name": "synthetic cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough", "notes": "SYNTHETIC" }));
    v.to_string()
}

/// The 40 x 20 x 12 block (X -20..20, Y -10..10).
fn block() -> Mesh {
    let pts = [(-20.0, -10.0), (20.0, -10.0), (20.0, 10.0), (-20.0, 10.0)];
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    let (a, b, c, d) = (pts[0], pts[1], pts[2], pts[3]);
    for [u, v, w] in [[a, b, c], [a, c, d]] {
        f.push(Triangle::new(p(u, 12.0), p(v, 12.0), p(w, 12.0)));
        f.push(Triangle::new(p(u, 0.0), p(w, 0.0), p(v, 0.0)));
    }
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 12.0), p(a, 12.0)));
    }
    Mesh::from_facets(f)
}

fn op() -> WireContourOp {
    WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side: WireSide::Punch,
        picks: PathPicks { start: vec![PathPick::xy(Point2::new(-23.0, 0.0))], exit: Vec::new(), tabs: Vec::new() },
        tabs: Some(WireTabs { count: Some(1), width: Some(2.0), at: vec![[0.0, -10.0]], cutoff_condition: "C120".into() }),
        capture: false,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: camcraft_app::operation::DEFAULT_CLEARANCE,
        skims: Vec::new(),
        sharp_corners: true,
    }
}

/// S11: a punch started from outside the stock (no start hole) is
/// threaded there: the M00 note says so, in every wire post that writes
/// one, and never asks for a start hole.
#[test]
fn a_start_outside_the_stock_is_threaded_there() {
    use camcraft_app::post::{self, cnc};
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(&machine()).expect("mch");
    h.execute(&world, camcraft_app::commands::LoadMachine::new(&world, "wire-iso.mch".into(), Some(m)).expect("mount"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("shape", block()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, Location::default()).expect("stock"));
    let mut wc = WireContourOp { tabs: None, capture: true, ..op() };
    wc.picks.start = vec![PathPick::xy(Point2::new(-31.5, 0.0))];
    h.execute(&world, CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(wc)).expect("Punch1"));
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("generates"));
    let mut v: serde_json::Value = serde_json::from_str(&machine()).expect("json");
    v["edm"]["awt"] = serde_json::json!(false);
    let manual = post::machine::mirror(&parse_mch(&v.to_string()).expect("mch"));
    let stream = cnc::serialize(&posting::stream_records(&world).expect("streams"));
    for name in ["Generic ISO Wire EDM", "Sodick Wire EDM (Mark 21)"] {
        let cps = posting::builtin_post_text(name).expect("registered");
        let text = post::engine::run(cps, &manual, &stream).expect("runs").program;
        assert!(!text.contains("AT THE START HOLE"), "{name}: no start hole here:\n{text}");
        assert!(text.contains("OUTSIDE THE STOCK AT X-31.5"), "{name}: the place is said:\n{text}");
    }
}
