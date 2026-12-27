//! #9286: the columns of a mesh that is not closed where a top or a bottom is missing, told by the walls beside them - our own design notes (a level line that starts in air crosses the walls of a closed body out as often as in), no vendor material consulted.
//!
//! A box without its top and its bottom has no surface in its columns. Only its
//! walls are there, and they tell the material from a bore.
//!
//! - **A level line from the column to the outside.** It crosses each wall into
//!   the material or out of it. In air the two are equal in number, so the bore of
//!   a closed body stays air, also where its facets do not meet at equal corners.
//! - **All heights are read.** The mesh is cut by an upright plane, and the cut is
//!   a set of directed lines. A line from Z `a` to Z `b` counts one from `a` up
//!   and one less from `b` up. What stays at a height after all the lines on one
//!   side of the column is the count of the level line there.
//! - **Four sides.** A wall can be missing too, so the lines go to X-, X+, Y- and
//!   Y+. One that is not equal is enough: that is the strict side. Air beside a
//!   missing wall can then read as material.
//! - **Between its own surfaces a column can be material.** There a count that is
//!   not equal is right. Over the highest and under the lowest one it is not.

use super::declared_gaps::UNDER;
use crate::geometry::{Point3, Triangle};

/// How far a column is moved to the middle of the block before it is read, mm.
/// Corners lie at round numbers, and so do columns: a plane through a corner
/// that two facets give with different noise would cut one of them only. A
/// column on the side of the block also comes inside by this.
const INWARD: f64 = 7.3e-5;

/// The least height of an opening, mm. The numbers of an STL file are short, so a
/// corner in the middle of an edge is not on that edge. On a steep edge that is
/// much more in height than across, and the walls beside it do not cancel there.
const LEAST: f64 = 0.01;

/// For each point (`xs[i]`, `ys[j]`), row by row: is a surface of the facets
/// `open` missing in that column? `lo` and `hi` are the bounds of the whole
/// block. `xs` and `ys` do not descend.
pub(super) fn missing(open: &[Triangle], (lo, hi): (Point3, Point3), xs: &[f64], ys: &[f64]) -> Vec<bool> {
    let inward = |v: &[f64], lo: f64, hi: f64| -> Vec<f64> {
        v.iter().map(|x| if *x > (lo + hi) * 0.5 { x - INWARD } else { x + INWARD }).collect()
    };
    let (us, vs) = (inward(xs, lo.x, hi.x), inward(ys, lo.y, hi.y));
    let mut out = vec![false; xs.len() * ys.len()];
    let corners = |f: &Triangle| [f.a, f.b, f.c];
    let along_x = open.iter().map(|f| corners(f).map(|p| [p.x, p.y, p.z]));
    read(along_x, &us, &vs, |i, j| out[i + j * xs.len()] = true);
    let along_y = open.iter().map(|f| corners(f).map(|p| [p.y, p.x, p.z]));
    read(along_y, &vs, &us, |j, i| out[i + j * xs.len()] = true);
    out
}

/// A point of a plane cut: along the level line, and up.
type Flat = (f64, f64);

/// Reads the level lines along the first number of each corner, in the planes
/// where the second one is `vs[j]`, and gives `found` each column (`us[i]`,
/// `vs[j]`) that misses a surface.
fn read(facets: impl Iterator<Item = [[f64; 3]; 3]>, us: &[f64], vs: &[f64], mut found: impl FnMut(usize, usize)) {
    let mut rows: Vec<Vec<(Flat, Flat)>> = vec![Vec::new(); vs.len()];
    for [a, b, c] in facets {
        let (low, high) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
        for j in vs.partition_point(|v| *v < low)..vs.partition_point(|v| *v < high) {
            // One edge goes up through the plane and one goes down.
            let (mut start, mut end) = (None, None);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                match (p[1] > vs[j], q[1] > vs[j]) {
                    (false, true) => start = Some(cut(p, q, vs[j])),
                    (true, false) => end = Some(cut(q, p, vs[j])),
                    _ => {}
                }
            }
            if let (Some(start), Some(end)) = (start, end) {
                rows[j].push((start, end));
            }
        }
    }
    for (j, lines) in rows.iter().enumerate() {
        read_row(lines, us, |i| found(i, j));
    }
}

/// The point of the edge from `p` to `q` in the plane `v`. `p` is not over the
/// plane, so the two facets of an edge give the same numbers.
fn cut(p: [f64; 3], q: [f64; 3], v: f64) -> Flat {
    let t = (v - p[1]) / (q[1] - p[1]);
    (p[0] + t * (q[0] - p[0]), p[2] + t * (q[2] - p[2]))
}

/// One plane: gives `found` each column `us[i]` with a count over its highest or
/// under its lowest surface.
fn read_row(lines: &[(Flat, Flat)], us: &[f64], mut found: impl FnMut(usize)) {
    if lines.is_empty() {
        return;
    }
    // What the lines count between two columns, and the surfaces in each column.
    let mut between: Vec<Vec<(f64, i32)>> = vec![Vec::new(); us.len() + 1];
    let mut own = vec![(f64::INFINITY, f64::NEG_INFINITY); us.len()];
    for (from, to) in lines {
        let place = |p: &Flat| us.partition_point(|u| *u < p.0);
        let (first, last) = (place(from), place(to));
        between[first].push((from.1, 1));
        between[last].push((to.1, -1));
        for i in first.min(last)..first.max(last) {
            let t = (us[i] - from.0) / (to.0 - from.0);
            let z = from.1 + t * (to.1 - from.1);
            own[i] = (own[i].0.min(z), own[i].1.max(z));
            // The line ends on the one side of the column and starts on the other.
            let way = if first < last { 1 } else { -1 };
            between[i].push((z, -way));
            between[i + 1].push((z, way));
        }
    }
    let mut count = Vec::new();
    for i in 0..us.len() {
        between[i].iter().for_each(|(z, n)| add(&mut count, *z, *n));
        if is_open(&count, own[i]) {
            found(i);
        }
    }
    count.clear();
    for i in (0..us.len()).rev() {
        between[i + 1].iter().for_each(|(z, n)| add(&mut count, *z, *n));
        if is_open(&count, own[i]) {
            found(i);
        }
    }
}

/// Adds `n` from `z` up to `count`, which ascends. Two heights within the noise
/// are one, and a height where nothing changes goes out.
fn add(count: &mut Vec<(f64, i32)>, z: f64, n: i32) {
    let at = count.partition_point(|c| c.0 < z - UNDER);
    match count.get_mut(at).filter(|c| c.0 <= z + UNDER) {
        Some(c) => {
            c.1 += n;
            if c.1 == 0 {
                count.remove(at);
            }
        }
        None => count.insert(at, (z, n)),
    }
}

/// Is the count not zero at the heights under `lowest` or over `highest`, for more
/// than [`LEAST`] without a break? For a column without a surface that is each
/// height.
fn is_open(count: &[(f64, i32)], (lowest, highest): (f64, f64)) -> bool {
    let (mut net, mut from) = (0, 0.0);
    count.iter().any(|(z, n)| {
        let was = net;
        net += n;
        if was == 0 {
            from = *z;
        }
        was != 0 && (z.min(lowest) - from > LEAST || z - from.max(highest) > LEAST)
    })
}
