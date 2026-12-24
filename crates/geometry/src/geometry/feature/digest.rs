//! Mesh digests for geometric comparison and facet-indexed results.
//! Provenance: CamCraft's feature weld and body winding checks.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::{Pos, Triangle, weld_pos};

/// Order-free digest of welded corners. A re-export can retain this
/// digest and its face ids while changing every facet index.
#[must_use]
pub fn digest_of(facets: &[Triangle]) -> u64 {
    let mut digs: Vec<u64> = Vec::with_capacity(facets.len());
    for tri in facets {
        let mut corners: [Option<Pos>; 3] = [
            weld_pos(&[tri.a.x, tri.a.y, tri.a.z]),
            weld_pos(&[tri.b.x, tri.b.y, tri.b.z]),
            weld_pos(&[tri.c.x, tri.c.y, tri.c.z]),
        ];
        corners.sort_unstable(); // None first, then lattice order
        let mut h = DefaultHasher::new();
        corners.as_slice().hash(&mut h);
        digs.push(h.finish());
    }
    digs.sort_unstable();
    let mut h = DefaultHasher::new();
    facets.len().hash(&mut h);
    digs.hash(&mut h);
    h.finish()
}

/// Mesh key for facet-indexed maps. Keep the corner order (winding)
/// and original coordinates, including differences finer than the weld.
#[must_use]
pub fn ordered_digest_of(tris: &[Triangle]) -> u64 {
    let mut h = DefaultHasher::new();
    tris.len().hash(&mut h);
    for t in tris {
        for p in [t.a, t.b, t.c] {
            p.x.to_bits().hash(&mut h);
            p.y.to_bits().hash(&mut h);
            p.z.to_bits().hash(&mut h);
        }
    }
    h.finish()
}
