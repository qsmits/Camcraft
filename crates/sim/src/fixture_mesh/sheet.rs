//! A surface with nothing behind it (#9034). Some exporters write each
//! facet two times, one time in each winding. The edges of such a mesh pair
//! up, so [`FixtureMesh::build`] takes it as closed, but each ray crosses
//! the two copies and every point reads as outside: the solid is empty.
//!
//! Provenance: our own design on the inside test of `ray`. No vendor
//! material.
//!
//! ## The law here
//!
//! - **A wall between two bodies is no sheet.** Two boxes that share a face
//!   also write it in the two windings. There is steel on its two sides, and
//!   the inside test is right. A pair counts only when no side of it is
//!   solid.

use std::collections::HashSet;

use super::gjk::{add, cross, dot, scale, sub, V};
use super::{key, FixtureMesh};

/// How far from the facet its two sides are read, in pads of the mesh.
const PADS: f64 = 1e3;

/// The corners of `t` from the lowest one on, in its winding.
fn wound(t: &[V; 3]) -> [[u64; 3]; 3] {
    let [a, b, c] = t.map(key);
    if a <= b && a <= c {
        [a, b, c]
    } else if b <= c {
        [b, c, a]
    } else {
        [c, a, b]
    }
}

impl FixtureMesh {
    /// Does this mesh have a facet that is drawn in the two windings with
    /// nothing solid on either side? Then [`Self::contains`] cannot say what
    /// is inside that surface.
    #[must_use]
    pub fn has_sheet(&self) -> bool {
        let all: HashSet<_> = self.tris.iter().map(wound).collect();
        self.tris.iter().any(|t| {
            let [a, b, c] = wound(t);
            // One of the two copies is enough.
            if b > c || !all.contains(&[a, c, b]) {
                return false;
            }
            let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            let l = dot(n, n).sqrt();
            if !(l.is_finite() && l > 1e-12) {
                return false;
            }
            let mid = scale(add(add(t[0], t[1]), t[2]), 1.0 / 3.0);
            let off = scale(n, PADS * self.pad / l);
            !super::ray::inside(self, add(mid, off)) && !super::ray::inside(self, sub(mid, off))
        })
    }
}
