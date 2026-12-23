//! Canonical ring keys for selection stitching. Provenance: Booth’s minimum rotation algorithm.

/// Rotate- and mirror-canonical form of a quantized ring: the
/// lexicographic minimum over its 2n walks. Compared exactly, never by
/// hash - a colliding dedupe key would silently drop a real boundary.
pub(crate) fn canon_ring(ring: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let n = ring.len();
    if n == 0 {
        return Vec::new();
    }
    // Booth's minimum-rotation scan is linear. The old walk allocated 2n
    // whole rings and compared them, quadratic work on every face pick and
    // every Geometry-panel redraw for a finely tessellated boundary.
    let forward = minimum_rotation(ring);
    let reversed: Vec<_> = ring.iter().rev().copied().collect();
    let backward = minimum_rotation(&reversed);
    let a: Vec<_> = (0..n).map(|k| ring[(forward + k) % n]).collect();
    let b: Vec<_> = (0..n).map(|k| reversed[(backward + k) % n]).collect();
    a.min(b)
}

fn minimum_rotation(ring: &[(i64, i64)]) -> usize {
    let n = ring.len();
    let (mut i, mut j, mut k) = (0, 1, 0);
    while i < n && j < n && k < n {
        match ring[(i + k) % n].cmp(&ring[(j + k) % n]) {
            std::cmp::Ordering::Equal => k += 1,
            std::cmp::Ordering::Greater => {
                i += k + 1;
                if i <= j {
                    i = j + 1;
                }
                k = 0;
            }
            std::cmp::Ordering::Less => {
                j += k + 1;
                if j <= i {
                    j = i + 1;
                }
                k = 0;
            }
        }
    }
    i.min(j) % n
}
