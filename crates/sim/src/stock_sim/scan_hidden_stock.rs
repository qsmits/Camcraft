//! Stock-solid reading for the milling hidden-rest scan (#5617).
//! Provenance: closed-solid component verification, ray-crossing parity
//! (`solid_rest`), interval union across components, and 2-D cell witness
//! clipping applied to the setup stock mesh on the hidden-rest lattice;
//! nothing from vendor binaries.
//!
//! ## The law here
//!
//! - **Closed solids only.** The stock mesh is partitioned into edge-connected
//!   components and verified as closed, outward-oriented 2-manifolds before any
//!   column may be capped (`scan_hidden_solid::verified_components`). An open
//!   shell (including side-walls without caps), a non-manifold edge, a flipped
//!   facet, or a non-positive volume component fails closed to `None` so the
//!   conservative ball-distance verdict stands.
//! - **Union across components.** Each verified component's ray crossings are
//!   paired independently and combined by 1-D interval union inside `(hi, roof)`
//!   so overlapping stock bodies never cancel material.
//! - **Whole-cell occupancy.** Any stock triangle whose XY footprint intersects
//!   a sampled cell `[x0, x1] x [y0, y1]` away from the cell center produces an
//!   interior witness `(wx, wy)` inside `triangle_xy ∩ cell_xy`, so narrow ribs
//!   standing between sample centers are never treated as empty space.

use super::dexel::fy0;
use super::scan_hidden::{ScanBudget, Span, Stop};
use super::scan_hidden_solid::{
    StockClaim, cell_witness, intervals_length, subtract_part_intervals, union_intervals,
    verified_components,
};

use crate::geometry::Triangle;
use crate::solid_rest::{Claim, Crossings, crossings_from_claims, plane_claim};

/// Per-cell stock center claims and off-center cell witnesses for one row band.
pub(super) struct StockBins {
    claims: Vec<Vec<StockClaim>>,
    witnesses: Vec<Vec<(f64, f64)>>,
}

/// Verified closed-solid stock mesh indexed against the hidden-rest lattice.
pub(super) struct StockGrid<'a> {
    facets: &'a [Triangle],
    comp: Vec<u32>,
    spans: Vec<Span>,
}

impl<'a> StockGrid<'a> {
    /// Build a stock grid only when `facets` passes closed-solid verification.
    pub(super) fn new(
        facets: &'a [Triangle],
        (x0, y0, cell): (f64, f64, f64),
        nx: usize,
        ny: usize,
    ) -> Option<Self> {
        let comp = verified_components(facets)?;
        let spans = facets
            .iter()
            .map(|t| stock_span(t, (x0, y0, cell), nx, ny))
            .collect();
        Some(Self { facets, comp, spans })
    }

    pub(super) fn all_active(&self) -> Vec<usize> {
        (0..self.facets.len())
            .filter(|&k| self.spans[k].is_some())
            .collect()
    }

    pub(super) fn order_by_row(&self) -> Vec<usize> {
        let mut order = self.all_active();
        order.sort_by_key(|&k| self.spans[k].map_or(0, |s| s.2));
        order
    }

    pub(super) fn span(&self, k: usize) -> Span {
        self.spans.get(k).copied().flatten()
    }

    /// Add each row's stock plane claims and cell witnesses into `per_row`.
    pub(super) fn count_rows(
        &self,
        (x0, y0, cell): (f64, f64, f64),
        per_row: &mut [usize],
        total: &mut usize,
        budget: ScanBudget,
        work: &mut usize,
    ) -> Result<(), usize> {
        for (t, sp) in self.facets.iter().zip(&self.spans) {
            let Some((i0, i1, j0, j1)) = *sp else { continue };
            for (iy, row) in per_row.iter_mut().enumerate().take(j1 + 1).skip(j0) {
                let ya = y0 + iy as f64 * cell;
                let cy = ya + 0.5 * cell;
                for ix in i0..=i1 {
                    *work = work.saturating_add(1);
                    let xa = x0 + ix as f64 * cell;
                    let cx = xa + 0.5 * cell;
                    if plane_claim(&t.a, &t.b, &t.c, cx, cy).is_some()
                        || cell_witness(&t.a, &t.b, &t.c, xa, ya, xa + cell, ya + cell).is_some()
                    {
                        *row += 1;
                        *total += 1;
                    }
                }
                if *work > budget.work {
                    return Err(*total);
                }
            }
        }
        Ok(())
    }

