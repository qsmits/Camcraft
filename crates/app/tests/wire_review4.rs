//! The way-through law of a drilled start hole (walk road s-b4): a drilled
//! hole is a way through for the wire when at every height of the stock
//! that the wire setup cuts its real section - the cone of the drill's
//! point included - leaves the wire's radius and 0.02 mm. A hole that is
//! not says so on the Start holes row, with what helps; never an empty row.
//!
//! The fixture's conditions are SYNTHETIC (invented numbers, #290 D10).
//! Gate map: covers app::start_hole_tie (short_of, sources, not_through,
//! made) and the drilled passage of app::operation::wire_verify.
//! Provenance: our own tests over our own synthetic fixture.

use camcraft_app::commands::setup_start_holes::SetStartHoles;
use camcraft_app::commands::{History, SetStock};
use camcraft_app::geometry::Point3;
use camcraft_app::schema::Location;
use camcraft_app::setup_start_holes::{HoleTie, StartHole};
use camcraft_app::start_hole_tie::{self as tie, DrilledHole};
use camcraft_app::stock::StockShape;
use flecs_ecs::prelude::World;

use super::f0_wire_review::{die_at, doc_with, rows};

/// The plate (60 x 40 x 12, Z0..12) with an 8 mm hole at X10 Y5 drilled by
/// Drill1 to `floor`, turned by `angles` in Setup2, no start hole stated;
/// and the hole as drilled.
fn drilled(floor: f64, angles: Option<[f64; 3]>) -> (World, History, DrilledHole) {
    let (w, mut h) = doc_with(&[[10.0, 5.0]], angles, floor, true);
    h.execute(&w, SetStartHoles::new(&w, "Setup2", Vec::new()).expect("no start holes"));
    if let Ok(c) = camcraft_app::commands::SetSetupStockSource::new(&w, "Setup2", camcraft_app::setup_stock::StockSource::Own) {
        h.execute(&w, c);
    }
    let e = camcraft_app::model::find_by_name(&w, "Drill1").expect("drill");
    let hole = tie::drilled_by(&w, "Drill1", &e).into_iter().next().expect("one hole");
    (w, h, hole)
}

/// Setup2's stock: 2 mm round the part's sides, from `bottom` to Z12.
fn stock_down_to(w: &World, h: &mut History, bottom: f64) {
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 64.0, dy: 44.0, dz: 12.0 - bottom }, Location { pos: Point3::new(0.0, 0.0, bottom), ..Location::default() }).expect("stock"));
}

/// Road s-b4, with the defaults: the 8 mm drill's full diameter goes 1 mm
/// under the part, the stock 2 mm under it, so the point's tip is past the
/// stock's bottom and the hole is about 4.6 mm wide there. A way through:
/// "Take 1 drilled hole" is offered, nothing is said against it, and a
/// start on it is known.
#[test]
fn the_point_of_a_drill_past_the_bottom_is_a_way_through() {
    let (w, mut h, hole) = drilled(-3.4, None);
    let full = hole.run[0] + hole.point;
    stock_down_to(&w, &mut h, full - 1.0);
    assert_eq!(tie::sources(&w, "Setup2").len(), 1, "{hole:?} / {:?}", tie::not_through(&w, "Setup2"));
    assert!(tie::not_through(&w, "Setup2").is_empty(), "{:?}", tie::not_through(&w, "Setup2"));
    die_at(&w, &mut h, [10.0, 5.0]);
    assert!(!rows(&w).iter().any(|m| m.contains("no start hole is known")), "{:?}", rows(&w));
}

/// The tip exactly on the stock's bottom: nothing left for the wire there,
/// said on the row with what helps; not offered.
#[test]
fn a_tip_on_the_bottom_is_no_way_through_and_says_so() {
    let (w, mut h, hole) = drilled(-3.4, None);
    stock_down_to(&w, &mut h, hole.run[0]);
    assert!(tie::sources(&w, "Setup2").is_empty(), "{hole:?}");
    let said = tie::not_through(&w, "Setup2").join("\n");
    assert!(said.contains("'Drill1' does not go through the stock: it leaves only 0.000 mm for the wire at the bottom - drill at least"), "{said}");
    assert!(said.contains("(judged for "), "{said}");
}

