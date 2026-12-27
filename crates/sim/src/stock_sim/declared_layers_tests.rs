//! Pins of [`super::uncovered_tops`] (#9199): our own synthetic blocks.

use super::*;
use crate::geometry::cube;
use crate::stock_sim::{DeclaredGaps, Dexel};

fn slab(x0: f64, x1: f64, z0: f64, z1: f64) -> Vec<Triangle> {
    cube(Point3::new(x0, -10.0, z0), Point3::new(x1, 10.0, z1)).facets.to_vec()
}

/// A channel that lies on its side: open to X10, with a leg over it, a leg under
/// it, and a wall at X-10 to X-5.
fn lying_channel() -> Vec<Triangle> {
    [slab(-10.0, -5.0, 0.0, 30.0), slab(-5.0, 10.0, 20.0, 30.0), slab(-5.0, 10.0, 0.0, 10.0)].concat()
}

fn at(declared: &[Triangle], carried: &[Triangle], x: f64) -> Option<f64> {
    uncovered_tops(declared, carried, &[x], &[0.3]).map(|t| t[0])
}

#[test]
fn material_between_two_layers_is_read() {
    let full = slab(-10.0, 10.0, 0.0, 30.0);
    let legs = lying_channel();
    assert_eq!(at(&full, &legs, 3.0), Some(20.0), "the hollow, up to the leg over it");
    assert_eq!(at(&full, &legs, -7.0), Some(f64::NEG_INFINITY), "the wall is one layer");
    assert_eq!(at(&legs, &legs, 3.0), Some(f64::NEG_INFINITY), "the same model");
    assert_eq!(at(&slab(-10.0, 10.0, 0.0, 9.0), &legs, 3.0), Some(f64::NEG_INFINITY), "inside the lower leg");
    assert_eq!(at(&slab(-10.0, 10.0, 12.0, 14.0), &legs, 3.0), Some(14.0), "inside the hollow");
    assert_eq!(at(&slab(-10.0, 10.0, -5.0, 9.0), &legs, 3.0), Some(0.0), "under the lower leg");
    assert_eq!(at(&legs, &full, 3.0), None, "a convex stock has one layer");
}

/// A mesh with its facets the other way round has the same layers.
#[test]
fn a_mesh_that_is_inside_out_reads_the_same() {
    let full = slab(-10.0, 10.0, 0.0, 30.0);
    let turned: Vec<Triangle> = lying_channel().iter().map(|f| Triangle::new(f.a, f.c, f.b)).collect();
    assert_eq!(at(&full, &turned, 3.0), Some(20.0));
}

/// The leg over the hollow was cut away: the column stands to the lower leg, and
/// the declared material in the hollow is present up to the cut leg.
#[test]
fn a_hollow_under_a_cut_leg_is_a_gap() {
    let grid = Dexel::block(-10.0, -10.0, 10.0, 10.0, 30.0, 0.5).expect("grid");
    let left = grid.with_tops(&vec![10.0; grid.nx * grid.ny]);
    let gaps = DeclaredGaps::of(&grid, &slab(-10.0, 10.0, 0.0, 30.0), &lying_channel()).expect("readable");
    let filled = gaps.expect("a gap").fill(&left, Ok).expect("filled");
    let top = |x: f64| filled.top_at(filled.col(crate::geo2d::Point2::new(x, 0.25)).expect("on the grid"));
    assert_eq!([top(3.25), top(-7.25)], [20.0, 10.0]);
}

fn stack(spans: &[(f64, f64)]) -> Vec<Triangle> {
    spans.iter().flat_map(|(a, b)| slab(-10.0, 10.0, *a, *b)).collect()
}

/// #9245: each of these models fills Z0 to Z30, however its shells overlap.
#[test]
fn shells_that_overlap_leave_no_hollow() {
    for (what, spans) in [
        ("one box", &[(0.0, 30.0)][..]),
        ("three that touch", &[(20.0, 30.0), (10.0, 20.0), (0.0, 10.0)]),
        ("two that overlap", &[(12.0, 30.0), (0.0, 18.0)]),
        ("one in the other", &[(0.0, 30.0), (12.0, 18.0)]),
        ("three in a chain", &[(20.0, 30.0), (5.0, 25.0), (0.0, 10.0)]),
        ("a chain with tops at one height", &[(20.0, 30.0), (5.0, 30.0), (0.0, 10.0)]),
        ("tops and bottoms at one height", &[(0.0, 30.0), (20.0, 30.0), (0.0, 10.0)]),
    ] {
        // X3 is in a facet, and at X0.3 the two facets of each top meet.
        for x in [3.0, 0.3] {
            assert_eq!(at(&stack(spans), &lying_channel(), x), Some(20.0), "{what} at X{x}");
        }
    }
}

