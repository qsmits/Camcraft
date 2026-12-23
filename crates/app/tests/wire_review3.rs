//! The third read of the wire review:
//! - F6: of two opposite through holes only one is registered; the setup
//!   is turned 180. A start typed on the other, real hole is accepted (a
//!   drilled passage stands there); a stale start inside a modeled die
//!   opening with no hole there stays refused.
//! - R6: a drilling goes through only when it goes through the stock the
//!   wire setup cuts (a blank thicker than the part is not), and a spot's
//!   depth is read from the drilling's own top (a taller part elsewhere
//!   does not make it an 8 mm hole).
//! - The opening this very cut makes is no passage: a start in it with no
//!   hole is a Review row; a start in another opening is not.
//!
//! The fixture's conditions are SYNTHETIC (invented numbers, #290 D10).
//! Gate map: covers app::start_hole_tie (goes_through, the reach) and
//! app::operation::wire_verify (the start and passage laws).
//! Provenance: our own tests over our own synthetic fixture.

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, History, ImportModel, SetSetupMachine, SetStock};
use camcraft_app::drilling::CycleChoice;
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle};
use camcraft_app::machine::parse_mch;
use camcraft_app::operation::{FeatureSel, GeoSel, OpParams, SrcRef, WireContourOp, WireSide};
use camcraft_app::path_picks::PathPick;
use camcraft_app::posting;
use camcraft_app::schema::Location;
use camcraft_app::setup_start_holes::{HoleTie, StartHole};
use camcraft_app::stock::StockShape;
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

use super::f0_wire_review::{die_at, doc, doc_with, gate, machine, op, rows};

/// F6: holes at part X10 Y5 and X-10 Y-5, only X-10 Y-5 registered, the
/// setup turned 180. The start typed at X-10 Y-5 stands on the OTHER real
/// hole (part X10 Y5), drilled through: accepted, not read as the
/// registered hole's old place.
#[test]
fn a_start_on_the_unregistered_opposite_hole_is_accepted() {
    for angles in [[0.0, 0.0, 180.0], [180.0, 0.0, 0.0], [0.0, 180.0, 0.0]] {
        let (w, mut h) = doc(&[[10.0, 5.0], [-10.0, -5.0]], Some(angles));
        let p = [-10.0, -5.0];
        h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![StartHole { at: p, made_by: Some(HoleTie { op: "Drill1".into(), at: p }), legacy: false }]).expect("one"));
        // Where part X10 Y5 stands in the setup.
        let at = camcraft_app::start_hole_tie::in_setup(&w, Some("Setup2"), [10.0, 5.0]).expect("placed");
        die_at(&w, &mut h, at);
        assert!(posting::wire_clause(&w).problems.is_empty() && gate(&w).is_empty(), "{angles:?}: {:?}", gate(&w));
    }
}

