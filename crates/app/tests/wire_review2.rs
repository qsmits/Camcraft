//! The second read of the wire review, each point on its own case:
//! - 1: a typed start on the right hole of a symmetric pair in a turned
//!   setup is accepted (an exact fit wins over an old place).
//! - 2: an untied start hole saved by the earlier test version (no
//!   part-frame mark) in a turned setup is not used and stands for review.
//! - 3-6, one law: a wire threads only through a clear passage over the
//!   whole plate (a blind hole or a start on a hole's wall is not known);
//!   a spot takes its real cone, not the drill's full diameter; a cross
//!   drilling beside a tabbed cut is named as not placed; a start that
//!   overlaps the plate's edge is neither inside nor outside.
//!
//! The fixture's conditions are SYNTHETIC (invented numbers, #290 D10).
//! Gate map: covers app::operation::wire_verify (the start and tab laws),
//! app::project::setup_wire_dto and the wire posts' threading words.
//! Provenance: our own tests over our own synthetic fixture (the second
//! read's probes, kept).

use camcraft_app::commands::{AddTool, CreateOperation, EditOperationParams, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geo2d::Point2;
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{OpParams, SrcRef, WireContourOp};
use camcraft_app::path_picks::PathPick;
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_start_holes::StartHole;
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::f0_wire_review::{block, die, die_at, doc, doc_with, gate, machine, op, rows};

/// Every Review row of the wire cuts and the setups' start holes.
fn reviews(w: &World) -> Vec<String> {
    posting::verification_report(w).warnings.into_iter().filter(|g| g.kind.starts_with("wire_start")).map(|g| g.message).collect()
}

/// Every "part_frame" key out of a saved project (what the earlier test
/// version wrote).
fn strip(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(m) => {
            m.remove("part_frame");
            m.values_mut().for_each(strip);
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(strip),
        _ => {}
    }
}

/// 1: holes at part X10 Y5 and X-10 Y-5, the setup turned 180: each one's
/// place in the setup is the other's part numbers. The start typed on the
/// first hole's place here (X-10 Y-5) fits a hole exactly and is taken.
#[test]
fn the_right_hole_of_a_symmetric_pair_is_accepted() {
    let (w, mut h) = doc(&[[10.0, 5.0], [-10.0, -5.0]], Some([0.0, 0.0, 180.0]));
    die_at(&w, &mut h, [-10.0, -5.0]);
    assert!(posting::wire_clause(&w).problems.is_empty() && gate(&w).is_empty(), "{:?}", gate(&w));
}

/// 2: an untied hole stored by the earlier test version held the setup's
/// X Y. Opened now (no part-frame mark) in a turned setup, it is not taken
/// and stands for review by name; in a setup that does not turn the part
/// it is the same point, accepted and marked at the next save.
#[test]
fn a_start_hole_saved_by_the_earlier_test_version() {
    use camcraft_app::commands::setup_start_holes::SetStartHoles;
    use camcraft_app::operation::wire_defaults;
    for (angles, turned) in [(Some([0.0, 0.0, 180.0]), true), (None, false)] {
        let (w, mut h) = doc(&[[25.0, 15.0]], angles);
        h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![StartHole { at: [-10.0, -5.0], made_by: None, legacy: false }]).expect("hole"));
        let text = camcraft_app::project::save_text(&w).expect("save");
        assert!(text.contains("part_frame"), "a new record is marked: {text}");
        // The earlier test version wrote no mark.
        let mut v: serde_json::Value = serde_json::from_str(&text).expect("json");
        strip(&mut v);
        let old = v.to_string();
        assert!(!old.contains("part_frame"));
        let back = new_world();
        camcraft_app::project::open(&back, &old).expect("opens");
        let mut params = die();
        let took = wire_defaults::take_start_hole(&back, Some("Setup2"), "EDM-W025", &SrcRef::Entity("shape".into()), &mut params);
        let said = reviews(&back).join("\n");
        if turned {
            assert!(!took, "not used by the defaults");
            assert!(said.contains("start hole 1 was saved by an earlier test version: set its place again"), "{said}");
        } else {
            assert!(took && !said.contains("earlier test version"), "{said}");
            let again = camcraft_app::project::save_text(&back).expect("save");
            assert!(again.contains("part_frame"), "marked at the next save");
        }
    }
}

/// 3a: a blind hole (to Z6 of the 12 mm part) is no passage for the wire:
/// the start in it is in steel, a Review row.
#[test]
fn a_blind_hole_is_no_passage() {
    let (w, mut h) = doc_with(&[[10.0, 5.0]], None, 6.0, true);
    die_at(&w, &mut h, [10.0, 5.0]);
    assert!(rows(&w).iter().any(|m| m.contains("no start hole is known at X10.000 Y5.000")), "{:?}", rows(&w));
}

