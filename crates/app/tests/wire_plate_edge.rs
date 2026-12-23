//! #8347: a tabbed punch whose main cut's kerf runs off the plate edge
//! at the tab. The tab then joins the punch only to a sliver that the
//! kerf parts from the plate, so the punch drops before the stop: the
//! post refuses it by name. A plate edge 5 mm off holds and posts, and
//! a punch with no stock stated posts and says the plate edge was not
//! judged.
//! The fixture's conditions are SYNTHETIC (invented numbers, #290 D10);
//! not exercised on a real EDM control.
//!
//! Gate map (#8347): covers sim::verify::wire (the plate law) through
//! app::operation::wire_verify and app::posting_wire.
//! Provenance: our own tests over our own synthetic fixture.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{CreateOperation, GenerateOperation, History, ImportModel, LoadMachine, SetStock};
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

/// The fixture with the cut-off's SYNTHETIC condition.
fn machine() -> String {
    let mut v: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let conds = v["edm"]["conditions"].as_array_mut().expect("conditions");
    conds.push(serde_json::json!({ "id": "C120", "name": "synthetic cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough", "notes": "SYNTHETIC" }));
    v.to_string()
}

/// The punch 40 x 20 x 12 (X -20..20, Y -10..10).
fn punch() -> Mesh {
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

/// One 2 mm tab at X0 Y-10, no skims, start hole X-23 Y0.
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

/// The punch generated in a plate 60 x 40 x 12 whose low edge stands
/// `g` mm beyond the tab's edge; no stock at all for `None`.
fn generated(g: Option<f64>) -> World {
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(&machine()).expect("the fixture parses");
    h.execute(&world, LoadMachine::new(&world, "wire-iso.mch".into(), Some(m)).expect("mount"));
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("punch", punch()));
    if let Some(g) = g {
        let loc = Location { pos: Point3::new(0.0, 10.0 - g, 0.0), ..Location::default() };
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, loc).expect("stock"));
    }
    let c = CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("punch".into()), OpParams::WireContour(op())).expect("op");
    h.execute(&world, c);
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("generates"));
    world
}

fn post(world: &World, tag: &str) -> Result<String, String> {
    let out = std::env::temp_dir().join(format!("camcraft-wire-plate-edge-{tag}-{}.nc", std::process::id()));
    let post = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let r = posting::post_script(world, &out, post).map(|p| p.program);
    let _ = std::fs::remove_file(&out);
    r
}

/// The issue's numbers: the plate edge 0.1 and 0.3 mm beyond the tab
/// (the kerf reaches 0.33 mm) is refused by name; 5 mm posts.
#[test]
fn a_tab_on_a_sliver_at_the_plate_edge_is_refused_by_name() {
    for g in [0.1, 0.3] {
        let world = generated(Some(g));
        let err = post(&world, "near").expect_err("a punch held by a loose sliver never posts");
        assert!(err.starts_with("post blocked"), "{g}: {err}");
        let side = format!("Punch1: wire slug: the main cut runs off the plate at Y{:.3}: the tab holds only a loose strip", -10.0 - g);
        assert!(err.contains(&side) && err.contains("Put the tab on a side with more plate behind it, or use a bigger plate"), "{g}: {err}");
        assert!(!err.contains("encloses it"), "the plate edge, not the cut: {err}");
    }
    let world = generated(Some(5.0));
    let c = posting::wire_clause(&world);
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    let line = c.line.expect("judged");
    assert!(line.contains("Punch1 holds its slug by tabs through the main cut; the tab cut-off frees 800.00"), "{line}");
    let text = post(&world, "far").expect("the control posts");
    assert!(text.contains("FX-COND C120") && text.contains("M00"), "{text}");
}

/// No stock stated: the hold is judged against the cut alone, as
/// before, and the line says the plate edge was not judged.
#[test]
fn with_no_stock_the_plate_edge_is_said_not_judged() {
    let world = generated(None);
    let c = posting::wire_clause(&world);
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    let line = c.line.expect("judged");
    assert!(line.contains("holds its slug by tabs through the main cut (the plate edge not judged: no stock stated)"), "{line}");
    assert!(post(&world, "nostock").is_ok(), "today's behaviour");
}