/// A 60 x 40 x 12 plate with a 20 x 10 opening at its middle.
fn plate_with_opening() -> Mesh {
    let o = [(-30.0, -20.0), (30.0, -20.0), (30.0, 20.0), (-30.0, 20.0)];
    let i = [(-10.0, -5.0), (10.0, -5.0), (10.0, 5.0), (-10.0, 5.0)];
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut f = Vec::new();
    for k in 0..4 {
        let (a, b, c, d) = (o[k], o[(k + 1) % 4], i[(k + 1) % 4], i[k]);
        f.push(Triangle::new(p(a, 12.0), p(b, 12.0), p(c, 12.0)));
        f.push(Triangle::new(p(a, 12.0), p(c, 12.0), p(d, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(c, 0.0), p(b, 0.0)));
        f.push(Triangle::new(p(a, 0.0), p(d, 0.0), p(c, 0.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 0.0), p(b, 12.0)));
        f.push(Triangle::new(p(a, 0.0), p(b, 12.0), p(a, 12.0)));
        let (u, v) = (i[k], i[(k + 1) % 4]);
        f.push(Triangle::new(p(v, 0.0), p(u, 0.0), p(u, 12.0)));
        f.push(Triangle::new(p(v, 0.0), p(u, 12.0), p(v, 12.0)));
    }
    Mesh::from_facets(f)
}

/// The plate with its opening on the wire machine (one setup, or a second
/// one turned by `angles` with its own stock), the die "Die1" cutting the
/// opening's rim, its start typed at `start`; with `hole`, a start hole set
/// by hand at that part point. `outer`: the die cuts the plate's outer rim
/// instead (the opening is then another opening than this cut's).
fn opening_die(angles: Option<[f64; 3]>, hole: Option<[f64; 2]>, start: [f64; 2]) -> World {
    opening_die_on(angles, hole, start, false)
}

fn opening_die_on(angles: Option<[f64; 3]>, hole: Option<[f64; 2]>, start: [f64; 2], outer: bool) -> World {
    use camcraft_app::geometry::feature;
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", plate_with_opening()));
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 12.0 }, Location::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("Setup1"));
    h.execute(&world, SetSetupMachine::new(&world, "Setup1", Some(("wire-iso.mch".into(), Some(parse_mch(&machine()).expect("mch"))))).expect("wire machine"));
    h.execute(&world, AddTool::new(&world, "EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)).expect("wire"));
    let mut setup = "Setup1";
    if let Some(a) = angles {
        h.execute(&world, CreateSetup::new(&world, None, Some("Setup1")).expect("Setup2"));
        h.execute(&world, AlignPartToSetup::angles(&world, "Setup2", a).expect("turn"));
        h.execute(&world, camcraft_app::commands::SetSetupStockSource::new(&world, "Setup2", camcraft_app::setup_stock::StockSource::Own).expect("own stock"));
        setup = "Setup2";
    }
    if let Some(at) = hole {
        h.execute(&world, SetStartHoles::new(&world, setup, vec![StartHole { at, made_by: None, legacy: false }]).expect("by hand"));
    }
    let e = camcraft_app::model::find_by_name(&world, "plate").expect("model");
    let f = camcraft_app::model::features_of(&world, &e).expect("features");
    // The rim's chains (a sharp corner ends a chain): every chain of the top
    // face that lies on the chosen rectangle.
    let rim: Vec<GeoSel> = feature::chains(&f)
        .into_iter()
        .filter(|c| {
            let pts = feature::chain_points(&f, c);
            pts.len() >= 2
                && pts.iter().all(|q| {
                    let on = if outer {
                        (q[0].abs() - 30.0).abs() < 1e-9 || (q[1].abs() - 20.0).abs() < 1e-9
                    } else {
                        ((q[0].abs() - 10.0).abs() < 1e-9 && q[1].abs() <= 5.0 + 1e-9) || ((q[1].abs() - 5.0).abs() < 1e-9 && q[0].abs() <= 10.0 + 1e-9)
                    };
                    on && (q[2] - 12.0).abs() < 1e-9
                })
        })
        .map(|c| GeoSel { entity: "plate".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!rim.is_empty(), "the rim's chains");
    let mut wc = WireContourOp { side: WireSide::Die, capture: true, tabs: None, ..op() };
    wc.picks.start = vec![PathPick::xy(Point2::new(start[0], start[1]))];
    let src = SrcRef::Selection(rim);
    h.execute(&world, CreateOperation::new(&world, "Die1", "EDM-W025", src, OpParams::WireContour(wc)).expect("Die1"));
    h.execute(&world, GenerateOperation::new(&world, "Die1").expect("generates"));
    world
}

/// The opening this very cut makes is solid stock until it is cut: a start
/// in it with nothing drilled or registered is a Review row, and the post
/// still writes. A start hole set there makes it known.
#[test]
fn the_opening_being_cut_is_no_passage() {
    let w = opening_die(None, None, [2.0, 1.0]);
    assert!(rows(&w).iter().any(|m| m.contains("Die1: no start hole is known at X2.000 Y1.000")), "{:?}", rows(&w));
    assert!(posting::wire_clause(&w).problems.is_empty(), "a row, not a refusal");
    let w = opening_die(None, Some([2.0, 1.0]), [2.0, 1.0]);
    assert!(rows(&w).is_empty(), "registered: {:?}", rows(&w));
    // The plate's outer rim cut, the start in the opening: another opening
    // than this cut's, clear through the plate - known.
    let w = opening_die_on(None, None, [2.0, 1.0], true);
    assert!(!rows(&w).iter().any(|m| m.contains("no start hole is known")), "another opening: {:?}", rows(&w));
}

/// F6, the other side: a stale start - on the part numbers of a start
/// hole and not where it stands in this turned setup - inside the modeled
/// die opening, with no hole there, stays refused: the opening is no
/// passage for the old-place test.
#[test]
fn a_stale_start_in_the_modeled_opening_stays_refused() {
    let w = opening_die(Some([0.0, 0.0, 180.0]), Some([3.0, 2.0]), [3.0, 2.0]);
    let said = posting::wire_clause(&w).problems.join("\n");
    assert!(said.contains("Die1") && said.contains("not where it stands in this turned setup"), "{said}");
}

/// R6: the part is 12 mm, the wire setup cuts a blank 16 mm high (4 mm
/// under the part); the Ø8 drill's point ends at Z-3, so 1 mm of the blank
/// stays under it. Not gone through: the start there is a Review row.
#[test]
fn a_hole_that_does_not_go_through_the_blank_is_no_passage() {
    let (w, mut h) = doc_with(&[[10.0, 5.0]], None, -3.0, true);
    h.execute(&w, SetStartHoles::new(&w, "Setup2", Vec::new()).expect("no start holes"));
    if let Ok(c) = camcraft_app::commands::SetSetupStockSource::new(&w, "Setup2", camcraft_app::setup_stock::StockSource::Own) {
        h.execute(&w, c);
    }
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 40.0, dz: 16.0 }, Location { pos: Point3::new(0.0, 0.0, -4.0), ..Location::default() }).expect("blank"));
    die_at(&w, &mut h, [10.0, 5.0]);
    assert!(rows(&w).iter().any(|m| m.contains("no start hole is known at X10.000 Y5.000")), "{:?}", rows(&w));
}

