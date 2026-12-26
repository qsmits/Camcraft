//! Does a machined body meet itself when it is moved sideways (#9319)? Two parts that stand beside each other cannot, so a body that
//! does is one part.
//!
//! The columns of a carried body hold more than the true body at an edge, and never less. So one column is no proof: a patch of
//! columns is, where all of them are solid at one height in the two bodies.
//!
//! Provenance: our own reading of the column body; no vendor material.

use super::carry::Body;

/// The least height that the two bodies have in common, mm.
const COMMON: f64 = 0.5;
/// The half side of a patch, in columns and at least in mm.
const PATCH: usize = 2;
const PATCH_MM: f64 = 1.0;
/// The most patches that one question reads.
const MOST: usize = 40_000;

/// The height that each patch of a body is solid in.
pub struct Solid {
    /// Bottom and top; the bottom is over the top where a column of the patch holds nothing.
    spans: Vec<(f64, f64)>,
    nx: usize,
    ny: usize,
    cell: f64,
}

impl Solid {
    #[must_use]
    pub fn of(body: &Body) -> Self {
        let (nx, ny, cell) = (body.dex.nx, body.dex.ny, body.dex.cell);
        let half = if cell.is_finite() && cell > 0.0 { ((PATCH_MM / cell).ceil() as usize).max(PATCH) } else { usize::MAX };
        let none = (f64::INFINITY, f64::NEG_INFINITY);
        let column = |k: usize| if body.empty_at(k) { none } else { (body.floor_at(k), body.dex.top_at(k)) };
        // Of the columns `at - half` to `at + half`; a patch over the edge of the grid holds nothing.
        let patch = |of: &dyn Fn(usize) -> (f64, f64), at: usize, len: usize| {
            if at < half || at.saturating_add(half) >= len {
                return none;
            }
            (at - half..=at + half).map(of).fold((f64::NEG_INFINITY, f64::INFINITY), |a, b| (a.0.max(b.0), a.1.min(b.1)))
        };
        let along: Vec<(f64, f64)> = (0..nx * ny).map(|k| patch(&|i| column(i + k / nx * nx), k % nx, nx)).collect();
        let spans = (0..nx * ny).map(|k| patch(&|j| along[k % nx + j * nx], k / nx, ny)).collect();
        Self { spans, nx, ny, cell }
    }

    /// Is a patch found that is solid in this body, and in this body moved by `v`? `false` is no proof that there is none.
    #[must_use]
    pub fn meets_itself(&self, v: [f64; 2]) -> bool {
        let shift = v.map(|x| (x / self.cell).round());
        if !shift.iter().all(|s| s.abs() < 1e9) {
            return false;
        }
        let step = ((self.spans.len() as f64 / MOST as f64).sqrt().ceil() as usize).max(1);
        let back = |at: usize, s: f64, len: usize| usize::try_from(at as i64 - s as i64).ok().filter(|i| *i < len);
        (0..self.ny).step_by(step).filter_map(|y| Some((y, back(y, shift[1], self.ny)?))).any(|(y, y0)| {
            (0..self.nx).step_by(step).filter_map(|x| Some((x, back(x, shift[0], self.nx)?))).any(|(x, x0)| {
                let (a, b) = (self.spans[x + y * self.nx], self.spans[x0 + y0 * self.nx]);
                a.1.min(b.1) - a.0.max(b.0) > COMMON
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stock_sim::Dexel;

    /// A block of 40 x 40 x 20 that is cut away from X `end` on, and in a gap in X.
    fn solid(end: f64, gap: [f64; 2]) -> Solid {
        let dex = Dexel::block(0.0, 0.0, 40.0, 40.0, 20.0, 0.5).expect("a grid");
        let air = |k: usize| { let x = dex.center(k % dex.nx, k / dex.nx).x; x > end || x > gap[0] && x < gap[1] };
        let tops: Vec<f64> = (0..dex.nx * dex.ny).map(|k| if air(k) { f64::NEG_INFINITY } else { 20.0 }).collect();
        Solid::of(&Body::on_floor(dex.with_tops(&tops), 0.0))
    }

    #[test]
    fn a_part_meets_itself_until_it_is_moved_by_its_width() {
        let none = [0.0, 0.0];
        for (end, by, one) in [(40.0, 30.0, true), (40.0, 41.0, false), (25.0, 20.0, true), (25.0, 24.5, false), (25.0, 26.0, false), (25.0, -20.0, true), (25.0, -26.0, false)] {
            assert_eq!(solid(end, none).meets_itself([by, 0.0]), one, "{end} wide, moved by {by}");
        }
        assert!(solid(25.0, none).meets_itself([0.0, 30.0]) && !solid(25.0, none).meets_itself([0.0, 40.0]));
        assert!(!solid(25.0, none).meets_itself([f64::NAN, 0.0]) && !solid(25.0, none).meets_itself([f64::INFINITY, 0.0]));
    }

    #[test]
    fn a_part_in_the_gap_of_another_one_does_not_meet_it() {
        // Two legs of 10 with a gap of 20: moved by 15 each leg stands in a gap or outside.
        assert!(!solid(40.0, [10.0, 30.0]).meets_itself([15.0, 0.0]));
        assert!(solid(40.0, [10.0, 30.0]).meets_itself([30.0, 0.0]), "one leg on the other one");
    }
}