/// #9245: a true hollow stays one. The facets are in another order, so the two
/// meshes are not equal one by one and the shells are counted.
#[test]
fn a_hollow_of_the_declared_model_stays_a_hollow() {
    let legs = lying_channel();
    let turned: Vec<Triangle> = legs.iter().rev().copied().collect();
    for x in [3.0, -7.0, 0.3] {
        assert_eq!(at(&turned, &legs, x), Some(f64::NEG_INFINITY), "X{x}");
    }
    let apart = stack(&[(20.0, 30.0), (0.0, 10.0)]);
    assert_eq!(at(&apart, &legs, 3.0), Some(f64::NEG_INFINITY), "two legs with no wall");
}

/// #9245: a mesh that is not closed has no layers to count. It is solid from its
/// highest to its lowest surface, but not where it is the carried mesh itself.
#[test]
fn a_torn_model_is_solid() {
    let torn: Vec<Triangle> = [(20.0, 30.0), (0.0, 10.0)]
        .iter()
        // Without one facet of the side at X-10.
        .flat_map(|(a, b)| {
            let mut leg = slab(-10.0, 10.0, *a, *b);
            let side = leg.iter().position(|f| [f.a, f.b, f.c].iter().all(|p| p.x < -9.0)).expect("a side");
            leg.remove(side);
            leg
        })
        .collect();
    assert_eq!(at(&torn, &lying_channel(), 3.0), Some(20.0));
    assert_eq!(at(&torn, &torn, 3.0), Some(f64::NEG_INFINITY), "the same mesh");
}

/// A leg without the two facets at the height `side`.
fn open_at(z0: f64, z1: f64, side: f64) -> Vec<Triangle> {
    let mut leg = slab(-10.0, 10.0, z0, z1);
    leg.retain(|f| [f.a, f.b, f.c].iter().any(|p| (p.z - side).abs() > 1e-9));
    assert_eq!(leg.len(), 10, "two facets at Z{side}");
    leg
}

/// #9245: a part that is not closed does not go in and out in turn in a column
/// where its top or its bottom is missing. That column is solid through all of
/// the declared stock, also where another body in it has the two.
#[test]
fn a_missing_top_or_bottom_is_solid() {
    for (what, facets) in [
        ("open at its top, round a small closed body", [open_at(0.0, 30.0, 30.0), slab(-10.0, 10.0, 2.0, 5.0)].concat()),
        ("open at its bottom, round a small closed body", [open_at(0.0, 30.0, 0.0), slab(-10.0, 10.0, 24.0, 28.0)].concat()),
        // From the top down: an underside, then a top.
        ("two open bodies, each without its far side", [open_at(12.0, 30.0, 30.0), open_at(0.0, 8.0, 0.0)].concat()),
        ("open at its top, in a closed body", [open_at(0.0, 18.0, 18.0), slab(-10.0, 10.0, 12.0, 30.0)].concat()),
        ("open at its bottom, in a closed body", [open_at(12.0, 30.0, 12.0), slab(-10.0, 10.0, 0.0, 18.0)].concat()),
        // They overlap: the top of the one and the bottom of the other are in the leg.
        ("two open bodies that overlap in the lower leg", [open_at(0.0, 9.0, 0.0), open_at(6.0, 30.0, 30.0)].concat()),
        ("one body, open at its top", open_at(0.0, 30.0, 30.0)),
        ("one body, open at its bottom", open_at(0.0, 30.0, 0.0)),
    ] {
        for x in [3.0, 0.3] {
            assert_eq!(at(&facets, &lying_channel(), x), Some(20.0), "{what} at X{x}");
        }
    }
    // A convex carried stock has one layer, and the missing top is over it.
    assert_eq!(at(&open_at(0.0, 30.0, 30.0), &slab(-10.0, 10.0, 0.0, 10.0), 3.0), Some(30.0), "over a convex stock");
}

