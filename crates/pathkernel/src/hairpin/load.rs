//! The new material of one stroke (#4895 step b3, design 4.3 invariant and 5.1 "new material of each stroke is at most the step"): the construction reading of the radial depth, as the distance of each point of a move to the nearest path that is cut before it (the parallel-curve distance of the shortest path map; Lee and Preparata 1984).
use super::{Arc2, HairpinInput, Move, MoveKind, Stroke};
use crate::Point2;
use std::f64::consts::TAU;

/// The most length (mm) between two points of a move at which the depth is read.
const SAMPLE: f64 = 0.1;

/// The distance of `q` to the arc: to its circle where the angle of `q` is in the sweep, else to the nearer end.
fn distance(a: &Arc2, q: Point2) -> f64 {
    let c = a.centre();
    let ang = (q.y - c.y).atan2(q.x - c.x);
    let delta = if a.sweep() >= 0.0 { (ang - a.start()).rem_euclid(TAU) } else { (a.start() - ang).rem_euclid(TAU) };
    if delta <= a.sweep().abs() {
        return ((q.x - c.x).hypot(q.y - c.y) - a.radius()).abs();
    }
    let (p0, p1) = (a.point(0.0), a.point(1.0));
    (q.x - p0.x).hypot(q.y - p0.y).min((q.x - p1.x).hypot(q.y - p1.y))
}

/// The first point of the moves of a stroke of the front `front` that is farther than the depth limit of its kind of move from each path cut before it: the moves of the strokes of the earlier fronts, and the earlier moves of this stroke. None for the first front (the entry cuts what is before it). The strokes of the same front are not counted: the stroke order inside a front is not fixed.
pub(super) fn over(before: &[Stroke], front: usize, moves: &[Move], input: &HairpinInput) -> Option<Point2> {
    if front == 0 {
        return None;
    }
    for (i, m) in moves.iter().enumerate() {
        let a = m.arc();
        let limit = match m.kind() {
            MoveKind::Cut | MoveKind::Return => input.depth_limit(),
            MoveKind::Turn | MoveKind::Biarc => input.turn_depth_limit(),
        };
        let n = ((a.len() / SAMPLE).ceil() as usize).max(1);
        for k in 0..=n {
            let q = a.point(k as f64 / n as f64);
            let near = |b: &Move| distance(b.arc(), q) <= limit;
            // The newest strokes first: the path of the front before is found soon.
            let cut = moves.iter().take(i).any(near) || before.iter().rev().filter(|s| s.front < front).any(|s| s.moves.iter().any(near));
            if !cut {
                return Some(q);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::super::strokes_for_retry;
    use super::*;
    use crate::Point2;

    fn arc(cx: f64, cy: f64, start: f64, sweep: f64) -> Arc2 {
        Arc2::new(Point2::new(cx, cy), 1.0, start, sweep)
    }

    fn stroke(moves: Vec<Move>) -> Stroke {
        Stroke { front: 0, branch: 0, rank: 0, rho: 12.0, diameter: 5.0, moves, join: Some((1, 0)) }
    }

    /// The retry reads new material against the strokes it is given. The stroke at `prev` ends with a biarc that the retry drops when it succeeds, so a point that lies only on that biarc is new material.
    #[test]
    fn the_retry_reads_a_point_only_the_dropped_biarc_covers_as_new_material() {
        let kept = stroke(vec![Move::new(MoveKind::Cut, arc(0.0, 40.0, 0.0, 0.5)), Move::new(MoveKind::Biarc, arc(0.0, 40.0, 0.0, 0.5))]);
        let dropped = stroke(vec![Move::new(MoveKind::Cut, arc(0.0, 80.0, 0.0, 0.5)), Move::new(MoveKind::Biarc, arc(10.0, 0.0, 0.0, 0.5))]);
        let strokes = vec![kept, dropped];
        let moves = vec![Move::new(MoveKind::Cut, arc(10.0, 0.0, 0.1, 0.2))];
        let input = HairpinInput::new(1.6, 0.001).unwrap();
        let covered = over(&strokes, 1, &moves, &input);
        assert!(covered.is_none(), "the biarc still in the stored list covers the point, read {covered:?}");
        let stored = strokes.clone();
        let view = strokes_for_retry(&strokes, 1);
        assert_eq!(strokes, stored, "the reading must not drop the stored biarc before the retry succeeds");
        let read = over(&view, 1, &moves, &input);
        assert!(read.is_some(), "a point only the dropped biarc covers is new material; the retry read {read:?}");
        let q = read.unwrap();
        let on_biarc = (q.x - 10.0).hypot(q.y);
        assert!((on_biarc - 1.0).abs() < 1.0e-6, "the new-material point lies on the dropped biarc, got {q:?}");
        assert_eq!(view[0].moves().last().map(Move::kind), Some(MoveKind::Biarc), "only the stroke the retry follows loses its biarc");
        assert_ne!(view[1].moves().last().map(Move::kind), Some(MoveKind::Biarc));
    }
}
