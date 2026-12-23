//! Flow slice 52d: a Wire Contour's start hole and first tabs from the
//! world. Provenance: our own fixtures; no vendor material.

use crate::commands::setup_start_holes::SetStartHoles;
use crate::commands::{CreateSetup, History, SetStock};
use crate::geo2d::{Loop, Point2};
use crate::setup_start_holes::{HoleTie, StartHole};
use crate::stock::StockShape;
use crate::world::new_world;

use super::*;
use crate::operation::{OpParams, WireTabs};

#[cfg(test)]
fn doc(holes: Vec<StartHole>) -> crate::world::World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 80.0, dz: 20.0 }, Default::default()).expect("stock"));
    h.execute(&world, CreateSetup::new(&world, None, None).expect("setup"));
    if !holes.is_empty() {
        h.execute(&world, SetStartHoles::new(&world, "Setup1", holes).expect("holes"));
    }
    world
}

fn hole(x: f64, y: f64) -> StartHole {
    StartHole { at: [x, y], made_by: None, legacy: false }
}

/// A 40 x 20 rectangle around the origin.
fn square() -> Loop {
    Loop::new(vec![Point2::new(-20.0, -10.0), Point2::new(20.0, -10.0), Point2::new(20.0, 10.0), Point2::new(-20.0, 10.0)]).expect("loop")
}

fn numbers(h: &[Hole]) -> Vec<usize> {
    h.iter().map(|h| h.number).collect()
}

#[test]
fn a_die_takes_the_holes_inside_the_profile_and_a_punch_those_outside() {
    let world = doc(vec![hole(0.0, 0.0), hole(50.0, 30.0), hole(-45.0, 0.0)]);
    let die = holes_on_side(&world, None, WireSide::Die, &square());
    assert_eq!(numbers(&die), [1], "one hole stands in the slug");
    assert_eq!(die[0].words(&world), "start hole 1");
    let tied = Hole { number: 1, hole: StartHole { at: [0.0, 0.0], made_by: Some(HoleTie { op: "Drill1".into(), at: [0.0, 0.0] }), legacy: false }, xy: [0.0, 0.0] };
    assert_eq!(tied.words(&world), "start hole 1, Drill1", "a tie to no operation names the tie");
    assert_eq!(numbers(&holes_on_side(&world, None, WireSide::Punch, &square())), [2, 3], "a punch is threaded outside");
    assert!(holes_on_side(&world, None, WireSide::Left, &square()).is_empty(), "an open run takes no start hole");
    let untied = Hole { number: 2, hole: hole(1.0, 1.0), xy: [1.0, 1.0] };
    assert_eq!(untied.words(&world), "start hole 2");
}

#[test]
fn none_or_several_holes_take_none() {
    let world = doc(Vec::new());
    assert!(holes_on_side(&world, None, WireSide::Die, &square()).is_empty(), "no holes: the page asks");
    let world = doc(vec![hole(1.0, 1.0), hole(-1.0, -1.0)]);
    assert_eq!(holes_on_side(&world, None, WireSide::Die, &square()).len(), 2, "several: the page asks");
}

#[test]
fn the_tab_width_follows_the_plate_and_stays_in_bounds() {
    assert_eq!(tab_width(20.0), 2.0);
    assert_eq!(tab_width(4.0), TAB_WIDTH_MIN);
    assert_eq!(tab_width(200.0), TAB_WIDTH_MAX);
    assert_eq!(tab_width(f64::NAN), TAB_WIDTH_MIN);
    assert_eq!(tab_width(33.3), 3.3);
}

#[test]
fn the_tab_stands_mid_side_on_a_long_side_away_from_the_start() {
    // The two long sides are y = -10 and y = 10; the start is near y = -10.
    assert_eq!(tab_position(&square(), Some(Point2::new(0.0, -8.0))), Some([0.0, 10.0]));
    assert_eq!(tab_position(&square(), Some(Point2::new(0.0, 8.0))), Some([0.0, -10.0]));
    let mid = tab_position(&square(), None).expect("a position");
    assert!(mid[0] == 0.0 && mid[1].abs() == 10.0, "a long side's middle: {mid:?}");
}