    /// Bin `active` stock facets over rows `ja..jb` into center claims and cell witnesses.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bin_rows(
        &self,
        active: &[usize],
        (x0, y0, cell): (f64, f64, f64),
        nx: usize,
        (ja, jb): (usize, usize),
        budget: ScanBudget,
        claims: &mut usize,
        work: &mut usize,
    ) -> Result<StockBins, Stop> {
        let len = nx * (jb - ja);
        let mut claims_bins: Vec<Vec<StockClaim>> = (0..len).map(|_| Vec::new()).collect();
        let mut witness_bins: Vec<Vec<(f64, f64)>> = (0..len).map(|_| Vec::new()).collect();
        for &k in active {
            let (Some(t), Some(&cid), Some(Some((i0, i1, j0, j1)))) =
                (self.facets.get(k), self.comp.get(k), self.spans.get(k))
            else {
                continue;
            };
            for iy in (*j0).max(ja)..=(*j1).min(jb.saturating_sub(1)) {
                let ya = y0 + iy as f64 * cell;
                let cy = ya + 0.5 * cell;
                for ix in *i0..=*i1 {
                    *work = work.saturating_add(1);
                    let xa = x0 + ix as f64 * cell;
                    let cx = xa + 0.5 * cell;
                    let idx = ix + (iy - ja) * nx;
                    if let Some(claim) = plane_claim(&t.a, &t.b, &t.c, cx, cy) {
                        claims_bins[idx].push(StockClaim { comp: cid, claim });
                        *claims += 1;
                    } else if let Some(w) =
                        cell_witness(&t.a, &t.b, &t.c, xa, ya, xa + cell, ya + cell)
                    {
                        witness_bins[idx].push(w);
                        *claims += 1;
                    } else {
                        continue;
                    }
                    if *claims > budget.claims {
                        return Err(Stop::Claims);
                    }
                }
                if *work > budget.work {
                    return Err(Stop::Work(*claims));
                }
            }
        }
        Ok(StockBins { claims: claims_bins, witnesses: witness_bins })
    }

    /// Maximum stock Z-thickness standing in the open recess `(hi, roof)` over
    /// cell `(ix, iy)` (center ray and any off-center cell witnesses minus part
    /// material). Returns `None` if `roof` is non-finite or any component is open.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn recess_thickness(
        &self,
        bins: &StockBins,
        idx: usize,
        (ix, iy): (usize, usize),
        (hi, roof): (f64, f64),
        part_facets: &[Triangle],
        part_spans: &[Span],
        part_active: &[usize],
        stock_active: &[usize],
        work: &mut usize,
    ) -> Option<f64> {
        let center_iv = union_intervals(&bins.claims[idx], hi, roof)?;
        let mut cap = intervals_length(&center_iv);
        let max_recess = (roof - hi).max(0.0);
        if max_recess == 0.0 || cap >= max_recess || bins.witnesses[idx].is_empty() {
            return Some(cap);
        }
        let mut s_claims: Vec<StockClaim> = Vec::new();
        let mut p_claims: Vec<Claim> = Vec::new();
        for &(wx, wy) in &bins.witnesses[idx] {
            if cap >= max_recess {
                break;
            }
            s_claims.clear();
            for &k in stock_active {
                *work = work.saturating_add(1);
                if span_contains(self.spans[k], ix, iy) {
                    let t = &self.facets[k];
                    if let Some(claim) = plane_claim(&t.a, &t.b, &t.c, wx, wy) {
                        s_claims.push(StockClaim { comp: self.comp[k], claim });
                    }
                }
            }
            let stock_iv = union_intervals(&s_claims, hi, roof)?;
            if stock_iv.is_empty() {
                continue;
            }
            p_claims.clear();
            for &k in part_active {
                *work = work.saturating_add(1);
                if span_contains(part_spans[k], ix, iy) {
                    let t = &part_facets[k];
                    if let Some(claim) = plane_claim(&t.a, &t.b, &t.c, wx, wy) {
                        p_claims.push(claim);
                    }
                }
            }
            let w_thick = match crossings_from_claims(&p_claims) {
                Crossings::Paired(pz) => subtract_part_intervals(&stock_iv, &pz),
                Crossings::Open { .. } => intervals_length(&stock_iv),
            };
            cap = cap.max(w_thick);
        }
        Some(cap)
    }
}

fn span_contains(sp: Span, ix: usize, iy: usize) -> bool {
    sp.is_some_and(|(i0, i1, j0, j1)| ix >= i0 && ix <= i1 && iy >= j0 && iy <= j1)
}

