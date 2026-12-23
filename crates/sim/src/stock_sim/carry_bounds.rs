//! The box that holds a body's material (#7396): a column is read at its
//! centre, so a side face standing between the last centre with material
//! and the first empty one can be anywhere between those two centres -
//! up to half a cell past the cell edge [`Body::bounds`] reports. The
//! holding box widens each side face to where the face can be: found by
//! exact reads where the body keeps its continuous history, else the
//! empty column's centre. Never inside the material.
//!
//! Provenance: plain bisection over the body's own exact ray reads.

use super::carry::Body;
use crate::geometry::Point3;

/// How close the bisection brings a face found between two centres.
const FACE_EPS: f64 = 1e-6;

impl Body {
    /// Material that is not thicker than this is a film, mm: nothing is held by
    /// it, and it gives a box no size. It is over the rounding of a carried
    /// height, and under each floor that a program leaves on purpose. Only for
    /// sizes: what a tool or a holder may touch reads every column.
    pub const FILM: f64 = 0.02;

    /// Is column `k` thicker than a film?
    fn stands_at(&self, k: usize) -> bool {
        !self.empty_at(k) && self.dex.top_at(k) - self.floor_at(k) > Self::FILM
    }

    /// The box that holds every bit of material standing in the body:
    /// [`Body::bounds`], with each side face widened past any material
    /// between a column's centre and its empty neighbour's (the top and
    /// floor heights are read per column, as in `bounds`). A film
    /// ([`Body::FILM`]) is no material here: a contour that ends exactly on the
    /// stock's bottom leaves columns of no height round the part, and
    /// [`Body::bounds`] counts those. Assumes the
    /// material on a line runs unbroken from its outermost column out to
    /// the face. `None` if there is no material.
    #[must_use]
    pub fn holding_bounds(&self) -> Option<(Point3, Point3)> {
        let (mut lo, mut hi) = self.bounds_of(|k| self.stands_at(k))?;
        for along_x in [true, false] {
            for outward in [-1.0, 1.0] {
                let mut bound = match (along_x, outward < 0.0) {
                    (true, true) => lo.x,
                    (true, false) => hi.x,
                    (false, true) => lo.y,
                    (false, false) => hi.y,
                };
                let lines = if along_x { self.dex.ny } else { self.dex.nx };
                for line in 0..lines {
                    if let Some(face) = self.face_past(along_x, outward, line, bound) {
                        bound = face;
                    }
                }
                match (along_x, outward < 0.0) {
                    (true, true) => lo.x = bound,
                    (true, false) => hi.x = bound,
                    (false, true) => lo.y = bound,
                    (false, false) => hi.y = bound,
                }
            }
        }
        if let Some((bx0, bx1, by0, by1)) = self.history_xy_bounds() {
            lo.x = lo.x.max(bx0);
            hi.x = hi.x.min(bx1);
            lo.y = lo.y.max(by0);
            hi.y = hi.y.min(by1);
        }
        Some((lo, hi))
    }

    /// [`Body::display`] for a picture that goes with [`Body::holding_bounds`]: a
    /// film is air there too.
    #[must_use]
    pub fn display_standing(&self) -> super::Dexel {
        let mut d = self.display();
        for k in (0..d.nx * d.ny).filter(|&k| !self.stands_at(k)) {
            d.set(k, f64::NEG_INFINITY);
        }
        d
    }