/// #9245: only the floor of a body is there, so no wall tells that its top is
/// missing. The one surface of the column cannot be counted: the column is solid to
/// the top of the declared stock, which another body gives here.
#[test]
fn a_surface_with_no_wall_beside_it_is_solid_to_the_top() {
    let mut floor = slab(-10.0, 10.0, 0.0, 30.0);
    floor.retain(|f| [f.a, f.b, f.c].iter().all(|p| p.z.abs() < 1e-9));
    assert_eq!(floor.len(), 2, "the two facets at Z0");
    let far = [floor, slab(40.0, 44.0, 0.0, 30.0)].concat();
    for x in [3.0, 0.3] {
        assert_eq!(at(&far, &lying_channel(), x), Some(20.0), "X{x}");
    }
}

/// A leg without its top and its bottom, and without each side of `gone`, by its
/// X and Y: a side at X10 is `(10.0, 0.0)`.
fn tube(z0: f64, z1: f64, gone: &[(f64, f64)]) -> Vec<Triangle> {
    let mut leg = slab(-10.0, 10.0, z0, z1);
    leg.retain(|f| {
        let all = |on: &dyn Fn(Point3) -> bool| [f.a, f.b, f.c].iter().all(|p| on(*p));
        let side = |(x, y): &(f64, f64)| all(&|p| (p.x * x + p.y * y - 100.0).abs() < 1e-9);
        !all(&|p| (p.z - f.a.z).abs() < 1e-9) && !gone.iter().any(side)
    });
    assert_eq!(leg.len(), 8 - 2 * gone.len());
    leg
}

/// #9286: the open part has no surface in the column, or only those of another
/// body. The walls beside the column tell that it is material.
#[test]
fn a_column_between_walls_alone_is_solid() {
    // A torn body with its top and its bottom, without its side at X-10.
    let torn = |z0: f64, z1: f64| {
        let mut leg = slab(-10.0, 10.0, z0, z1);
        leg.retain(|f| [f.a, f.b, f.c].iter().any(|p| p.x > -9.0));
        leg
    };
    for (what, facets) in [
        ("four walls", tube(0.0, 30.0, &[])),
        ("three walls, none at X10", tube(0.0, 30.0, &[(10.0, 0.0)])),
        ("the two walls across Y", tube(0.0, 30.0, &[(10.0, 0.0), (-10.0, 0.0)])),
        ("the two walls across X", tube(0.0, 30.0, &[(0.0, 10.0), (0.0, -10.0)])),
        // Its own surfaces go in and out, at the height of the torn body only.
        ("four walls under a torn body", [tube(0.0, 20.0, &[]), torn(24.0, 30.0)].concat()),
        ("four walls over a torn body", [torn(0.0, 6.0), tube(9.0, 30.0, &[])].concat()),
    ] {
        for x in [3.0, 0.3] {
            assert_eq!(at(&facets, &lying_channel(), x), Some(20.0), "{what} at X{x}");
        }
    }
    // The columns on the sides of the block are in it too.
    for x in [3.0, -10.0, 10.0] {
        let top = at(&tube(0.0, 30.0, &[]), &slab(-10.0, 10.0, 0.0, 10.0), x);
        assert_eq!(top, Some(30.0), "over a convex stock at X{x}");
    }
}

