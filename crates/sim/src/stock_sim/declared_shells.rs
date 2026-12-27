//! #9245: the closed shells of a mesh, by the edges that its facets share - our own design notes (a closed shell uses each edge the same number of times in each direction), no vendor material consulted.
//!
//! Two shells of one model can overlap. In a column, the surfaces of one shell
//! then lie between those of the other one, and a rule that reads them as one
//! list finds a hollow that is not there. Each shell alone has no such column.
//!
//! - **An edge joins two facets** when they are the only two on it and run along
//!   it in opposite directions. An edge with more facets is where two shells
//!   touch: it joins none, and each shell holds together through its other edges.
//! - **What is not closed is kept apart.** A torn mesh, or one whose facets do
//!   not meet at equal corners, has no inside that a count can tell.
//! - **Closed bodies can read as not closed.** Two that share a whole face, and a
//!   body that is in the model two times, have edges with four facets, and no such
//!   edge joins. That is the strict side. A shared face is not taken out: it can be
//!   the only surface that shows the material of a model with a missing side.

use std::collections::HashMap;

use crate::geometry::{Point3, Triangle};

/// The facets of a mesh, by shell.
pub(super) struct Shells {
    /// Each closed shell.
    pub(super) closed: Vec<Vec<Triangle>>,
    /// The facets that are in no closed shell.
    pub(super) open: Vec<Triangle>,
}

/// A corner by the bits of its numbers.
type Corner = [u64; 3];

fn corner(p: Point3) -> Corner {
    // A sum with 0 makes one zero of the two.
    [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits())
}

/// The shells of `facets`. A facet with two equal corners has no area and is
/// left out.
pub(super) fn shells(facets: &[Triangle]) -> Shells {
    let mut edges: HashMap<(Corner, Corner), Vec<(usize, i32)>> = HashMap::new();
    let mut flat = vec![false; facets.len()];
    for (i, f) in facets.iter().enumerate() {
        let [a, b, c] = [f.a, f.b, f.c].map(corner);
        if a == b || b == c || c == a {
            flat[i] = true;
            continue;
        }
        for (p, q) in [(a, b), (b, c), (c, a)] {
            edges.entry((p.min(q), p.max(q))).or_default().push((i, if p < q { 1 } else { -1 }));
        }
    }
    let mut up: Vec<usize> = (0..facets.len()).collect();
    for uses in edges.values() {
        if let [(i, m), (j, n)] = uses[..]
            && m != n
        {
            let (a, b) = (root(&mut up, i), root(&mut up, j));
            up[a] = b;
        }
    }
    let roots: Vec<usize> = (0..facets.len()).map(|i| root(&mut up, i)).collect();
    let mut torn = vec![false; facets.len()];
    for uses in edges.values() {
        let mut ways: Vec<(usize, i32)> = uses.iter().map(|(i, way)| (roots[*i], *way)).collect();
        ways.sort_unstable();
        for of_shell in ways.chunk_by(|a, b| a.0 == b.0) {
            torn[of_shell[0].0] |= of_shell.iter().map(|(_, way)| way).sum::<i32>() != 0;
        }
    }
    let mut out = Shells { closed: Vec::new(), open: Vec::new() };
    let mut at: HashMap<usize, usize> = HashMap::new();
    for (i, f) in facets.iter().enumerate().filter(|(i, _)| !flat[*i]) {
        if torn[roots[i]] {
            out.open.push(*f);
            continue;
        }
        let k = *at.entry(roots[i]).or_insert_with(|| {
            out.closed.push(Vec::new());
            out.closed.len() - 1
        });
        out.closed[k].push(*f);
    }
    out
}

/// The root of `i` in `up`, with a shorter way to it for the next call.
fn root(up: &mut [usize], mut i: usize) -> usize {
    while up[i] != i {
        up[i] = up[up[i]];
        i = up[i];
    }
    i
}
