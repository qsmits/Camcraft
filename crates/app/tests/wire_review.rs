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


use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, History, ImportModel, SetSetupMachine, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{Height, OpParams, SrcRef, WireContourOp, WireSide, WireTabs};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_start_holes::{HoleTie, StartHole};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

const FIXTURE: &str = include_str!("edm/wire-iso-fixture.mch");

pub(crate) fn machine() -> String {
    let mut v: serde_json::Value = serde_json::from_str(FIXTURE).expect("fixture json");
    let conds = v["edm"]["conditions"].as_array_mut().expect("conditions");
    conds.push(serde_json::json!({ "id": "C120", "name": "synthetic cut-off", "gap": 0.04, "wire_diameter": 0.25, "role": "rough", "notes": "SYNTHETIC" }));
    v.to_string()
}

/// The 40 x 20 x 12 block (X -20..20, Y -10..10).
pub(crate) fn block() -> Mesh {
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

pub(crate) fn op() -> WireContourOp {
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

/// Setup1 drills through at `at` (part XY) with DR-0800; Setup2 is the
/// wire setup, its part turned by `angles` (degrees about X, Y, Z) on its
/// own 60 x 40 x 12 stock, its start holes tied to those holes.
pub(crate) fn doc(at: &[[f64; 2]], angles: Option<[f64; 3]>) -> (World, History) {
    doc_with(at, angles, -3.0, true)
}

/// [`doc`] drilled to `floor` (below Z0: through), generated or not; the
/// start holes are tied to the holes only when they go through and are made.
pub(crate) fn doc_with(at: &[[f64; 2]], angles: Option<[f64; 3]>, floor: f64, generate: bool) -> (World, History) {
    use camcraft_app::commands::setup_start_holes::SetStartHoles;
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("shape", block()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0800").expect("a drill").1;
    h.execute(&world, AddTool::new(&world, "DR-0800", t).expect("drill"));
    let through = floor < 0.0;
    let holes = at.iter().map(|p| Hole { xy: Point2::new(p[0], p[1]), radius: 4.0, entry_z: 12.0, floor_z: floor, through, stepped: false }).collect();
    let drill = OpParams::Drill {
        deep_peck: None,
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(22.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: Some(Height::fixed(floor)),
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes,
        cross: vec![],
        picks: Default::default(),
    };
    h.execute(&world, CreateOperation::new(&world, "Drill1", "DR-0800", SrcRef::Stock, drill).expect("Drill1"));
    if generate {
        h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("drills"));
    }
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupMachine::new(&world, "Setup2", Some(("wire-iso.mch".into(), Some(parse_mch(&machine()).expect("mch"))))).expect("wire machine"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    if let Some(a) = angles {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", a).expect("turn"));
        h.execute(&world, camcraft_app::commands::SetSetupStockSource::new(&world, "Setup2", camcraft_app::setup_stock::StockSource::Own).expect("own stock"));
    }
    if through && generate {
        let starts = at.iter().map(|p| StartHole { at: *p, made_by: Some(HoleTie { op: "Drill1".into(), at: *p }), legacy: false }).collect();
        h.execute(&world, SetStartHoles::new(&world, "Setup2", starts).expect("start holes"));
    }
    (world, h)
}

pub(crate) fn die() -> OpParams {
    OpParams::WireContour(WireContourOp { side: WireSide::Die, capture: true, tabs: None, picks: Default::default(), ..op() })
}

pub(crate) fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6
}

/// The post gate's wire problems (the drilling setup of these documents
/// has no post of its own, so the gate's wire words are read).
pub(crate) fn gate(w: &World) -> Vec<String> {
    posting::verification_gate(w).into_iter().filter(|p| p.contains("Die1") || p.contains("Punch1")).collect()
}

/// The die "Die1" with its start typed at `at`, generated.
pub(crate) fn die_at(w: &World, h: &mut History, at: [f64; 2]) {
    let mut wc = WireContourOp { side: WireSide::Die, capture: true, tabs: None, ..op() };
    wc.picks.start = vec![PathPick::xy(Point2::new(at[0], at[1]))];
    h.execute(w, CreateOperation::new(w, "Die1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(wc)).expect("Die1"));
    h.execute(w, GenerateOperation::new(w, "Die1").expect("generates"));
}

/// B4 (this version): a setup that turns or flips the part does not take
/// a drilled start hole - CamCraft cannot yet keep such a start on its
/// hole - and says so with the place where the hole stands there. A start
/// typed at that place is the user's own: it is not caught, the 8 mm hole
/// is found under it, the path threads there and the program posts.
#[test]
fn a_turned_or_flipped_setup_takes_no_drilled_hole_and_a_typed_start_posts() {
    use camcraft_app::{operation::wire_defaults, start_hole_tie};
    // (degrees about X, Y, Z), and where the hole drilled at part X10 Y5 stands.
    for (angles, want) in [([0.0, 0.0, 180.0], [-10.0, -5.0]), ([0.0, 0.0, 90.0], [-5.0, 10.0]), ([180.0, 0.0, 0.0], [10.0, -5.0]), ([0.0, 180.0, 0.0], [-10.0, 5.0])] {
        let (w, mut h) = doc(&[[10.0, 5.0]], Some(angles));
        let mut params = die();
        assert!(!wire_defaults::take_start_hole(&w, Some("Setup2"), "EDM-W025", &SrcRef::Entity("shape".into()), &mut params), "{angles:?}: no drilled hole is taken");
        let said = wire_defaults::turned_drilled(&w, Some("Setup2")).join("\n");
        let here = format!("it stands at X{:.3} Y{:.3} here", want[0], want[1]);
        assert!(said.contains("start hole 1, Drill1 of Setup1:") && said.contains("cannot yet place a drilled start hole") && said.contains(&here), "{angles:?}: {said}");
        let back = start_hole_tie::in_part(&w, Some("Setup2"), want).expect("readable");
        assert!(near(back, [10.0, 5.0]), "{angles:?}: {want:?} reads back as {back:?}");
        let found = start_hole_tie::threading_problem(&w, Some("Setup2"), want, 9.0).unwrap_or_default();
        assert!(found.contains("8.000 mm"), "{angles:?}: the hole is found under the typed start: {found}");
        die_at(&w, &mut h, want);
        let e = camcraft_app::model::find_by_name(&w, "Die1").expect("op");
        let first = camcraft_app::model::toolpath_of(&w, &e).expect("path").path.moves[0].from;
        assert!(near([first.x, first.y], want), "{angles:?}: threads at {first:?}");
        assert!(posting::wire_clause(&w).problems.is_empty() && gate(&w).is_empty(), "{angles:?}: a typed start at the hole is not caught: {:?}", gate(&w));
    }
}

/// B4: a part turned onto its side has no start hole of its top face: the
/// hole is not taken, and is said by its number.
#[test]
fn a_hole_on_its_side_is_no_start() {
    use camcraft_app::operation::wire_defaults;
    let (w, _) = doc(&[[10.0, 5.0]], Some([90.0, 0.0, 0.0]));
    let mut params = die();
    assert!(!wire_defaults::take_start_hole(&w, Some("Setup2"), "EDM-W025", &SrcRef::Entity("shape".into()), &mut params));
    assert_eq!(wire_defaults::holes_on_their_side(&w, Some("Setup2")), vec![1]);
}

/// A start taken before the turn goes with the part, as each stated place
/// does (#8412): it stands on its hole again, where a typed start would stand.
#[test]
fn a_start_taken_before_the_turn_stays_on_its_hole() {
    use camcraft_app::operation::wire_defaults;
    let (w, mut h) = doc(&[[10.0, 5.0]], None);
    let mut params = die();
    assert!(wire_defaults::take_start_hole(&w, Some("Setup2"), "EDM-W025", &SrcRef::Entity("shape".into()), &mut params), "unturned: the hole is taken");
    h.execute(&w, CreateOperation::new(&w, "Die1", "EDM-W025", SrcRef::Entity("shape".into()), params).expect("Die1"));
    h.execute(&w, GenerateOperation::new(&w, "Die1").expect("generates"));
    assert!(gate(&w).is_empty(), "unturned, the start stands on the hole: {:?}", gate(&w));
    h.execute(&w, AlignPartToSetup::angles(&w, "Setup2", [0.0, 0.0, 180.0]).expect("turn"));
    let e = camcraft_app::model::find_by_name(&w, "Die1").expect("op");
    let mut op = camcraft_app::model::operation_of(&w, &e).expect("die");
    let start = op.params.path_picks_mut().expect("picks").start[0].xy;
    assert!(near([start.x, start.y], [-10.0, -5.0]), "{start:?}");
    h.execute(&w, camcraft_app::commands::SetSetupStockSource::new(&w, "Setup2", camcraft_app::setup_stock::StockSource::Own).expect("own stock"));
    h.execute(&w, GenerateOperation::new(&w, "Die1").expect("generates again"));
    let first = camcraft_app::model::toolpath_of(&w, &e).expect("path").path.moves[0].from;
    assert!(near([first.x, first.y], [-10.0, -5.0]), "threads at {first:?}");
    let found = camcraft_app::start_hole_tie::threading_problem(&w, Some("Setup2"), [-10.0, -5.0], 9.0).unwrap_or_default();
    assert!(found.contains("8.000 mm"), "the drilled hole is under it: {found}");
}

/// B4, a tie lost in a setup that does not turn the part: the drilling
/// is deleted. While the start hole still names it, the threading check
/// refuses by name. When the start hole is cleared too, the start is a
/// free start with no hole under it: with automatic threading the program
/// posts and threads at that point without a word - a limit of this
/// version (no identity of the start on the operation), on the next
/// round's list. Pinned so that it shows when it changes.
#[test]
fn a_tie_lost_in_an_unturned_setup() {
    use camcraft_app::commands::setup_start_holes::SetStartHoles;
    let (w, mut h) = doc(&[[10.0, 5.0]], None);
    die_at(&w, &mut h, [10.0, 5.0]);
    assert!(gate(&w).is_empty(), "{:?}", gate(&w));
    h.execute(&w, camcraft_app::commands::DeleteOperation::new(&w, "Drill1").expect("delete"));
    let said = posting::wire_clause(&w).problems.join("\n");
    assert!(said.contains("the hole operation 'Drill1' is gone"), "refused by name: {said}");
    h.execute(&w, SetStartHoles::new(&w, "Setup2", Vec::new()).expect("cleared"));
    let c = posting::wire_clause(&w);
    assert!(c.problems.is_empty() && gate(&w).is_empty(), "no refusal: {c:?}");
    // ...but the start in solid steel is a Review row (the post still writes).
    assert!(rows(&w).iter().any(|m| m.contains("Die1: no start hole is known at X10.000 Y5.000: make sure that it is drilled")), "{:?}", rows(&w));
}

/// B5: a through hole drilled beside the tab (Ø8 at X0 Y-14.05 reaches
/// Y-10.05 and, at Y-10.30, X±1.392 - past both kerf ends at X±1.165)
/// parts the tab from the frame: the tab holds nothing.
#[test]
fn a_through_hole_beside_the_tab_is_out_of_the_plate() {
    let (w, mut h) = doc(&[[-25.0, 0.0], [0.0, -14.05]], None);
    let mut wc = op();
    wc.picks.start[0].xy = Point2::new(-25.0, 0.0);
    h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(wc)).expect("Punch1"));
    h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("generates"));
    let c = posting::wire_clause(&w);
    assert!(c.problems.iter().any(|p| p.starts_with("Punch1: wire slug:") && p.contains("the tabs do not hold it")), "{c:?}");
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

/// The post gate's Review rows of the wire cuts.
pub(crate) fn rows(w: &World) -> Vec<String> {
    posting::verification_report(w).warnings.into_iter().filter(|g| g.kind == "wire_start_unknown").map(|g| g.message).collect()
}

/// After the final review: a start inside the stock on no known hole is a
/// Review row (a wire cannot be threaded in solid steel), and the post
/// still writes. A drilled hole, a start hole set by hand and a start
/// outside the stock say nothing.
#[test]
fn a_start_in_solid_steel_is_a_review_row() {
    use camcraft_app::commands::setup_start_holes::SetStartHoles;
    // Solid: the punch's start at X-23 Y0 in the 60 x 40 plate.
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, camcraft_app::commands::LoadMachine::new(&world, "wire-iso.mch".into(), Some(parse_mch(&machine()).expect("mch"))).expect("mount"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("shape", block()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, Location::default()).expect("stock"));
    let wc = WireContourOp { tabs: None, capture: true, ..op() };
    h.execute(&world, CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(wc)).expect("Punch1"));
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("generates"));
    assert_eq!(rows(&world), vec!["Punch1: no start hole is known at X-23.000 Y0.000: make sure that it is drilled".to_owned()]);
    let out = std::env::temp_dir().join(format!("camcraft-wire-review-solid-{}.nc", std::process::id()));
    let posted = posting::post_script(&world, &out, posting::builtin_post_text("Generic ISO Wire EDM").expect("registered"));
    let _ = std::fs::remove_file(&out);
    assert!(posted.is_ok(), "a row, not a refusal: {:?}", posted.err());
    // Drilled: the Ø8 at X-25 Y0 of Setup1, no start hole stated.
    let (w, mut h2) = doc(&[[-25.0, 0.0]], None);
    h2.execute(&w, SetStartHoles::new(&w, "Setup2", Vec::new()).expect("no start holes"));
    let mut wc = WireContourOp { tabs: None, capture: true, ..op() };
    wc.picks.start[0].xy = Point2::new(-25.0, 0.0);
    h2.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(wc)).expect("Punch1"));
    h2.execute(&w, GenerateOperation::new(&w, "Punch1").expect("generates"));
    assert!(rows(&w).is_empty(), "drilled: {:?}", rows(&w));
    // Set by hand: a start hole of the setup there, no drilling.
    h2.execute(&w, camcraft_app::commands::DeleteOperation::new(&w, "Drill1").expect("delete"));
    h2.execute(&w, SetStartHoles::new(&w, "Setup2", vec![StartHole { at: [-25.0, 0.0], made_by: None, legacy: false }]).expect("by hand"));
    assert!(rows(&w).is_empty(), "set by hand: {:?}", rows(&w));
    // Outside the stock: the start from the stock's edge.
    h.execute(&world, camcraft_app::commands::DeleteOperation::new(&world, "Punch1").expect("delete"));
    let mut wc = WireContourOp { tabs: None, capture: true, ..op() };
    wc.picks.start = vec![PathPick::xy(Point2::new(-31.5, 0.0))];
    h.execute(&world, CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(wc)).expect("Punch1"));
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("generates"));
    assert!(rows(&world).is_empty(), "outside the stock: {:?}", rows(&world));
}