/// A block of 20 by 20 by 30 with a true square bore that is turned by 0.3 rad. Its
/// sides are `low` from the middle at Z0 and `high` at Z30. Its facets do not meet at equal corners: each wall is cut at
/// another height than the wall beside it. The numbers are those of an STL file.
fn bored(low: f64, high: f64) -> Vec<Triangle> {
    let quad = |c: [[f64; 3]; 4]| {
        let [a, b, c, d] = c.map(|p| {
            let [x, y, z] = p.map(|v| f64::from(v as f32));
            Point3::new(x, y, z)
        });
        [Triangle::new(a, b, c), Triangle::new(a, c, d)]
    };
    let mut mesh = Vec::new();
    let rim = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let (sin, cos) = 0.3_f64.sin_cos();
    let block = |i: usize, _: f64| rim[i % 4].map(|v: f64| v * 10.0);
    let bore = |i: usize, z: f64| {
        let ([x, y], r) = (rim[i % 4], low + (high - low) * z / 30.0);
        [(x * cos - y * sin) * r, (x * sin + y * cos) * r]
    };
    for i in 0..4 {
        for (from, to, on, cut) in [(i, i + 1, &block as &dyn Fn(usize, f64) -> [f64; 2], 7.0), (i + 1, i, &bore, 8.7)] {
            let cut = cut + 3.1 * i as f64;
            for (lo, hi) in [(0.0, cut), (cut, 30.0)] {
                let ([a, b], [c, d], [e, f], [g, h]) = (on(from, lo), on(to, lo), on(to, hi), on(from, hi));
                mesh.extend(quad([[a, b, lo], [c, d, lo], [e, f, hi], [g, h, hi]]));
            }
        }
        // The top and the bottom, from the rim of the block to that of the bore.
        for (z, p, q) in [(30.0, i, i + 1), (0.0, i + 1, i)] {
            let ([a, b], [c, d], [e, f], [g, h]) = (block(p, z), block(q, z), bore(q, z), bore(p, z));
            mesh.extend(quad([[a, b, z], [c, d, z], [e, f, z], [g, h, z]]));
        }
    }
    mesh
}

/// #9286: no shell of these models is closed, and the bore is air. In a bore with a
/// draft, a corner in the middle of an edge is not on that edge: its noise is much
/// larger in height than it is across.
#[test]
fn a_bore_of_a_model_with_unequal_corners_stays_air() {
    let low = slab(-10.0, 10.0, 0.0, 10.0);
    for (r0, r1) in [(4.0, 4.0), (4.0, 3.3), (3.3, 4.0), (4.0, 3.9), (4.0, 3.95)] {
        let mesh = bored(r0, r1);
        assert!(shells(&mesh).closed.is_empty(), "no shell is closed");
        let (xs, ys): (Vec<f64>, Vec<f64>) = ((-9..=9).map(|i| f64::from(i) * 0.37).collect(), (-350..=350).map(|j| f64::from(j) * 0.01).collect());
        let read = uncovered_tops(&mesh, &low, &xs, &ys).expect("read");
        let bore = read.iter().enumerate().filter(|(k, _)| xs[k % xs.len()].hypot(ys[k / xs.len()]) < r0.min(r1) - 0.1);
        let (all, solid) = bore.fold((0, 0), |(n, solid), (_, top)| (n + 1, solid + usize::from(top.is_finite())));
        assert!(all > 5000 && solid == 0, "{solid} solid columns of {all} in the bore from {r0} to {r1}");
        for (x, y) in [(7.0, 0.3), (0.3, -7.0), (-10.0, 10.0), (10.0, 0.0)] {
            let top = uncovered_tops(&mesh, &low, &[x], &[y]).map(|t| t[0]);
            assert_eq!(top, Some(30.0), "the block at X{x} Y{y}, bore from {r0} to {r1}");
        }
    }
}

/// #9245: closed bodies that share whole faces do not hold together through them,
/// so the hollow between them reads as solid: the strict side. A body that is in
/// the model two times reads the same.
#[test]
fn bodies_that_share_a_face_are_solid() {
    let wall = [(0.0, 10.0), (10.0, 20.0), (20.0, 30.0)].map(|(a, b)| slab(-10.0, -5.0, a, b)).concat();
    let five = [wall, slab(-5.0, 10.0, 20.0, 30.0), slab(-5.0, 10.0, 0.0, 10.0)].concat();
    let legs = stack(&[(20.0, 30.0), (0.0, 10.0)]);
    for (what, facets) in [("five boxes", five), ("two legs, two times", [legs.clone(), legs].concat())] {
        for x in [3.0, 0.3] {
            assert_eq!(at(&facets, &lying_channel(), x), Some(20.0), "{what} at X{x}");
        }
    }
}

/// `facets` with a copy of each one the other way round, beside it.
fn two_sided(facets: &[Triangle]) -> Vec<Triangle> {
    facets.iter().flat_map(|f| [*f, Triangle::new(f.a, f.c, f.b)]).collect()
}

