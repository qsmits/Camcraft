//! The point of a region with the most room round it, and the distance from
//! a point to the nearest wall (flow slice 52h): where a hole of a given size
//! goes in an opening of any shape (an L, a crescent) that its middle does
//! not serve.
//!
//! Provenance: the pole of inaccessibility by branch and bound over square
//! cells, Garcia-Castellanos and Lombardo, "Poles of inaccessibility: a
//! calculation algorithm for the remotest places on Earth", Scottish
//! Geographical Journal 123, 2007. The medial axis of this module is no
//! answer: its branches are simplified by their course, not by their radius,
//! so a straight branch can lose its widest point. The computed entry of the
//! path kernel (`entry/seed.rs`) is bound to a cutter and its keep-out.
//! Written new; no vendor material consulted.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use super::{GeoError, Point2, Region, point_segment_distance};

/// The room found is within this of the largest room of the region, mm (or
/// within a millionth of its span, the larger one).
pub const MOST_ROOM_TOL: f64 = 0.01;
/// The work limit of the search: cells times edges. At the limit the best
/// point found so far is the answer; its room is measured, not estimated.
const MAX_WORK: u64 = 50_000_000;

/// One square cell: its centre, half side, the signed room at the centre and
/// the most room that any point of the cell can have.
#[derive(Clone, Copy)]
struct Cell {
    c: Point2,
    h: f64,
    room: f64,
    bound: f64,
}

impl PartialEq for Cell {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Cell {}
impl PartialOrd for Cell {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Cell {
    /// The larger bound first; then the lower X, then the lower Y.
    fn cmp(&self, o: &Self) -> Ordering {
        self.bound.total_cmp(&o.bound).then(o.c.x.total_cmp(&self.c.x)).then(o.c.y.total_cmp(&self.c.y))
    }
}

impl Region {
    /// The distance from `p` to the nearest wall of the region, inside or
    /// outside it; infinite for an empty region, 0 for a point that is not
    /// finite (its room is not proved).
    #[must_use]
    pub fn wall_distance(&self, p: Point2) -> f64 {
        if !(p.x.is_finite() && p.y.is_finite()) {
            return 0.0;
        }
        let mut best = f64::INFINITY;
        for l in self.loops() {
            let mut from = l.points().last();
            for b in l.points() {
                if let Some(a) = from {
                    best = best.min(point_segment_distance(p, *a, *b));
                }
                from = Some(b);
            }
        }
        best
    }

    fn cell(&self, c: Point2, h: f64) -> Cell {
        let d = self.wall_distance(c);
        let room = if self.contains(c) { d } else { -d };
        // The signed distance changes by at most the length of a move.
        Cell { c, h, room, bound: room + h * std::f64::consts::SQRT_2 }
    }

    /// The point of the region farthest from its walls, and that distance,
    /// within [`MOST_ROOM_TOL`]. Refused for an empty region and for one with
    /// no width.
    pub fn most_room(&self) -> Result<(Point2, f64), GeoError> {
        let no_width = || GeoError::Invalid("the region has no room inside it".into());
        let (lo, hi) = self.bounds().ok_or_else(no_width)?;
        let (w, ht) = (hi.x - lo.x, hi.y - lo.y);
        let side = w.min(ht);
        let (nx, ny) = ((w / side).ceil(), (ht / side).ceil());
        let edges = self.loops().iter().map(|l| l.points().len() as u64).sum::<u64>().max(1);
        let first = nx * ny * edges as f64;
        if !(side > 0.0 && first.is_finite() && first <= MAX_WORK as f64) {
            return Err(no_width());
        }
        let tol = MOST_ROOM_TOL.max(1e-6 * w.max(ht));
        let h0 = 0.5 * side;
        let mut best = self.cell(Point2::new(lo.x + 0.5 * w, lo.y + 0.5 * ht), h0);
        let mut heap = BinaryHeap::new();
        let mut work = 0u64;
        // `nx`, `ny` are whole numbers and their product is under the limit.
        for i in 0..nx as u64 {
            for j in 0..ny as u64 {
                let c = Point2::new(lo.x + (2 * i + 1) as f64 * h0, lo.y + (2 * j + 1) as f64 * h0);
                let cell = self.cell(c, h0);
                work = work.saturating_add(edges);
                if cell.room > best.room {
                    best = cell;
                }
                heap.push(cell);
            }
        }
        while let Some(cell) = heap.pop() {
            if cell.bound <= best.room + tol || work > MAX_WORK {
                break;
            }
            let h = 0.5 * cell.h;
            for (dx, dy) in [(-h, -h), (h, -h), (-h, h), (h, h)] {
                let child = self.cell(Point2::new(cell.c.x + dx, cell.c.y + dy), h);
                work = work.saturating_add(edges);
                if child.room > best.room {
                    best = child;
                }
                if child.bound > best.room + tol {
                    heap.push(child);
                }
            }
        }
        if best.room > 0.0 { Ok((best.c, best.room)) } else { Err(no_width()) }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Loop;
    use super::*;

    fn region(pts: &[(f64, f64)]) -> Region {
        Region::new(vec![Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop")]).expect("region")
    }

    #[test]
    fn a_long_wedge_has_its_most_room_at_the_circle_that_touches_three_sides() {
        // The inscribed circle of a triangle: r = area / half the perimeter.
        let t = region(&[(0.0, 0.0), (90.0, 0.0), (0.0, 12.0)]);
        let (at, r) = t.most_room().expect("room");
        let want = (90.0 * 12.0) / (90.0 + 12.0 + 90.0_f64.hypot(12.0));
        assert!((r - want).abs() <= MOST_ROOM_TOL, "{r} against {want}");
        assert!((at.x - want).abs() < 0.2 && (at.y - want).abs() < 0.2, "{at:?}");
    }

    #[test]
    fn an_island_takes_its_room_away() {
        let sq = |a: f64| Loop::new(vec![Point2::new(-a, -a), Point2::new(a, -a), Point2::new(a, a), Point2::new(-a, a)]).expect("loop");
        let ring = Region::new(vec![sq(10.0), sq(4.0)]).expect("ring");
        let (at, r) = ring.most_room().expect("room");
        assert!(ring.contains(at) && r < 4.0, "in the band, not on the island: {at:?} {r}");
        assert!((ring.wall_distance(at) - r).abs() < 1e-12);
    }

    #[test]
    fn nothing_and_a_point_that_is_not_finite_have_no_room() {
        assert!(Region::empty().most_room().is_err());
        assert_eq!(region(&[(0.0, 0.0), (4.0, 0.0), (0.0, 4.0)]).wall_distance(Point2::new(f64::NAN, 0.0)), 0.0);
    }
}