/// A die opening of a plate model, the opening that this very cut makes
/// (third read): the plate is solid there until it is cut, so a start in
/// it with no hole registered or drilled is a Review row - the earlier
/// expectation (no row) was wrong. The program still posts.
#[test]
fn a_start_in_the_opening_being_cut_is_a_review_row() {
    let plate = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/agie/die-pair.obj");
    let script = include_str!("../../../examples/agie/die-pair.camscript").replace("examples/agie/die-pair.obj", plate);
    let at = script.find("cam.post(").expect("the example posts");
    let out = camcraft_app::script::run(&format!("{}cam.verify();", &script[..at]));
    let warnings = out.result["gate"]["warnings"].to_string();
    for op in ["DieL", "DieR"] {
        assert!(warnings.contains(&format!("{op}: no start hole is known")), "{op}: {warnings} / {:?}", out.errors);
    }
    assert_eq!(out.result["gate"]["ok"], serde_json::json!(true), "a row, not a refusal: {}", out.result["gate"]);
}

/// B5: a drilled hole that does not go through (to Z6 of the 12 mm part)
/// beside the tab is taken out at every height, on the safe side: the tab
/// it weakens at its depth is read as weakened through - refused.
#[test]
fn a_blind_hole_beside_the_tab_is_taken_out_on_the_safe_side() {
    let (w, mut h) = doc_with(&[[0.0, -14.05]], None, 6.0, true);
    h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(op())).expect("Punch1"));
    h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("generates"));
    let c = posting::wire_clause(&w);
    assert!(c.problems.iter().any(|p| p.starts_with("Punch1: wire slug:") && p.contains("the tabs do not hold it")), "{c:?}");
}

/// B5: a drilling whose holes cannot be placed (no toolpath yet) leaves the
/// plate unknown: the cut is refused by name, never certified.
#[test]
fn a_drilling_that_cannot_be_placed_leaves_the_tabs_not_judged() {
    let (w, mut h) = doc_with(&[[0.0, -14.05]], None, -3.0, false);
    h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(op())).expect("Punch1"));
    h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("generates"));
    let said = posting::wire_clause(&w).problems.join("\n");
    assert!(said.contains("Punch1") && said.contains("the plate is not judged: the holes of Drill1 cannot be placed"), "{said}");
}