/// R6: a 2 mm spot beside the tab, and a taller part elsewhere in the job
/// (to Z15). The spot's depth is read from its own top: a Ø2 cone, the
/// tab holds - not an 8 mm hole read from the taller part's top.
#[test]
fn a_spot_beside_a_taller_part_stays_a_cone() {
    let (w, mut h) = doc_with(&[[0.0, -14.05]], None, 6.0, false);
    let e = camcraft_app::model::find_by_name(&w, "Drill1").expect("drill");
    let mut p = camcraft_app::model::operation_of(&w, &e).expect("op").params;
    if let OpParams::Drill { cycle, bottom_z, .. } = &mut p {
        *cycle = CycleChoice::SpotTo { mouth_um: 2000 };
        *bottom_z = None;
    }
    h.execute(&w, EditOperationParams::new(&w, "Drill1", p).expect("spot"));
    let tall = |(x, y): (f64, f64)| Point3::new(100.0 + x, y, 0.0);
    let mut f = Vec::new();
    for (a, b) in [((0.0, 0.0), (5.0, 0.0)), ((5.0, 0.0), (5.0, 5.0)), ((5.0, 5.0), (0.0, 5.0)), ((0.0, 5.0), (0.0, 0.0))] {
        let (a0, b0) = (tall(a), tall(b));
        let (a1, b1) = (Point3::new(a0.x, a0.y, 15.0), Point3::new(b0.x, b0.y, 15.0));
        f.push(Triangle::new(a0, b0, b1));
        f.push(Triangle::new(a0, b1, a1));
    }
    f.push(Triangle::new(tall((0.0, 0.0)), tall((5.0, 5.0)), tall((5.0, 0.0))));
    f.push(Triangle::new(tall((0.0, 0.0)), tall((0.0, 5.0)), tall((5.0, 5.0))));
    let top = |x: f64, y: f64| Point3::new(100.0 + x, y, 15.0);
    f.push(Triangle::new(top(0.0, 0.0), top(5.0, 0.0), top(5.0, 5.0)));
    f.push(Triangle::new(top(0.0, 0.0), top(5.0, 5.0), top(0.0, 5.0)));
    h.execute(&w, ImportModel::from_mesh("tall", Mesh::from_facets(f)));
    h.execute(&w, GenerateOperation::new(&w, "Drill1").expect("spots"));
    h.execute(&w, CreateOperation::new(&w, "Punch1", "EDM-W025", SrcRef::Entity("shape".into()), OpParams::WireContour(op())).expect("Punch1"));
    h.execute(&w, GenerateOperation::new(&w, "Punch1").expect("generates"));
    let c = posting::wire_clause(&w);
    assert!(c.problems.is_empty(), "{c:?}");
}

