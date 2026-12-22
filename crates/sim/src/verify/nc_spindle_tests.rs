//! #7966, review of #7979: a watched feed that cuts less than the grid shows is named,
//! and the watched feeds of a program share one station budget.
//! Provenance: our own synthetic moves on a 40 mm block. No vendor material.

use super::super::{RapidStockOut, StockRapidSection, simulate_stock_and_spindle};
use crate::cl::{Move, MoveKind};
use crate::geometry::Point3;
use crate::stock_sim::{Dexel, SimOp};
use crate::tools::ToolGeom;
use crate::verify::probe::Cutter;

const R: f64 = 2.0;

fn run(moves: &[Move]) -> RapidStockOut {
    // The block is X-20..20, Y-20..20, top Z20, in 0.25 mm columns.
    let mut dex = Dexel::block(-20.0, -20.0, 20.0, 20.0, 20.0, 0.25).expect("block");
    let geom = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 25.0, shank_radius: R, shank_len: 20.0, holder_radius: 10.0, holder_len: 30.0 };
    let op = SimOp { moves, radius: R, ball: false, cone: None, corner: None };
    let section = StockRapidSection { op, cutter: Cutter::flat(&geom), watch_spindle: true };
    simulate_stock_and_spindle(&mut dex, &[section], 0.02, 1e-6).expect("sim")
}

/// A feed along Y at Z10 with the tool centre at `x`.
fn side_feed(x: f64, forward: bool) -> Move {
    let (a, b) = if forward { (-25.0, 25.0) } else { (25.0, -25.0) };
    Move::new(MoveKind::Feed, Point3::new(x, a, 10.0), Point3::new(x, b, 10.0), Some(300.0))
}

#[test]
fn a_side_cut_thinner_than_the_grid_is_named_and_is_not_a_hit() {
    // 0.05 mm of the 4 mm tool in the block: no column centre is inside the footprint.
    let out = run(&[side_feed(20.0 + R - 0.05, true)]);
    assert!(out.spindle_hits.is_empty(), "{:?}", out.spindle_hits);
    assert_eq!(out.spindle_near, vec![(0, 0)]);
}

#[test]
fn a_one_millimetre_side_cut_is_a_hit() {
    let out = run(&[side_feed(20.0 + R - 1.0, true)]);
    assert_eq!(out.spindle_hits, vec![(0, 0)]);
    assert!(out.spindle_near.is_empty() && out.spindle_spent.is_none());
}

#[test]
fn a_feed_clear_of_the_block_is_neither_a_hit_nor_named() {
    // 1 mm clear of the wall: more than the 1.5 cells of the widened probe.
    let out = run(&[side_feed(20.0 + R + 1.0, true)]);
    assert!(out.spindle_hits.is_empty() && out.spindle_near.is_empty() && out.spindle_unjudged.is_empty());
    assert!(out.spindle_spent.is_none());
}

#[test]
fn the_watched_feeds_of_a_program_share_one_station_budget() {
    // Each feed runs the length of the wall, a touch away: it spends some hundred stations.
    let moves: Vec<Move> = (0..80).map(|k| side_feed(20.0 + R, k % 2 == 0)).collect();
    let out = run(&moves);
    let (_, first) = out.spindle_spent.expect("the budget of the program is spent");
    assert!(first > 0 && first < moves.len(), "{first}");
    // Each move before it is judged, and no move from it on.
    assert!(out.spindle_hits.is_empty());
    assert!(out.spindle_near.iter().all(|&(_, i)| i < first), "{:?}", out.spindle_near);
    assert!(out.spindle_near.len() >= first - 1, "{:?} before {first}", out.spindle_near);
}