/// 3a: a start 3.95 mm from the centre of an 8 mm through hole leaves the
/// 0.125 mm wire 0.05 mm of room: it touches the wall, not known.
#[test]
fn a_start_on_a_holes_wall_is_no_passage() {
    use camcraft_app::commands::setup_start_holes::SetStartHoles;
    let (w, mut h) = doc(&[[10.0, 5.0]], None);
    h.execute(&w, SetStartHoles::new(&w, "Setup2", Vec::new()).expect("no start holes"));
    die_at(&w, &mut h, [13.95, 5.0]);
    assert!(rows(&w).iter().any(|m| m.contains("no start hole is known at X13.950 Y5.000")), "{:?}", rows(&w));
}

/// 3b: a 2 mm spot of the 8 mm drill at X0 Y-14.05 reaches Y-13.05 at
/// most; the steel between it and the tab's kerf (Y-10.33) is 2.7 mm.
/// The spot takes its cone, not an 8 mm hole: the tab holds.
#[test]
fn a_spot_takes_its_cone_not_the_drills_diameter() {
    let (w, mut h) = doc_with(&[[0.0, -14.05]], None, 6.0, false);
    let e = camcraft_app::model::find_by_name(&w, "Drill1").expect("drill");
    let mut p = camcraft_app::model::operation_of(&w, &e).expect("op").params;
    if let OpParams::Drill { cycle, bottom_z, .. } = &mut p {
        *cycle = CycleChoice::SpotTo { mouth_um: 2000 };
        *bottom_z = None;
    }
    h.execute(&w, EditOperationParams::new(&w, "Drill1", p).expect("spot"));
    h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("spots"));
    h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(op())).expect("Punch1"));
    h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("generates"));
    let c = posting::wire_clause(&w);
    assert!(c.problems.is_empty(), "{c:?}");
    assert!(c.line.is_some_and(|l| l.contains("Punch1 holds its slug by tabs")));
}

/// 3c: a cross drilling (its plunges run in X or Y) beside a tabbed cut
/// cannot be placed: named, the tab not certified.
#[test]
fn a_cross_drilling_is_named_as_not_placed() {
    use camcraft_app::drilling::CrossHole;
    use camcraft_app::geometry::Point3;
    let (w, mut h) = doc_with(&[[0.0, -14.05]], None, -3.0, false);
    let e = camcraft_app::model::find_by_name(&w, "Drill1").expect("drill");
    let mut p = camcraft_app::model::operation_of(&w, &e).expect("op").params;
    if let OpParams::Drill { holes, cross, .. } = &mut p {
        holes.clear();
        cross.push(CrossHole { origin: Point3::new(30.0, -14.05, 6.0), dir: Point3::new(-1.0, 0.0, 0.0), radius: 4.0, entry_d: 0.0, floor_d: -20.0, through: false });
    }
    h.execute(&w, EditOperationParams::new(&w, "Drill1", p).expect("cross"));
    h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(op())).expect("Punch1"));
    h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("generates"));
    let said = posting::wire_clause(&w).problems.join("\n");
    assert!(said.contains("the tabs are not judged: the holes of Drill1 cannot be placed"), "{said}");
}

/// 3d: the plate's edge at X-30, the start at X-30.01: the 0.125 mm wire
/// overlaps the plate by 0.115 mm. Neither inside nor outside: a Review
/// row says it touches the edge, and the program writes no edge words.
#[test]
fn a_start_on_the_plates_edge_is_neither() {
    use camcraft_app::post::{self, cnc};
    let world = new_world();
    let mut h = History::default();
    let m = parse_mch(&machine()).expect("mch");
    h.execute(&world, camcraft_app::commands::LoadMachine::new(&world, "wire-iso.mch".into(), Some(m)).expect("mount"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    h.execute(&world, ImportModel::from_mesh("shape", block()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, Location::default()).expect("stock"));
    let mut wc = WireContourOp { tabs: None, capture: true, ..op() };
    wc.picks.start = vec![PathPick::xy(Point2::new(-30.01, 0.0))];
    h.execute(&world, CreateOperation::new(&world, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(wc)).expect("Punch1"));
    h.execute(&world, GenerateOperation::new(&world, "Punch1").expect("generates"));
    assert!(reviews(&world).iter().any(|m| m.contains("the wire touches the edge of the plate at X-30.010 Y0.000")), "{:?}", reviews(&world));
    let mut v: serde_json::Value = serde_json::from_str(&machine()).expect("json");
    v["edm"]["awt"] = serde_json::json!(false);
    let manual = post::machine::mirror(&parse_mch(&v.to_string()).expect("mch"));
    let stream = cnc::serialize(&posting::stream_records(&world).expect("streams"));
    let cps = posting::builtin_post_text("Generic ISO Wire EDM").expect("registered");
    let text = post::engine::run(cps, &manual, &stream).expect("runs").program;
    assert!(!text.contains("OUTSIDE THE STOCK"), "no edge words:\n{text}");
}

/// The kinds of hole the property test drills.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Through,
    Blind,
    Spot,
    ByHand,
}

/// One case of the property test: a hole of `kind` at part `c` (Ø8), the
/// wire setup turned by `angles`, the start typed at `off` from where the
/// hole stands in the setup. Returns (no row and no refusal, the words).
fn one(kind: Kind, c: [f64; 2], angles: Option<[f64; 3]>, off: [f64; 2]) -> (bool, String) {
    use camcraft_app::commands::setup_start_holes::SetStartHoles;
    let (floor, spot) = match kind {
        Kind::Through | Kind::ByHand => (-3.0, false),
        Kind::Blind => (6.0, false),
        Kind::Spot => (6.0, true),
    };
    let (w, mut h) = doc_with(&[c], angles, floor, !spot);
    if spot {
        let e = camcraft_app::model::find_by_name(&w, "Drill1").expect("drill");
        let mut p = camcraft_app::model::operation_of(&w, &e).expect("op").params;
        if let OpParams::Drill { cycle, bottom_z, .. } = &mut p {
            *cycle = CycleChoice::SpotTo { mouth_um: 2000 };
            *bottom_z = None;
        }
        h.execute(&w, EditOperationParams::new(&w, "Drill1", p).expect("spot"));
        h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("spots"));
    }
    if matches!(kind, Kind::ByHand) {
        h.execute(&w, camcraft_app::commands::DeleteOperation::new(&w, "Drill1").expect("no drilling"));
        h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![StartHole { at: c, made_by: None, legacy: false }]).expect("by hand"));
    }
    // Where the hole stands in the setup, by its own small calculation.
    let [a, _, z] = angles.unwrap_or([0.0; 3]);
    let flipped = a == 180.0;
    let (s, co) = z.to_radians().sin_cos();
    let (x, y) = if flipped { (c[0], -c[1]) } else { (c[0] * co - c[1] * s, c[0] * s + c[1] * co) };
    let pick = [x + off[0], y + off[1]];
    die_at(&w, &mut h, pick);
    let refused = !posting::wire_clause(&w).problems.is_empty();
    let unknown = rows(&w).iter().any(|m| m.contains("no start hole is known"));
    (!refused && !unknown, format!("{:?} {:?}", posting::wire_clause(&w).problems, rows(&w)))
}

