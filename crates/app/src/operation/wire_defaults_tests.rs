//! Flow slice 52d: a Wire Contour's start hole and first tabs from the
//! world. Provenance: our own fixtures; no vendor material.

use crate::commands::setup_start_holes::SetStartHoles;
use crate::commands::{CreateSetup, History, SetStock};
use crate::geo2d::{Loop, Point2};
use crate::setup_start_holes::{HoleTie, StartHole};
use crate::stock::StockShape;
use crate::world::new_world;

use super::*;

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
    StartHole { at: [x, y], made_by: None }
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
    assert_eq!(die[0].words("Setup1"), "start hole 1");
    let tied = Hole { number: 1, hole: StartHole { at: [0.0, 0.0], made_by: Some(HoleTie { op: "Drill1".into(), at: [0.0, 0.0] }) } };
    assert_eq!(tied.words("Setup1"), "start hole 1, Drill1 of Setup1");
    assert_eq!(numbers(&holes_on_side(&world, None, WireSide::Punch, &square())), [2, 3], "a punch is threaded outside");
    assert!(holes_on_side(&world, None, WireSide::Left, &square()).is_empty(), "an open run takes no start hole");
    let untied = Hole { number: 2, hole: hole(1.0, 1.0) };
    assert_eq!(untied.words("Setup1"), "start hole 2");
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