    /// Finite XY bounds of this body's `History` blank, if finite and ordered.
    pub(super) fn history_xy_bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let h = self.dex.history.as_ref()?;
        // `Frame::apply` multiplies by zero, turning non-finite coordinates into NaN.
        if !(h.lo.is_finite() && h.hi.is_finite()) {
            return None;
        }
        let (lo, hi) = h.bounds();
        (lo.is_finite() && hi.is_finite() && lo.x <= hi.x && lo.y <= hi.y)
            .then_some((lo.x, hi.x, lo.y, hi.y))
    }

    /// The `(x0, x1, y0, y1)` XY footprint of column `(ix, iy)`, clipped to
    /// `xy` when finite `History` bounds exist. `None` when wholly outside.
    pub(super) fn clipped_cell_xy(
        &self,
        ix: usize,
        iy: usize,
        xy: Option<(f64, f64, f64, f64)>,
    ) -> Option<(f64, f64, f64, f64)> {
        let h = self.dex.cell * 0.5;
        let c = self.dex.center(ix, iy);
        let (mut x0, mut x1, mut y0, mut y1) = (c.x - h, c.x + h, c.y - h, c.y + h);
        if let Some((bx0, bx1, by0, by1)) = xy {
            x0 = x0.max(bx0);
            x1 = x1.min(bx1);
            y0 = y0.max(by0);
            y1 = y1.min(by1);
            if x1 <= x0 || y1 <= y0 {
                return None;
            }
        }
        Some((x0, x1, y0, y1))
    }

    /// Clipped XY area of column `k` (`cell * cell` for interior or unbounded columns).
    pub(super) fn cell_area(&self, k: usize, xy: Option<(f64, f64, f64, f64)>) -> f64 {
        let cell = self.dex.cell;
        let Some((bx0, bx1, by0, by1)) = xy else {
            return cell * cell;
        };
        let h = cell * 0.5;
        let (ix, iy) = (k % self.dex.nx, k / self.dex.nx);
        let c = self.dex.center(ix, iy);
        let (x_in, y_in) = (c.x - h >= bx0 && c.x + h <= bx1, c.y - h >= by0 && c.y + h <= by1);
        if x_in && y_in {
            return cell * cell;
        }
        self.clipped_cell_xy(ix, iy, xy).map_or(0.0, |(x0, x1, y0, y1)| {
            let wx = if x_in { cell } else { x1 - x0 };
            let wy = if y_in { cell } else { y1 - y0 };
            wx * wy
        })
    }

    /// Where the material on lattice line `line` (a row for `along_x`,
    /// else a column) can reach past `bound` on its `outward` side, if it
    /// can: between its outermost centre with material and the empty
    /// centre beyond it. `None` at the lattice's own edge (the blank's
    /// face) and where the line cannot pass `bound`.
    fn face_past(&self, along_x: bool, outward: f64, line: usize, bound: f64) -> Option<f64> {
        let d = &self.dex;
        let steps = if along_x { d.nx } else { d.ny };
        let cell = |s: usize| if along_x { (s, line) } else { (line, s) };
        let filled = |s: usize| {
            let (ix, iy) = cell(s);
            self.stands_at(ix + iy * d.nx)
        };
        let outer = if outward < 0.0 { (0..steps).find(|&s| filled(s))? } else { (0..steps).rev().find(|&s| filled(s))? };
        let beyond = if outward < 0.0 { outer.checked_sub(1)? } else { Some(outer + 1).filter(|&s| s < steps)? };
        let (bx, by) = cell(beyond);
        let c = d.center(bx, by);
        let (empty, fixed) = if along_x { (c.x, c.y) } else { (c.y, c.x) };
        if (empty - bound) * outward <= 0.0 {
            return None; // the empty centre is not past the bound
        }
        let at = |t: f64| if along_x { (t, fixed) } else { (fixed, t) };
        let has = |t: f64| {
            let (x, y) = at(t);
            self.continuous_spans_at(x, y).map_or(true, |s| s.iter().any(|(lo, hi)| hi - lo > Self::FILM))
        };
        if self.dex.history.is_none() {
            return Some(empty);
        }
        if !has(bound) {
            return None; // the line's material ends inside the bound
        }
        if has(empty) {
            return Some(empty); // the centre reads otherwise: keep the safe end
        }
        let (mut out, mut inside) = (empty, bound);
        while (out - inside).abs() > FACE_EPS {
            let mid = 0.5 * (out + inside);
            if has(mid) { inside = mid } else { out = mid }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use crate::stock_sim::carry_history::History;
    use crate::stock_sim::{Body, Dexel};

    #[test]
    fn non_finite_history_with_finite_columns_is_skipped_not_nan() {
        let dex = Dexel::block(-10.0, -10.0, 10.0, 10.0, 5.0, 0.396875).expect("block");
        let n = dex.nx * dex.ny;
        let body = Body::from_parts(dex, vec![0.0; n], false).expect("finite columns");
        assert_eq!(body.history_xy_bounds(), None);
        let (lo, hi) = body.bounds().expect("finite lattice bounds");
        assert!(lo.is_finite() && hi.is_finite() && lo.x < hi.x && lo.y < hi.y);
        assert!(body.volume() > 0.0 && body.volume().is_finite());
    }

    #[test]
    fn holding_bounds_clamps_bisected_edge_to_history_xy_bounds() {
        let mut hist = History::block(0.8, 0.0, 3.2, 2.0, 2.0, 1.0);
        hist.lo.z = 0.0;
        let mut dex = Dexel::from_grid(
            0.0,
            0.0,
            1.0,
            4,
            2,
            2.0,
            vec![
                f64::NEG_INFINITY,
                2.0,
                2.0,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
                2.0,
                2.0,
                f64::NEG_INFINITY,
            ],
        );
        dex.history = Some(std::sync::Arc::new(hist));
        let body = Body::from_parts(dex, vec![0.0; 8], false).expect("body");
        let (blo, bhi) = body.bounds().expect("bounds");
        assert_eq!((blo.x, bhi.x), (1.0, 3.0));
        let (hlo, hhi) = body.holding_bounds().expect("holding bounds");
        assert!(hlo.x >= 0.8 && hhi.x <= 3.2, "bisected edge must clamp to blank [0.8, 3.2]: {hlo:?}..{hhi:?}");
        assert!((hlo.x - 0.8).abs() < 1e-12 && (hhi.x - 3.2).abs() < 1e-12);
    }
}