#[test]
fn a_punch_starts_from_the_nearest_stock_edge_outside_the_kerf() {
    let world = doc(Vec::new());
    let stock = crate::setup_stock::effective_stock_aabb(&world, None).expect("the stock");
    // A square in the stock's middle, then one nearer its -X side.
    let c = [(stock.min.x + stock.max.x) * 0.5, (stock.min.y + stock.max.y) * 0.5];
    let near_x = Loop::new(vec![
        Point2::new(stock.min.x + 5.0, c[1] - 10.0),
        Point2::new(stock.min.x + 25.0, c[1] - 10.0),
        Point2::new(stock.min.x + 25.0, c[1] + 10.0),
        Point2::new(stock.min.x + 5.0, c[1] + 10.0),
    ])
    .expect("loop");
    let kerf = 0.165;
    let at = edge_start(&world, None, &near_x, kerf).expect("a start from the edge");
    assert!((at[0] - (stock.min.x - kerf - EDGE_MARGIN)).abs() < 1e-9, "the -X side, kerf and margin out: {at:?}");
    assert!((at[1] - c[1]).abs() < 1e-9, "level with the profile's middle: {at:?}");
    assert!(outside_stock(&world, None, at), "threaded in the air");
    assert!(!outside_stock(&world, None, c), "the middle is in the stock");
    assert_eq!(edge_start(&world, None, &near_x, f64::NAN), None, "no kerf: no rule");
    // A profile that reaches past the stock everywhere has no edge to start from.
    let big = Loop::new(vec![
        Point2::new(stock.min.x - 1.0, stock.min.y - 1.0),
        Point2::new(stock.max.x + 1.0, stock.min.y - 1.0),
        Point2::new(stock.max.x + 1.0, stock.max.y + 1.0),
        Point2::new(stock.min.x - 1.0, stock.max.y + 1.0),
    ])
    .expect("loop");
    assert_eq!(edge_start(&world, None, &big, kerf), None);
    let bare = new_world();
    assert_eq!(edge_start(&bare, None, &near_x, kerf), None, "no stock: no rule");
}

#[test]
fn with_stated_positions_the_count_is_the_number_of_positions() {
    let mut w = match crate::operation::seed_params(crate::operation::OpType::WireContour.ordinal()) {
        OpParams::WireContour(w) => w,
        _ => panic!("the seed of a Wire Contour is one"),
    };
    w.tabs = Some(WireTabs { count: Some(1), width: Some(1.0), at: vec![[0.0, 10.0], [0.0, -10.0]], cutoff_condition: "C110".into() });
    let why = tab_count_refusal(&w).expect("a contradiction");
    assert!(why.contains("the tab count is 1 but 2 tab position(s) are stated") && why.contains("set the count to 2"), "{why}");
    if let Some(t) = w.tabs.as_mut() {
        t.count = Some(2);
    }
    assert_eq!(tab_count_refusal(&w), None);
    if let Some(t) = w.tabs.as_mut() {
        t.at.clear();
        t.count = Some(3);
    }
    assert_eq!(tab_count_refusal(&w), None, "no positions: the count stands alone");
}

#[test]
fn tab_places_step_the_profile_from_the_first_tab() {
    // The 40 x 20 square's length is 120; three places 40 apart.
    let at = tab_places(&square(), 3, [0.0, -10.0]);
    assert_eq!(at.len(), 3);
    assert!((at[0][0] - 0.0).abs() < 1e-9 && (at[0][1] + 10.0).abs() < 1e-9, "{at:?}");
    for p in &at {
        let on_side = (p[0].abs() - 20.0).abs() < 1e-9 || (p[1].abs() - 10.0).abs() < 1e-9;
        assert!(on_side, "each place is on the profile: {p:?}");
    }
    assert!(tab_places(&square(), 0, [0.0, 0.0]).is_empty());
}
