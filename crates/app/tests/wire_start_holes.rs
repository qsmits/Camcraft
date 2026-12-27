//! #3183: the start of a Wire Contour against the holes that are known in its
//! plate. A start in the stock on no known hole, or on the edge of the plate,
//! is a warning of the post gate and the post still writes; a start on a tied
//! hole that is not made is refused; in a setup that turns the part, a start on
//! the part-frame numbers of a hole is refused and one on the hole is not.
//! The fixture's conditions are SYNTHETIC (invented numbers, #290 D10).
//!
//! Gate map: covers app::start_hole_tie, app::operation (wire_verify), app::posting.
//! Provenance: our own tests over our own synthetic fixture.

use flecs_ecs::prelude::World;

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::commands::{
    AddTool, AlignPartToSetup, CreateOperation, CreateSetup, DeleteOperation, GenerateOperation, History, ImportModel, LoadMachine, SetSetupMachine,
    SetSetupStockSource, SetStock,
};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::wire_verify::{START_EDGE, START_UNKNOWN};
use camcraft_app::operation::{Height, OpParams, SrcRef, WireContourOp, WireSide};
use camcraft_app::path_picks::{PathPick, PathPicks};
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_start_holes::{HoleTie, StartHole};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;

const FIXTURE: &str = include_str!("edm/wire-iso-fixture.mch");

/// A block of 40 x 20 x 12 about X0 Y0 in a plate of 60 x 40 x 12.
fn shape(world: &World, h: &mut History) {
    h.execute(world, ImportModel::from_mesh("shape", cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, 12.0))));
    h.execute(world, SetStock::new(world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, Location::default()).expect("stock"));
}

fn cut(side: WireSide, start: [f64; 2]) -> OpParams {
    OpParams::WireContour(WireContourOp {
        overlap: 0.0,
        lead_arc_radius: None,
        compensation: Default::default(),
        top_z: Height::fixed(12.0),
        bottom_z: Height::fixed(0.0),
        condition: "C110".into(),
        side,
        picks: PathPicks { start: vec![PathPick::xy(Point2::new(start[0], start[1]))], exit: Vec::new(), tabs: Vec::new() },
        tabs: None,
        capture: true,
        both_pieces_restrained: false,
        stock_centered_in_xy_travel: false,
        taper_deg: 0.0,
        four_axis: None,
        burnout: None,
        clearance: camcraft_app::operation::DEFAULT_CLEARANCE,
        skims: Vec::new(),
        sharp_corners: true,
    })
}

/// "Wire1", generated.
fn wire(w: &World, h: &mut History, side: WireSide, start: [f64; 2]) {
    h.execute(w, CreateOperation::new(w, "Wire1", "EDM-W025", SrcRef::Entity("shape".into()), cut(side, start)).expect("Wire1"));
    h.execute(w, GenerateOperation::new(w, "Wire1").expect("generates"));
}