/// The tip 0.05 mm through: the cone's opening at the bottom is about
/// 0.17 mm, too small for the wire and its margin.
#[test]
fn a_tip_just_through_is_too_narrow_and_says_how_much() {
    let (w, mut h, hole) = drilled(-3.4, None);
    stock_down_to(&w, &mut h, hole.run[0] + 0.05);
    assert!(tie::sources(&w, "Setup2").is_empty(), "{hole:?}");
    let open = hole.diameter * 0.05 / hole.point;
    let said = tie::not_through(&w, "Setup2").join("\n");
    assert!(said.contains(&format!("it leaves only {open:.3} mm for the wire at the bottom")), "{said}");
}

/// The blank 4 mm under the part, the drill's tip 1 mm above its bottom:
/// not through, now with its words; a start there is a Review row.
#[test]
fn a_blank_thicker_than_the_drilling_says_where_it_ends() {
    let (w, mut h, hole) = drilled(-3.0, None);
    stock_down_to(&w, &mut h, hole.run[0] - 1.0);
    assert!(tie::sources(&w, "Setup2").is_empty(), "{hole:?}");
    let said = tie::not_through(&w, "Setup2").join("\n");
    assert!(said.contains("'Drill1' does not go through the stock: it ends 1.000 mm above the bottom - drill at least"), "{said}");
    die_at(&w, &mut h, [10.0, 5.0]);
    assert!(rows(&w).iter().any(|m| m.contains("no start hole is known at X10.000 Y5.000")), "{:?}", rows(&w));
}

/// A tie to a hole that is no way through says the same words.
#[test]
fn a_tie_to_a_short_hole_says_why() {
    let (w, mut h, hole) = drilled(-3.0, None);
    stock_down_to(&w, &mut h, hole.run[0] - 1.0);
    let p = [10.0, 5.0];
    let held = StartHole { at: p, made_by: Some(HoleTie { op: "Drill1".into(), at: p }), legacy: false };
    let why = tie::made(&w, "Setup2", &held).expect("tied").expect_err("not made");
    assert!(why.contains("'Drill1' does not go through the stock: it ends 1.000 mm above the bottom"), "{why}");
}

/// Fixed seed, Setup2 turned 0, 90, 180, 270 and flipped: the stock's far
/// face at a random place along the drill's point (and past it, and short
/// of it), checked against the own calculation of the opening there.
#[test]
fn the_way_through_law_holds_in_every_turn() {
    let mut seed: u64 = 0x5eed_0b04;
    let mut next = |lo: f64, hi: f64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
    };
    let need = 0.02; // the law's margin, stated here
    for angles in [None, Some([0.0, 0.0, 90.0]), Some([0.0, 0.0, 180.0]), Some([0.0, 0.0, 270.0]), Some([180.0, 0.0, 0.0])] {
        for _ in 0..3 {
            let (w, mut h, hole) = drilled(-3.4, angles);
            let past = next(-0.5, hole.point + 0.5);
            let flip = angles.is_some_and(|a| a[0] == 180.0);
            // Where the tip stands in Setup2 (a flip about X turns the
            // plate's Z0..12 into Z12..0).
            let tip = if flip { 12.0 - hole.run[0] } else { hole.run[0] };
            if flip {
                let top = tip - past;
                h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 64.0, dy: 44.0, dz: top }, Location::default()).expect("stock"));
            } else {
                stock_down_to(&w, &mut h, tip + past);
            }
            let open = if past < 0.0 { -1.0 } else { hole.diameter * 0.5 * past.min(hole.point) / hole.point };
            let (d, _) = tie::wire_for(&w, "Setup2");
            let way = open >= d * 0.5 + need;
            assert_eq!(tie::sources(&w, "Setup2").len() == 1, way, "{angles:?} past {past:.3} open {open:.3}: {:?}", tie::not_through(&w, "Setup2"));
            assert_eq!(tie::not_through(&w, "Setup2").is_empty(), way, "{angles:?} past {past:.3}");
        }
    }
}

/// The margin decides: the cone's opening at the bottom 0.01 mm short of
/// the wire's radius and 0.02 mm is no way through; 0.01 mm past it is.
#[test]
fn the_margin_of_the_wire_decides_at_the_bottom() {
    for (more, way) in [(-0.01, false), (0.01, true)] {
        let (w, mut h, hole) = drilled(-3.4, None);
        let (d, _) = tie::wire_for(&w, "Setup2");
        let open = d * 0.5 + 0.02 + more;
        stock_down_to(&w, &mut h, hole.run[0] + hole.point * open / (hole.diameter * 0.5));
        assert_eq!(tie::sources(&w, "Setup2").len() == 1, way, "{more}: {:?}", tie::not_through(&w, "Setup2"));
    }
}