/// The property test's new shapes (third read), fixed seed, each setup
/// turned 0, 90, 180, 270 and flipped: an unregistered opposite hole is
/// accepted at its own place; a through hole in a blank 4 mm thicker than
/// the part is no passage (a row). Checked against the own calculation of
/// where the hole stands (rotation about Z, or the flip about X).
#[test]
fn the_new_shapes_hold_in_every_turn() {
    let mut seed: u64 = 0x5eed_0006;
    let mut next = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
    };
    let setups = [None, Some([0.0, 0.0, 90.0]), Some([0.0, 0.0, 180.0]), Some([0.0, 0.0, 270.0]), Some([180.0, 0.0, 0.0])];
    let place = |c: [f64; 2], angles: Option<[f64; 3]>| {
        let [a, _, z] = angles.unwrap_or([0.0; 3]);
        if a == 180.0 {
            return [c[0], -c[1]];
        }
        let (s, co) = z.to_radians().sin_cos();
        [c[0] * co - c[1] * s, c[0] * s + c[1] * co]
    };
    for angles in setups {
        let c = [next(2.0, 5.0), next(1.0, 4.0)];
        let other = [-c[0], -c[1]];
        // Opposite holes, only `other` registered; the start on `c`.
        let (w, mut h) = doc(&[c, other], angles);
        h.execute(&w, SetStartHoles::new(&w, "Setup2", vec![StartHole { at: other, made_by: Some(HoleTie { op: "Drill1".into(), at: other }), legacy: false }]).expect("one"));
        die_at(&w, &mut h, place(c, angles));
        assert!(gate(&w).is_empty() && !rows(&w).iter().any(|m| m.contains("no start hole is known")), "{angles:?} {c:?}: {:?} {:?}", gate(&w), rows(&w));
        // A blank 4 mm under the part: the 8 mm hole to Z-3 is not through it.
        let (w, mut h) = doc_with(&[c], angles, -3.0, true);
        h.execute(&w, SetStartHoles::new(&w, "Setup2", Vec::new()).expect("none"));
        if let Ok(c) = camcraft_app::commands::SetSetupStockSource::new(&w, "Setup2", camcraft_app::setup_stock::StockSource::Own) {
            h.execute(&w, c);
        }
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 40.0, dz: 16.0 }, Location { pos: Point3::new(0.0, 0.0, -4.0), ..Location::default() }).expect("blank"));
        die_at(&w, &mut h, place(c, angles));
        assert!(rows(&w).iter().any(|m| m.contains("no start hole is known")), "{angles:?} {c:?}: {:?}", rows(&w));
    }
}
