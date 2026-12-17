//! The methods of one convex atom of the cutter stack (split out of `probe.rs` for the
//! 400-line rule): its radius at a height, and the largest radius over a span.
//! Plain solid-of-revolution geometry; our own design, no vendor source.

use super::{Atom, Prof};

impl Atom {
    pub(in crate::verify) fn rho(&self, z: f64) -> f64 {
        let s = (z - self.z0).max(0.0);
        match self.prof {
            Prof::Flat(r) => r,
            Prof::Bull { flat, cr } => {
                let t = (cr - s).clamp(0.0, cr);
                flat + (cr * cr - t * t).max(0.0).sqrt()
            }
            Prof::Cone { k, r } => (k * s).min(r),
            Prof::Frustum { r0, k, r } => (r0 + k * s).min(r),
            Prof::Dove { r, k } => (r - k * s).max(0.0),
            Prof::Zone { rc, sc, rad } => {
                let e = s - sc;
                (rc + (rad * rad - e * e).max(0.0).sqrt()).max(0.0)
            }
            Prof::Ball(r) => (2.0 * r * s - s * s).max(0.0).sqrt(),
        }
    }

    /// The largest radius over heights `[lo, hi]`: the top's for the
    /// non-decreasing profiles, the bottom's for a dovetail, the
    /// equator's for a ball or torus zone whose span holds it.
    pub(in crate::verify) fn rho_peak(&self, lo: f64, hi: f64) -> f64 {
        match self.prof {
            Prof::Flat(_) | Prof::Bull { .. } | Prof::Cone { .. } | Prof::Frustum { .. } => self.rho(hi),
            Prof::Dove { .. } => self.rho(lo),
            Prof::Zone { rc, sc, rad } => {
                let eq = self.z0 + sc;
                if lo <= eq && eq <= hi { (rc + rad).max(0.0) } else { self.rho(lo).max(self.rho(hi)) }
            }
            Prof::Ball(r) => {
                let eq = self.z0 + r;
                if lo <= eq && eq <= hi { r } else { self.rho(lo).max(self.rho(hi)) }
            }
        }
    }

    pub(in crate::verify) fn rho_max(&self) -> f64 {
        match self.prof {
            Prof::Flat(r) | Prof::Cone { r, .. } | Prof::Frustum { r, .. } | Prof::Dove { r, .. } | Prof::Ball(r) => r,
            Prof::Bull { flat, cr } => flat + cr,
            Prof::Zone { rc, rad, .. } => (rc + rad).max(0.0),
        }
    }

    pub(in crate::verify) fn is_flat(&self) -> bool {
        matches!(self.prof, Prof::Flat(_))
    }
}