/// #9245: where two opposite faces cancel, the material is there all the same. No
/// column reads less than all the surfaces in one list give.
#[test]
fn a_model_with_two_opposite_faces_at_one_place_is_solid() {
    // A box without its two sides at Y-10 and Y10: each facet joins its own copy.
    let mut open = slab(-10.0, 10.0, 0.0, 30.0);
    open.retain(|f| [f.a, f.b, f.c].iter().any(|p| (p.y - f.a.y).abs() > 1e-9));
    assert_eq!(open.len(), 8, "a box without its two sides");
    let sheets = two_sided(&open);
    assert!(shells(&sheets).open.is_empty(), "each sheet is a closed shell with no inside");
    let touch = [open_at(20.0, 30.0, 30.0), slab(-10.0, 10.0, 10.0, 20.0), open_at(0.0, 10.0, 0.0)].concat();
    for (what, facets) in [
        ("two-sided, without two sides", sheets),
        ("two-sided", two_sided(&slab(-10.0, 10.0, 0.0, 30.0))),
        ("three that touch, two-sided", two_sided(&stack(&[(20.0, 30.0), (10.0, 20.0), (0.0, 10.0)]))),
        ("three that touch, without the outer ends", touch),
    ] {
        for x in [3.0, 0.3] {
            assert_eq!(at(&facets, &lying_channel(), x), Some(20.0), "{what} at X{x}");
        }
    }
}

/// #9245: one closed shell whose surfaces do not go in and out in turn: all from
/// the highest to the lowest one is solid.
#[test]
fn a_shell_that_crosses_itself_is_solid() {
    // A strip that is wound two times: Z30 to 5 and Z25 to 0, joined at X20.
    let ring = [(-10.0, 30.0), (-10.0, 5.0), (20.0, 5.0), (20.0, 25.0), (-9.0, 25.0), (-9.0, 0.0), (21.0, 0.0), (21.0, 30.0)];
    let mut mesh = Vec::new();
    for (i, (x, z)) in ring.iter().enumerate() {
        let (u, w) = ring[(i + 1) % ring.len()];
        let [a, b, c, d] = [(*x, -10.0, *z), (u, -10.0, w), (u, 10.0, w), (*x, 10.0, *z)].map(|(x, y, z)| Point3::new(x, y, z));
        mesh.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    }
    // The two ends, as fans: their area is not read, only their edges.
    for i in 1..ring.len() - 1 {
        let end = |y: f64, k: usize| Point3::new(ring[k].0, y, ring[k].1);
        mesh.push(Triangle::new(end(-10.0, 0), end(-10.0, i + 1), end(-10.0, i)));
        mesh.push(Triangle::new(end(10.0, 0), end(10.0, i), end(10.0, i + 1)));
    }
    assert!(crate::stock_sim::declared_shells::shells(&mesh).open.is_empty(), "closed");
    assert_eq!(at(&mesh, &lying_channel(), 3.0), Some(20.0));
}

/// #9245: over a convex carried stock, a scrap that is not closed and stands far
/// away does not change how a column reads. In the one list, the two-sided block
/// gives a hollow that is not there, and the underside of the carried stock is in it.
#[test]
fn a_far_open_scrap_takes_nothing_from_a_column_over_a_convex_stock() {
    let mut sides = slab(-10.0, 10.0, 0.0, 30.0);
    sides.retain(|f| [f.a, f.b, f.c].iter().any(|p| (p.x - f.a.x).abs() > 1e-9));
    assert_eq!(sides.len(), 8, "a block without its sides at X");
    let filled = [two_sided(&sides), slab(-9.0, 9.0, 20.0, 28.0), slab(-9.0, 9.0, 1.0, 4.0)].concat();
    let mut scrap = slab(40.0, 44.0, 5.0, 8.0);
    scrap.remove(0);
    let torn = [filled.clone(), scrap].concat();
    let carried = slab(-10.0, 10.0, 10.0, 30.0);
    for x in [3.0, 0.3] {
        assert_eq!(at(&filled, &carried, x), None, "no part is open: the caller reads the column whole");
        assert_eq!(at(&torn, &carried, x), Some(10.0), "from the underside of the carried stock down, at X{x}");
    }
}
