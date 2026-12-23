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
    prism(0.0)
}

/// A 40 x 20 x 12 prism with its low edge at Y`y0 - 10`.
fn prism(y0: f64) -> Mesh {
    let pts = [(-20.0, y0 - 10.0), (20.0, y0 - 10.0), (20.0, y0 + 10.0), (-20.0, y0 + 10.0)];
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
    op_at(0.0, -10.0)
}

/// One 2 mm tab at X0 Y`tab_y`, start hole X-23 Y`y0`.
fn op_at(y0: f64, tab_y: f64) -> WireContourOp {
    WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side: WireSide::Punch,
        picks: PathPicks { start: vec![PathPick::xy(Point2::new(-23.0, y0))], exit: Vec::new(), tabs: Vec::new() },
        tabs: Some(WireTabs { count: Some(1), width: Some(2.0), at: vec![[0.0, tab_y]], cutoff_condition: "C120".into() }),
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

/// P1 of the review: two punches in one plate 120 x 100. A1 (no tabs,
/// capture stated; `taper` degrees) is cut first; B1 stands `gap` mm
/// above it with its tab facing A1.
fn two(gap: f64, taper: f64) -> World {
    two_with(gap, taper, false)
}

/// [`two`]; with `setup_between`, A1 is made before the document has a
/// setup and B1 after the first one is made (#8347 B).
fn two_with(gap: f64, taper: f64, setup_between: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(&machine()).expect("the fixture parses");
    h.execute(&world, LoadMachine::new(&world, "wire-iso.mch".into(), Some(m)).expect("mount"));
    h.execute(&world, camcraft_app::commands::AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("a", prism(0.0)));
    h.execute(&world, ImportModel::from_mesh("b", prism(20.0 + gap)));
    let loc = Location { pos: Point3::new(0.0, 10.0, 0.0), ..Location::default() };
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 100.0, dz: 12.0 }, loc).expect("stock"));
    let a = WireContourOp { tabs: None, capture: true, taper_deg: taper, ..op() };
    let c = CreateOperation::new(&world, "A1", "EDM-W025", SrcRef::Entity("a".into()), OpParams::WireContour(a)).expect("A1");
    h.execute(&world, c);
    if setup_between {
        h.execute(&world, camcraft_app::commands::CreateSetup::new(&world, None, None).expect("Setup1"));
    }
    let b = op_at(20.0 + gap, 10.0 + gap);
    let c = CreateOperation::new(&world, "B1", "EDM-W025", SrcRef::Entity("b".into()), OpParams::WireContour(b)).expect("B1");
    h.execute(&world, c);
    for name in ["A1", "B1"] {
        h.execute(&world, GenerateOperation::new(&world, name).expect("generates"));
    }
    world
}

/// The earlier contour's cut is taken out of the plate: 0.3 mm from A1,
/// B1's tab stands on nothing - refused by name; 5 mm holds and posts,
/// and the line says A1 was taken out first.
#[test]
fn an_earlier_contour_is_taken_out_of_the_plate() {
    let world = two(0.3, 0.0);
    let err = post(&world, "two-near").expect_err("B1 hangs on nothing");
    assert!(err.contains("B1: wire slug: the cut of A1 leaves no steel to the plate behind the tab"), "{err}");
    let world = two(5.0, 0.0);
    let c = posting::wire_clause(&world);
    assert!(c.problems.is_empty(), "{:?}", c.problems);
    let line = c.line.expect("judged");
    assert!(line.contains("B1 holds its slug by tabs through the main cut") && line.contains("judged with the earlier cuts of A1 taken out of the stock (the part model as drawn)"), "{line}");
    assert!(post(&world, "two-far").is_ok());
}

/// An earlier contour the laws cannot take out (a taper) is said as not
/// judged, and named as a point to look at when its path comes within
/// 1 mm - a note, not a refusal.
#[test]
fn an_earlier_contour_not_read_is_said_and_a_near_one_is_a_point_to_look_at() {
    let world = two(0.5, 3.0);
    let line = posting::wire_clause(&world).line.expect("judged");
    assert!(line.contains("not judged against the other contours in this plate: A1 (a tapered cut) - look at it: its wire path comes within"), "{line}");
    let world = two(5.0, 3.0);
    let line = posting::wire_clause(&world).line.expect("judged");
    assert!(line.contains("not judged against the other contours in this plate: A1 (a tapered cut)") && !line.contains("look at it"), "{line}");
}

/// #8347 B: A1 made before the setup existed states none, B1 states
/// "Setup1" - both machine in Setup1, so A1's cut is taken out before
/// B1 (0.5 mm away, its tab towards A1): refused by name, never posted.
#[test]
fn an_earlier_contour_made_before_its_setup_is_taken_out_too() {
    let world = two_with(0.5, 0.0, true);
    let declared = |n: &str| camcraft_app::model::find_by_name(&world, n).and_then(|e| camcraft_app::model::operation_of(&world, &e)).map(|o| o.setup);
    assert_eq!(declared("A1"), Some(None), "A1 states no setup");
    assert_eq!(declared("B1"), Some(Some("Setup1".to_owned())), "B1 states Setup1");
    let err = post(&world, "two-setup").expect_err("B1 hangs on too little steel");
    // The strip under B1's tab (X-1..1, Y10.330..10.500) is held by B1
    // alone: A1's cut reaches Y10.330 and B1's kerf burns Y10.170..10.500
    // beside the tab. The words name A1's cut, not a plate edge.
    assert!(err.contains("B1: wire slug: the cut of A1 leaves no steel to the plate behind the tab") && err.contains("Move the tab or put the parts farther apart"), "{err}");
    assert!(!err.contains("runs off the plate"), "{err}");
}

/// #8347 A: a die opening cut twice on the plate model (rough, then a
/// second operation on the same rim). The second frees nothing because
/// the first took the slug out: a note, not a refusal. A cut that frees
/// nothing for any other reason stays refused (the slug law's own pins).
#[test]
fn a_die_opening_cut_a_second_time_is_a_note() {
    let plate = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/agie/die-pair.obj");
    let script = include_str!("../../../examples/agie/die-pair.camscript")
        .replace("examples/agie/die-pair.obj", plate)
        .replace("[{name: \"DieL\", x: -35.5}, {name: \"DieR\", x: 24.5}]", "[{name: \"DieR\", x: 24.5}, {name: \"DieR2\", x: 24.5}]");
    let at = script.find("cam.post(").expect("the example posts");
    let script = format!("{}cam.verify();", &script[..at]);
    let out = camcraft_app::script::run(&script);
    let gate = &out.result["gate"];
    let problems = gate["problems"].to_string();
    assert!(!problems.contains("frees no material"), "the finish is no fault: {problems} / {:?}", out.errors);
    let line = gate["not_judged"].as_str().unwrap_or_default();
    assert!(line.contains("DieR2") && line.contains("the piece it encloses was already taken out by an earlier cut"), "{line} / {gate}");
}