/// Column span of a stock facet on the part lattice; `None` if non-finite or wholly outside.
fn stock_span(t: &Triangle, (x0, y0, cell): (f64, f64, f64), nx: usize, ny: usize) -> Span {
    let (a, b, c) = (t.a, t.b, t.c);
    if !(a.is_finite() && b.is_finite() && c.is_finite()) {
        return None;
    }
    let fx = |v: f64| ((v - x0) / cell).floor();
    let fmin_x = fx(a.x.min(b.x).min(c.x));
    let fmax_x = fx(a.x.max(b.x).max(c.x));
    let fmin_y = fy0(a.y.min(b.y).min(c.y), y0, cell);
    let fmax_y = fy0(a.y.max(b.y).max(c.y), y0, cell);
    if fmax_x < 0.0 || fmin_x >= nx as f64 || fmax_y < 0.0 || fmin_y >= ny as f64 {
        return None;
    }
    let i0 = fmin_x.max(0.0) as usize;
    let i1 = fmax_x.clamp(0.0, nx as f64 - 1.0) as usize;
    let j0 = fmin_y.max(0.0) as usize;
    let j1 = fmax_y.clamp(0.0, ny as f64 - 1.0) as usize;
    (i0 < nx && j0 < ny && i0 <= i1 && j0 <= j1).then_some((i0, i1, j0, j1))
}

#[cfg(test)]
mod tests {
    use super::super::kernel::part_surface;
    use super::super::scan_hidden::{ScanBudget, hidden_rest};
    use crate::geometry::{Point3, Triangle};

    fn p(x: f64, y: f64, z: f64) -> Point3 {
        Point3::new(x, y, z)
    }

