//! The hold law of a punch held by one tab (flow slice 53c-1 review,
//! B1): the tab holds the punch only while the waste on the tab's far
//! side stays one piece with the plate. The main cut's kerf burns a band
//! two kerf offsets wide round the punch. Where two stretches of the
//! profile face each other across the waste closer than four offsets -
//! the mouth of a pocket, a neck - their bands meet and cut the waste
//! inside loose from the plate. A tab inside such a pocket holds the
//! punch to a loose piece: the punch is loose through every skim. It is
//! refused by name.
//!
//! The burned region is the main cut's wire ring grown by its kerf
//! offset (the wire's disc swept along its centre), plus the lead's
//! strip, grown a further arc tolerance so a round's flattening never
//! leaves a link that is not there. The gap at the tab is counted as
//! burned: it lies between the punch and the waste the tab holds, and
//! joins nothing else. The waste the tab holds must lie outside every
//! loop of that region - in the plate, not in a hole of the burned band
//! (a loose piece) and not in the band itself.
//!
//! Provenance: plain 2D region geometry (the polygon offset of
//! `geo2d::Region`, a ray-crossing point test). Our own code.

use super::super::ring::dist;
use crate::geo2d::{GeoError, Loop, Point2, Region, ARC_TOL};
use crate::geometry::Point3;
use crate::machining2d::GenError;

/// How far (mm) past the burned band's own edge the waste beyond the tab
/// is probed: one micron past the arc tolerance the band is grown by.
const PROBE: f64 = ARC_TOL + 1e-3;

/// The refusal (module head), at the tab `at`, the main cut at offset `k`.
fn loose(at: Point2, k: f64, z: f64) -> GenError {
    GenError::invalid_at(
        format!(
            "wire contour: tab 1 at X{:.3} Y{:.3} would hold the punch to a piece of waste that the main cut cuts loose from the plate - the kerf ({:.4} mm wide) burns through every link between the waste at the tab and the plate (a pocket mouth or neck under {:.4} mm, two kerf widths), so the punch would be loose through the skims; move the tab to where the profile is wider, where the waste beyond the tab stays joined to the plate",
            at.x,
            at.y,
            2.0 * k,
            4.0 * k
        ),
        Point3::new(at.x, at.y, z),
    )
}

/// Even-odd ray crossing: is `p` inside the polygon `pts`?
fn inside(pts: &[Point2], p: Point2) -> bool {
    let n = pts.len();
    let mut hit = false;
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                hit = !hit;
            }
        }
    }
    hit
}

/// The main cut's burned region (module head): `ring` grown by `k`, and
/// the lead `lead` as a strip of half-width `k`, run on by `k` past each
/// end (the wire's disc at the start hole and at the foot).
fn burned(ring: &[Point2], lead: (Point2, Point2), k: f64) -> Result<Region, GeoError> {
    let grown = Region::new(vec![Loop::new(ring.to_vec())?])?.offset(k + ARC_TOL)?;
    let (a, b) = lead;
    let l = dist(a, b);
    if !(l.is_finite() && l > 0.0) {
        return Ok(grown);
    }
    let h = k + ARC_TOL;
    let (dx, dy) = ((b.x - a.x) / l * h, (b.y - a.y) / l * h);
    let (a, b) = (Point2::new(a.x - dx, a.y - dy), Point2::new(b.x + dx, b.y + dy));
    let (nx, ny) = (-dy, dx);
    let strip = Loop::new(vec![Point2::new(a.x + nx, a.y + ny), Point2::new(a.x - nx, a.y - ny), Point2::new(b.x - nx, b.y - ny), Point2::new(b.x + nx, b.y + ny)])?;
    grown.union(&Region::new(vec![strip])?)
}

/// The hold law (module head) after the main cut on the wire ring `ring`
/// at offset `k`, threaded along `lead`: the waste just beyond the tab's
/// bridge `bridge` (the tab's material in the rough kerf's band, its
/// outer edge `bridge[2]`-`bridge[3]`) must stay in the plate.
pub(crate) fn tab_holds(ring: &[Point2], lead: (Point2, Point2), bridge: &[Point2; 4], k: f64, at: Point2, z: f64) -> Result<(), GenError> {
    let region = burned(ring, lead, k).map_err(|e| {
        GenError::Invalid(format!("wire contour: the hold of tab 1 on the plate cannot be judged ({e}) - move the tab or the start hole"))
    })?;
    let (o0, o1) = (bridge[3], bridge[2]);
    let (ux, uy) = (bridge[3].x - bridge[0].x, bridge[3].y - bridge[0].y);
    let u = ux.hypot(uy);
    if !(u.is_finite() && u > 0.0) {
        return Err(loose(at, k, z));
    }
    let probe = Point2::new(0.5 * (o0.x + o1.x) + ux / u * PROBE, 0.5 * (o0.y + o1.y) + uy / u * PROBE);
    if !(probe.x.is_finite() && probe.y.is_finite()) || region.loops().iter().any(|l| inside(l.points(), probe)) {
        return Err(loose(at, k, z));
    }
    Ok(())
}