/// Setup1 drills at `at` (part X Y) with an 8 mm drill to `floor`. Setup2 is the
/// wire setup on a block of its own, the part turned by `angles` there. No start
/// hole is stated.
fn drilled(at: &[[f64; 2]], floor: f64, angles: [f64; 3]) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    shape(&world, &mut h);
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0800").expect("a drill").1;
    h.execute(&world, AddTool::new(&world, "DR-0800", t).expect("drill"));
    let holes = at.iter().map(|p| Hole { xy: Point2::new(p[0], p[1]), radius: 4.0, entry_z: 12.0, floor_z: floor, through: floor < 0.0, stepped: false }).collect();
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
    h.execute(&world, GenerateOperation::new(&world, "Drill1").expect("drills"));
    h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
    h.execute(&world, SetSetupMachine::new(&world, "Setup2", Some(("wire-iso.mch".into(), Some(parse_mch(FIXTURE).expect("mch"))))).expect("wire machine"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    if angles != [0.0; 3] {
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", angles).expect("turn"));
    }
    if let Ok(own) = SetSetupStockSource::new(&world, "Setup2", StockSource::Own) {
        h.execute(&world, own);
    }
    (world, h)
}

fn tied(at: [f64; 2]) -> StartHole {
    StartHole { at, made_by: Some(HoleTie { op: "Drill1".into(), at }) }
}

/// Why the post refuses the wire cut.
fn refused(w: &World) -> Vec<String> {
    posting::wire_clause(w).problems
}

/// The start warnings of the post gate: the kind and the words.
fn warned(w: &World) -> Vec<(&'static str, String)> {
    posting::verification_report(w).warnings.into_iter().filter(|g| [START_UNKNOWN, START_EDGE].contains(&g.kind)).map(|g| (g.kind, g.message)).collect()
}

/// (Degrees about X, Y, Z), and where a hole at X10 Y5 of the part stands then.
const TURNS: [([f64; 3], [f64; 2]); 4] =
    [([0.0, 0.0, 180.0], [-10.0, -5.0]), ([0.0, 0.0, 90.0], [-5.0, 10.0]), ([180.0, 0.0, 0.0], [10.0, -5.0]), ([0.0, 180.0, 0.0], [-10.0, 5.0])];

#[test]
fn in_a_turned_setup_the_start_belongs_on_the_hole_and_not_on_its_part_numbers() {
    for (angles, here) in TURNS {
        for tie in [true, false] {
            let (w, mut h) = drilled(&[[10.0, 5.0]], -3.0, angles);
            let hole = if tie { tied([10.0, 5.0]) } else { StartHole { at: [10.0, 5.0], made_by: None } };
            h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![hole]).expect("the start hole"));
            let back = camcraft_app::start_hole_tie::in_part(&w, Some("Setup2"), here).expect("a level part");
            assert!((back[0] - 10.0).hypot(back[1] - 5.0) < 1e-6, "{angles:?}: {here:?} reads back as {back:?}");
            wire(&w, &mut h, WireSide::Die, here);
            assert!(refused(&w).is_empty() && warned(&w).is_empty(), "{angles:?}, on the hole: {:?} {:?}", refused(&w), warned(&w));
            h.execute(&w, DeleteOperation::new(&w, "Wire1").expect("delete"));
            wire(&w, &mut h, WireSide::Die, [10.0, 5.0]);
            let said = refused(&w).join("\n");
            let place = format!("it stands at X{:.3} Y{:.3} here", here[0], here[1]);
            assert!(said.contains("this start stands where the part has start hole 1") && said.contains(&place), "{angles:?}, on the part numbers: {said}");
        }
    }
}

/// Two holes that change places under the turn: the start is on one of them.
#[test]
fn a_symmetric_pair_is_not_read_as_an_old_place() {
    let (w, mut h) = drilled(&[[10.0, 5.0], [-10.0, -5.0]], -3.0, [0.0, 0.0, 180.0]);
    h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![tied([10.0, 5.0]), tied([-10.0, -5.0])]).expect("both"));
    wire(&w, &mut h, WireSide::Die, [10.0, 5.0]);
    assert!(refused(&w).is_empty() && warned(&w).is_empty(), "{:?} {:?}", refused(&w), warned(&w));
}

/// The hole on the start is not registered: the drilling itself is the passage.
#[test]
fn an_unregistered_drilled_hole_under_the_start_is_a_hole() {
    let (w, mut h) = drilled(&[[10.0, 5.0], [-10.0, -5.0]], -3.0, [0.0, 0.0, 180.0]);
    h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![tied([10.0, 5.0])]).expect("one of them"));
    wire(&w, &mut h, WireSide::Die, [10.0, 5.0]);
    assert!(refused(&w).is_empty() && warned(&w).is_empty(), "{:?} {:?}", refused(&w), warned(&w));
}

#[test]
fn a_part_on_its_side_has_no_start_hole_of_its_top_face() {
    let (w, mut h) = drilled(&[[10.0, 5.0]], -3.0, [90.0, 0.0, 0.0]);
    h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![StartHole { at: [10.0, 5.0], made_by: None }]).expect("a hole"));
    let placed = camcraft_app::start_hole_tie::placed(&w, Some("Setup2"));
    assert!(placed.len() == 1 && placed[0].xy.is_none(), "{placed:?}");
}