    fn box_tris(lo: Point3, hi: Point3) -> Vec<Triangle> {
        let (x0, y0, z0, x1, y1, z1) = (lo.x, lo.y, lo.z, hi.x, hi.y, hi.z);
        let quad = |q: [Point3; 4]| [Triangle::new(q[0], q[1], q[2]), Triangle::new(q[0], q[2], q[3])];
        let mut f = Vec::new();
        f.extend(quad([p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)]));
        f.extend(quad([p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), p(x1, y0, z0)]));
        f.extend(quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)]));
        f.extend(quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)]));
        f.extend(quad([p(x1, y1, z0), p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1)]));
        f.extend(quad([p(x0, y1, z0), p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1)]));
        f
    }

    #[test]
    fn banded_hidden_rest_with_stock_matches_whole_lattice_bit_for_bit() {
        let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
        part.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.0)));
        let mut stock = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.7));
        stock.extend(box_tris(p(-6.0, -6.0, 9.0), p(6.0, 6.0, 10.3)));
        let segs = vec![(p(-8.0, 0.0, 13.0), p(8.0, 0.0, 13.0))];
        let arcs = vec![None];
        let (x0, y0, cell, nx, ny) = (-9.0, -9.0, 0.5, 36, 36);
        let top = part_surface(&part, x0, y0, cell, nx, ny);
        let whole = hidden_rest(
            &part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0),
            ScanBudget::SHIPPED, None, Some(&stock),
        )
        .expect("whole");
        let tight = ScanBudget { cells: 300, claims: 600, work: usize::MAX };
        let banded = hidden_rest(
            &part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0),
            tight, None, Some(&stock),
        )
        .expect("banded");
        assert!((whole.0 - 0.7).abs() < 1e-9, "residual thickness 0.7 mm, got {}", whole.0);
        assert_eq!(banded.0.to_bits(), whole.0.to_bits(), "bit-for-bit parity");
        assert_eq!((banded.1.x, banded.1.y), (whole.1.x, whole.1.y));
    }

    fn closed_cyl(r: f64, z_lo: f64, h: f64, tilt_deg: f64, rings: usize, segs: usize) -> Vec<Triangle> {
        let slope = tilt_deg.to_radians().tan();
        let pt = |idx: f64, z: f64| {
            let th = std::f64::consts::TAU * idx.rem_euclid(segs as f64) / segs as f64;
            p(r * th.cos(), r * th.sin() + (z - z_lo) * slope, z)
        };
        let mut tris = Vec::new();
        for ring in 0..rings {
            let (z0, z1) = (z_lo + h * ring as f64 / rings as f64, z_lo + h * (ring + 1) as f64 / rings as f64);
            let off = if ring % 2 == 0 { 0.0 } else { 0.5 };
            for s in 0..segs {
                let i0 = s as f64 + off;
                let (b0, b1, t0, t1) = (pt(i0, z0), pt(i0 + 1.0, z0), pt(i0 + 0.5, z1), pt(i0 + 1.5, z1));
                tris.push(Triangle::new(b0, b1, t0));
                tris.push(Triangle::new(b1, t1, t0));
            }
        }
        let top_off = if rings.is_multiple_of(2) { 0.0 } else { 0.5 };
        for s in 0..segs {
            tris.push(Triangle::new(p(0.0, 0.0, z_lo), pt((s + 1) as f64, z_lo), pt(s as f64, z_lo)));
            let i0 = s as f64 + top_off;
            tris.push(Triangle::new(p(0.0, h * slope, z_lo + h), pt(i0, z_lo + h), pt(i0 + 1.0, z_lo + h)));
        }
        tris
    }

    #[test]
    fn hidden_rest_skips_vertical_curved_wall_chord_sliver() {
        let segs = vec![(p(-8.0, 0.0, 13.0), p(8.0, 0.0, 13.0))];
        let arcs = vec![None];
        // Closed 2-manifold vertical cylinder with 4 staggered rings (sagitta ~ 0.0048 mm):
        // sample across the rim at x ~ 5.0 where staggered wall slivers overlap in XY.
        let part = closed_cyl(5.0, 0.0, 10.0, 0.0, 4, 72);
        let (x0, y0, cell, nx, ny) = (4.99, -0.02, 0.002, 10, 20);
        let top = part_surface(&part, x0, y0, cell, nx, ny);
        let (rest, _) = hidden_rest(&part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, None).expect("judged");
        assert_eq!(rest, 0.0, "vertical curved-wall sliver must not trigger hidden rest, got {rest}");

        // Counter-test: real steep overhang (0.5 mm run >= 0.02 mm) stays reported.
        let mut with_real = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 10.0));
        with_real.push(Triangle::new(p(-2.0, -0.25, 3.0), p(2.0, -0.25, 3.0), p(0.0, 0.25, 7.0)));
        with_real.push(Triangle::new(p(-2.0, -0.25, 4.0), p(2.0, -0.25, 4.0), p(0.0, 0.25, 8.0)));
        let top_real = part_surface(&with_real, -0.05, -0.05, 0.02, 5, 5);
        let (rest_real, _) = hidden_rest(&with_real, &segs, &arcs, &top_real, (-0.05, -0.05, 0.02), 5, 5, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, None).expect("judged");
        assert!(rest_real > 1.0, "real 0.5 mm-run steep overhang must still report hidden rest, got {rest_real}");
    }

    #[test]
    fn hidden_rest_keeps_finely_subdivided_leaning_overhang() {
        let segs = vec![(p(-8.0, 0.0, 17.5), p(8.0, 0.0, 17.5))];
        let arcs = vec![None];
        let check = |part: &[Triangle], (x0, y0, cell, nx, ny): (f64, f64, f64, usize, usize), label: &str| {
            let top = part_surface(part, x0, y0, cell, nx, ny);
            let (rest, _) = hidden_rest(part, &segs, &arcs, &top, (x0, y0, cell), nx, ny, 3.0, (0.04, 0.0), ScanBudget::SHIPPED, None, None).expect("judged");
            assert!(rest > 1.0, "{label}: occluded floor must report hidden rest, got {rest}");
        };
        for &(n, t_junc, z_gap, label) in &[
            (1usize, false, 0.0, "1 strip"), (40, false, 0.0, "40 strips"),
            (60, false, 0.0, "60 strips"), (100, false, 0.0, "100 strips"),
            (100, true, 0.0, "T-junctions"), (100, false, 1e-6, "1e-6 gap"),
        ] {
            let mut part = box_tris(p(-6.0, -6.0, 0.0), p(6.0, 6.0, 2.0));
            let (z_lo, h, run) = (3.0, 11.43, 1.0);
            let mut q = |a: Point3, b: Point3, c: Point3, d: Point3| { part.push(Triangle::new(a, b, c)); part.push(Triangle::new(a, c, d)); };
            q(p(-6.0, -6.0, z_lo), p(-6.0, 0.0, z_lo), p(6.0, 0.0, z_lo), p(6.0, -6.0, z_lo));
            q(p(-6.0, -6.0, z_lo + h), p(6.0, -6.0, z_lo + h), p(6.0, run, z_lo + h), p(-6.0, run, z_lo + h));
            q(p(-6.0, -6.0, z_lo), p(6.0, -6.0, z_lo), p(6.0, -6.0, z_lo + h), p(-6.0, -6.0, z_lo + h));
            for i in 0..n {
                let at = |k: usize| (run * k as f64 / n as f64, z_lo + h * k as f64 / n as f64);
                let ((ya, mut za), (yb, mut zb)) = (at(i), at(i + 1));
                if i % 2 == 1 { za += z_gap; zb += z_gap; }
                let cols = if t_junc { if i % 2 == 0 { 3 } else { 4 } } else { 1 };
                for c in 0..cols {
                    let (xa, xb) = (-6.0 + 12.0 * c as f64 / cols as f64, -6.0 + 12.0 * (c + 1) as f64 / cols as f64);
                    q(p(xa, ya, za), p(xa, yb, zb), p(xb, yb, zb), p(xb, ya, za));
                }
            }
            check(&part, (-2.0, 0.105, 0.2, 20, 4), label);
        }
        // Tilted 2-deg staggered cylinder (50 rings) overhanging a lower ledge at Z = 2
        let mut tilted = box_tris(p(-12.0, -12.0, 0.0), p(12.0, 12.0, 2.0));
        tilted.extend(closed_cyl(10.0, 3.0, 11.43, 2.0, 50, 72));
        check(&tilted, (-0.5, 10.05, 0.05, 20, 6), "tilted 2-deg cylinder");
    }
}
