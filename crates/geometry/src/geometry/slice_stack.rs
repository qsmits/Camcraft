//! Candidate facets for repeated horizontal cuts. Provenance: augmented
//! interval trees and the same half-open plane rule as the parent slicer.

use super::{SliceError, Triangle, beyond_horizon, material_above_of, slice_plain};
use crate::geo2d::Region;
use std::ops::Range;

/// The split plane of each subtree is the median lower end. Its upper
/// bound covers *all* its triangles, including those spanning the split.
struct Span {
    lo: f64,
    hi: f64,
    ceiling: f64,
    index: usize,
}

fn augment(spans: &mut [Span]) -> f64 {
    let (left, tail) = spans.split_at_mut(spans.len() / 2);
    let Some((mid, right)) = tail.split_first_mut() else {
        return f64::NEG_INFINITY;
    };
    mid.ceiling = mid.hi.max(augment(left)).max(augment(right));
    mid.ceiling
}

fn candidates(spans: &[Span], z: f64, hits: &mut Vec<usize>) {
    let (left, tail) = spans.split_at(spans.len() / 2);
    let Some((mid, right)) = tail.split_first() else { return };
    // The highest vertex might snap UP to the plane. A lower endpoint
    // already at the plane can never snap below it.
    if z - mid.ceiling > super::MAX_Z_SNAP {
        return;
    }
    candidates(left, z, hits);
    if mid.lo < z {
        if z - mid.hi <= super::MAX_Z_SNAP {
            hits.push(mid.index);
        }
        candidates(right, z, hits);
    }
}

/// A mesh and its solid ranges at many heights. The index borrows its
/// inputs so it can never be used to section a different part.
pub struct SectionStack<'a> {
    facets: &'a [Triangle],
    bodies: &'a [Range<usize>],
    spans: Vec<Span>,
}

impl<'a> SectionStack<'a> {
    /// A bad vertex outside a queried slab must still fail the complete
    /// mesh check. For invalid inputs or overlapping ranges keep the
    /// ordinary reader (and its diagnostics).
    pub fn new(facets: &'a [Triangle], bodies: &'a [Range<usize>]) -> Option<Self> {
        // An empty list denotes the whole mesh. Otherwise every facet
        // must belong to exactly one body, in storage order.
        let mut next = 0;
        for body in bodies {
            if body.start != next || body.is_empty() || body.end > facets.len() {
                return None;
            }
            next = body.end;
        }
        if !bodies.is_empty() && next != facets.len() {
            return None;
        }
        let mut spans = Vec::with_capacity(facets.len());
        for (index, t) in facets.iter().enumerate() {
            if [t.a, t.b, t.c].iter().any(|&p| !p.is_finite() || beyond_horizon(p)) {
                return None;
            }
            spans.push(Span {
                lo: t.a.z.min(t.b.z).min(t.c.z),
                hi: t.a.z.max(t.b.z).max(t.c.z),
                ceiling: f64::NEG_INFINITY,
                index,
            });
        }
        spans.sort_unstable_by(|a, b| a.lo.total_cmp(&b.lo));
        augment(&mut spans);
        Some(Self { facets, bodies, spans })
    }

    /// The ordinary first probe, preserving facet order for endpoint
    /// welding. Never ask a cropped mesh to prove that a shell is closed.
    /// On *any* error use all the facets for the union retry and nudges.
    fn first_probe(&self, z: f64) -> Result<(Region, usize), SliceError> {
        let mut hits = Vec::new();
        candidates(&self.spans, z, &mut hits);
        hits.sort_unstable();
        let triangles: Vec<_> = hits.iter().map(|&i| self.facets[i]).collect();
        if self.bodies.len() < 2 {
            return Ok((slice_plain(&triangles, z)?, hits.len()));
        }
        let mut section: Option<Region> = None;
        for body in self.bodies {
            let from = hits.partition_point(|&i| i < body.start);
            let to = hits.partition_point(|&i| i < body.end);
            if from == to {
                continue;
            }
            let r = slice_plain(&triangles[from..to], z)?;
            if !r.is_empty() {
                section = Some(match section {
                    None => r,
                    Some(a) => a.union(&r)?,
                });
            }
        }
        Ok((section.unwrap_or_default(), hits.len()))
    }

    /// Identical to [`material_above_of`], plus the number of facets
    /// charged for this section (the full mesh on the retry path).
    pub fn above(&self, z: f64) -> (Result<Region, SliceError>, usize) {
        if z.is_finite()
            && let Ok((section, count)) = self.first_probe(z + super::slice_overhead::FIRST_PROBE)
        {
            return (Ok(section), count);
        }
        (material_above_of(self.facets, self.bodies, z), self.facets.len())
    }
}

#[cfg(test)]
#[path = "slice_stack_tests.rs"]
mod tests;