/// Second read: a small property test with a fixed seed. Random holes
/// (through, blind, spot, set by hand) in setups turned 0, 90, 180, 270
/// and flipped, a start typed on each hole and beside it. An independent
/// calculation says what a wire can thread through: a through Ø8 hole
/// with the 0.125 mm wire and its 0.02 mm margin clear of the wall, or the
/// very point of a hole set by hand. The right point is accepted; a wrong
/// one, or one in solid steel, is never silent (a row or a refusal).
#[test]
fn a_typed_start_is_accepted_only_on_a_passage() {
    let mut seed: u64 = 0x5eed_8347;
    let mut next = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
    };
    let setups = [None, Some([0.0, 0.0, 90.0]), Some([0.0, 0.0, 180.0]), Some([0.0, 0.0, 270.0]), Some([180.0, 0.0, 0.0])];
    for (i, kind) in [Kind::Through, Kind::Blind, Kind::Spot, Kind::ByHand].into_iter().enumerate() {
        for (j, angles) in setups.into_iter().enumerate() {
            // A hole well inside the 20 mm wide die in every turn.
            let c = [next(-5.0, 5.0), next(-4.0, 4.0)];
            let off = [[0.0, 0.0], [3.95, 0.0], [next(0.3, 3.0), 0.0]][(i + j) % 3];
            let d = off[0].hypot(off[1]);
            let want = match kind {
                Kind::Through => d + 0.125 + 0.02 <= 4.0,
                Kind::ByHand => d <= 0.01,
                Kind::Blind | Kind::Spot => false,
            };
            let (clear, said) = one(kind, c, angles, off);
            assert_eq!(clear, want, "{kind:?} at {c:?}, setup {angles:?}, {off:?} off the hole: {said}");
        }
    }
}

/// 7: the line under the Start row never contradicts the row. A setup
/// turned 180 with one tied hole in the die: the row names it with the
/// point to type (X-10 Y-5), and no line says that none stands inside. A
/// setup whose only hole stands outside the die: the line stays.
#[test]
fn the_start_rows_lines_agree() {
    use camcraft_app::operation::{wire_defaults, WireSide};
    let src = SrcRef::Entity("shape".into());
    let OpParams::WireContour(wc) = die() else { panic!("a wire contour") };
    let (w, _) = doc(&[[10.0, 5.0]], Some([0.0, 0.0, 180.0]));
    let profile = wire_defaults::profile(&w, Some("Setup2"), "EDM-W025", &src, &wc).expect("the profile");
    let named = wire_defaults::turned_drilled_on_side(&w, Some("Setup2"), WireSide::Die, &profile).join("\n");
    assert!(named.contains("start hole 1, Drill1 of Setup1") && named.contains("X-10.000 Y-5.000"), "{named}");
    assert_eq!(wire_defaults::none_on_side_said(&w, Some("Setup2"), WireSide::Die, &profile), None);
    let (w, _) = doc(&[[25.0, 15.0]], None);
    let profile = wire_defaults::profile(&w, Some("Setup2"), "EDM-W025", &src, &wc).expect("the profile");
    let line = wire_defaults::none_on_side_said(&w, Some("Setup2"), WireSide::Die, &profile).unwrap_or_default();
    assert!(line.starts_with("no start hole of Setup2 stands inside the profile"), "{line}");
}