/// The drilling goes: the start on its tied hole is refused by name. When the
/// start hole goes too, the start is one in solid steel: a warning.
#[test]
fn a_start_on_a_hole_that_is_not_made_is_refused() {
    let (w, mut h) = drilled(&[[10.0, 5.0]], -3.0, [0.0; 3]);
    h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![tied([10.0, 5.0])]).expect("tied"));
    wire(&w, &mut h, WireSide::Die, [10.0, 5.0]);
    assert!(refused(&w).is_empty() && warned(&w).is_empty(), "{:?} {:?}", refused(&w), warned(&w));
    h.execute(&w, DeleteOperation::new(&w, "Drill1").expect("delete"));
    let said = refused(&w).join("\n");
    assert!(said.contains("the hole operation 'Drill1' is gone"), "{said}");
    h.execute(&w, SetStartHoles::new(&w, "Setup2", Vec::new()).expect("cleared"));
    assert!(refused(&w).is_empty(), "{:?}", refused(&w));
    assert_eq!(warned(&w), [(START_UNKNOWN, "Wire1: no start hole is known at X10.000 Y5.000: make sure that it is drilled".to_owned())]);
    // Set by hand: the user says that a hole is there.
    h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![StartHole { at: [10.0, 5.0], made_by: None }]).expect("by hand"));
    assert!(warned(&w).is_empty(), "{:?}", warned(&w));
}

/// A drilling that is no way through for the wire is no passage: a blind one,
/// one whose point only just comes out, and a start on the wall of the hole.
#[test]
fn a_hole_without_room_for_the_wire_is_no_passage() {
    for (floor, start, clear) in [(-3.0, [10.0, 5.0], true), (6.0, [10.0, 5.0], false), (-0.05, [10.0, 5.0], false), (-3.0, [13.95, 5.0], false)] {
        let (w, mut h) = drilled(&[[10.0, 5.0]], floor, [0.0; 3]);
        wire(&w, &mut h, WireSide::Die, start);
        assert_eq!(warned(&w).is_empty(), clear, "floor {floor}, start {start:?}: {:?}", warned(&w));
        assert!(refused(&w).is_empty(), "a warning, not a refusal: {:?}", refused(&w));
    }
}

/// One machine, no drilling: solid steel, the edge of the plate, the air.
#[test]
fn a_start_in_solid_steel_or_on_the_edge_warns_and_the_post_still_writes() {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, LoadMachine::new(&world, "wire-iso.mch".into(), Some(parse_mch(FIXTURE).expect("mch"))).expect("mount"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    shape(&world, &mut h);
    // The plate ends at X-30; the wire of 0.25 with its margin needs 0.145.
    for (x, want) in [(-23.0, Some(START_UNKNOWN)), (-29.99, Some(START_UNKNOWN)), (-30.01, Some(START_EDGE)), (-30.14, Some(START_EDGE)), (-30.15, None), (-31.5, None)] {
        wire(&world, &mut h, WireSide::Punch, [x, 0.0]);
        assert_eq!(warned(&world).first().map(|w| w.0), want, "X{x}: {:?}", warned(&world));
        let out = std::env::temp_dir().join(format!("camcraft-wire-start-{}.nc", std::process::id()));
        let posted = posting::post_script(&world, &out, posting::builtin_post_text("Generic ISO Wire EDM").expect("registered"));
        let _ = std::fs::remove_file(&out);
        assert!(posted.is_ok(), "X{x}: {:?}", posted.err());
        h.execute(&world, DeleteOperation::new(&world, "Wire1").expect("delete"));
    }
}

/// The plate is solid where this very cut makes the opening of the part, so an
/// opening of the model there is no hole.
#[test]
fn a_start_in_the_opening_being_cut_warns() {
    let plate = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/agie/die-pair.obj");
    let script = include_str!("../../../examples/agie/die-pair.camscript").replace("examples/agie/die-pair.obj", plate);
    let at = script.find("cam.post(").expect("the example posts");
    let out = camcraft_app::script::run(&format!("{}cam.verify();", &script[..at]));
    let warnings = out.result["gate"]["warnings"].to_string();
    for op in ["DieL", "DieR"] {
        assert!(warnings.contains(&format!("{op}: no start hole is known")), "{op}: {warnings} / {:?}", out.errors);
    }
    assert_eq!(out.result["gate"]["ok"], serde_json::json!(true), "a warning, not a refusal: {}", out.result["gate"]);
}

/// A drilling whose stock this setup takes over is still refused, as before: the
/// wire laws do not read what the drill left.
#[test]
fn a_carried_stock_behind_a_drilling_stays_refused() {
    let (w, mut h) = drilled(&[[10.0, 5.0]], -3.0, [0.0; 3]);
    h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![tied([10.0, 5.0])]).expect("tied"));
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", StockSource::FromPrevious).expect("carried"));
    wire(&w, &mut h, WireSide::Die, [10.0, 5.0]);
    let said = refused(&w).join("\n");
    assert!(said.contains("cannot judge the stock left by earlier") && said.contains("'Drill1' in setup 'Setup1'"), "{said}");
}
