//! #9556: the faults of a drawing's outlines - what is open and what is lost, with the place.
//! Provenance: hand-built sketches of our own.

use super::common::*;
use camcraft_geometry::drawing::LayeredEntity as LayeredPrimitive;
use camcraft_geometry::sketch_chains::{
    ChainError, ChainOptions, OutlineFault, SketchChains, chain, outline_faults,
};

/// The default join tolerance, in millimetres.
const TOL: f64 = 0.01;

fn read(input: &[LayeredPrimitive]) -> (SketchChains, Vec<OutlineFault>) {
    let chains = chain(input, ChainOptions::default()).unwrap();
    let faults = outline_faults(input, &chains, TOL).unwrap();
    (chains, faults)
}

/// Lines through `pts`, one after the other.
fn path(pts: &[(f64, f64)]) -> Vec<LayeredPrimitive> {
    pts.windows(2)
        .map(|w| line("cut", w[0].0, w[0].1, w[1].0, w[1].1))
        .collect()
}

#[test]
fn a_whole_drawing_has_no_fault() {
    let mut input = rect("cut", 0.0, 0.0, 100.0, 80.0);
    input.push(circle("cut", 50.0, 40.0, 10.0));
    assert_eq!(read(&input).1, []);
    // A side that is drawn twice is a repeat: the loop has it.
    input.push(line("cut", 0.0, 0.0, 100.0, 0.0));
    let (chains, faults) = read(&input);
    assert_eq!(chains.rejected.len(), 1);
    assert_eq!(faults, []);
}

#[test]
fn a_gap_is_an_open_chain_with_its_two_ends() {
    let input = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0), (0.0, 0.05)]);
    let (chains, faults) = read(&input);
    let [OutlineFault::Open { chain, layer, start, end, dropped: 0 }] = faults.as_slice() else {
        panic!("{faults:?}")
    };
    assert_eq!((*chain, layer.as_str()), (chains.open[0].id, "cut"));
    assert_eq!((*start, *end), (p(0.0, 0.0), p(0.0, 0.05)));
}

#[test]
fn a_side_within_the_tolerance_is_no_fault_when_its_loop_is_kept() {
    // #5610: the loop closes over the side of 0.002.
    let input = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 0.002), (100.0, 80.0), (0.0, 80.0), (0.0, 0.0)]);
    let (chains, faults) = read(&input);
    assert_eq!((chains.closed.len(), chains.rejected.len()), (1, 1));
    assert_eq!(faults, []);
    // A dot by itself holds nothing open.
    let mut dot = rect("cut", 0.0, 0.0, 100.0, 80.0);
    dot.push(line("cut", 50.0, 40.0, 50.005, 40.0));
    assert_eq!(read(&dot).1, []);
}

#[test]
fn short_pieces_that_hold_an_outline_open_are_counted_at_its_ends() {
    let input = path(&[
        (0.0, 0.0), (99.99, 0.0), (99.9975, 0.0025), (100.0, 0.01), (100.0, 80.0), (0.0, 80.0), (0.0, 0.0),
    ]);
    let (chains, faults) = read(&input);
    assert_eq!((chains.open.len(), chains.rejected.len()), (1, 2));
    let [OutlineFault::Open { dropped: 2, start, end, .. }] = faults.as_slice() else {
        panic!("{faults:?}")
    };
    assert_eq!((*start, *end), (p(99.99, 0.0), p(100.0, 0.01)));
}

#[test]
fn a_shape_of_short_pieces_only_is_lost() {
    // A hole of 0.5 mm radius in 400 sides of 0.0079 mm: each side is within the tolerance.
    let ring: Vec<(f64, f64)> = (0..=400)
        .map(|i| f64::from(i % 400) * std::f64::consts::TAU / 400.0)
        .map(|a| (50.0 + 0.5 * a.cos(), 40.0 + 0.5 * a.sin()))
        .collect();
    let mut input = rect("cut", 0.0, 0.0, 100.0, 80.0);
    input.extend(path(&ring));
    let (chains, faults) = read(&input);
    assert_eq!((chains.closed.len(), chains.open.len()), (1, 0));
    let [OutlineFault::Lost { at, error: ChainError::DegenerateSegment { .. }, .. }] = faults.as_slice() else {
        panic!("{faults:?}")
    };
    assert_eq!(*at, p(50.5, 40.0));
}

#[test]
fn lost_geometry_comes_first_with_its_place() {
    // A plate with a line that leaves its corner, and a bow tie on a different layer.
    let mut input = path(&[(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0), (0.0, 0.0)]);
    input.push(line("cut", 100.0, 80.0, 120.0, 80.0));
    input.extend([
        line("tie", 200.0, 0.0, 210.0, 10.0),
        line("tie", 210.0, 10.0, 210.0, 0.0),
        line("tie", 210.0, 0.0, 200.0, 10.0),
        line("tie", 200.0, 10.0, 200.0, 0.0),
        line("open", 0.0, 100.0, 50.0, 100.0),
    ]);
    let (_, faults) = read(&input);
    let [
        OutlineFault::Lost { layer: a, at: corner, error: ChainError::Branch { degree: 3, .. } },
        OutlineFault::Lost { layer: b, at: cross, error: ChainError::SelfCrossing { .. } },
        OutlineFault::Open { layer: c, dropped: 0, .. },
    ] = faults.as_slice()
    else {
        panic!("{faults:?}")
    };
    assert_eq!([a.as_str(), b.as_str(), c.as_str()], ["cut", "tie", "open"]);
    assert_eq!(*corner, p(100.0, 80.0));
    near(cross.x, 205.0);
    near(cross.y, 5.0);
}
