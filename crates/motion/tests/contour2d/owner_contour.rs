//! First 2D Contour on a plate with a modelled internal thread.
//! Provenance: original watertight ruled mesh and triangular helical profile.
//! Gate map: covers camcraft_motion::machining2d (contour_whole, contour_depth).
use super::contour_whole::{depth_verify, params};
use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle, slice};
use camcraft_motion::machining2d::{Side, contour_on_picked, contour_whole_bodies};
use camcraft_motion::verify::Warning;

fn threaded_plate() -> Vec<Triangle> {
    const N: usize = 128;
    const BANDS: usize = 700;
    let rim = |i: usize, z: f64| {
        let v = 44.0 * ((i % 32) as f64 / 32.0 - 0.5);
        let (x, y) = match (i % N) / 32 {
            0 => (v, -22.0),
            1 => (22.0 - (5.5 - v.abs()).max(0.0), v),
            2 => (-v, 22.0),
            _ => (-22.0, -v),
        };
        Point3::new(x, y, z)
    };
    let thread = |i: usize, j: usize| {
        let angle = ((i % N) as f64 / N as f64 - 0.375) * std::f64::consts::TAU;
        let z = 15.0 * j as f64 / BANDS as f64;
        let phase = (z / 1.5 - angle / std::f64::consts::TAU).rem_euclid(1.0);
        let r = 10.0 + (phase - 0.5).abs();
        Point3::new(r * angle.cos(), r * angle.sin(), z)
    };
    let mut f = Vec::new();
    let mut quad = |a, b, c, d| {
        f.push(Triangle::new(a, b, c));
        f.push(Triangle::new(a, c, d));
    };
    for i in 0..N {
        let k = i + 1;
        quad(rim(i, 0.0), rim(k, 0.0), rim(k, 15.0), rim(i, 15.0));
        quad(rim(i, 15.0), rim(k, 15.0), thread(k, BANDS), thread(i, BANDS));
        quad(rim(i, 0.0), thread(i, 0), thread(k, 0), rim(k, 0.0));
        for j in 0..BANDS {
            quad(thread(i, j), thread(i, j + 1), thread(k, j + 1), thread(k, j));
        }
    }
    f
}

#[test]
fn no_pick_outside_reaches_bottom_past_the_thread() {
    let f = threaded_plate();
    assert!(f.len() > 117_494);
    let top = slice::slice(&f, 14.999).expect("top section");
    let mut p = params(15.0, 0.0, 6.0);
    p.side = Side::Outside;
    let path = contour_whole_bodies(&top, &f, &[], &p).expect("outside contour");
    assert!(
        path.notes.iter().any(|note| note.contains("outside outline only")),
        "{:?}",
        path.notes
    );
    assert_safe_laps(&path, &top, &f);
}

#[test]
fn picked_outside_ring_keeps_all_three_laps_above_the_thread() {
    let f = threaded_plate();
    let top = slice::slice(&f, 14.999).expect("top section");
    // The projected chain at either end of the exterior wall.
    let rim = Loop::new(vec![
        Point2::new(-22.0, -22.0),
        Point2::new(22.0, -22.0),
        Point2::new(22.0, -5.5),
        Point2::new(16.5, 0.0),
        Point2::new(22.0, 5.5),
        Point2::new(22.0, 22.0),
        Point2::new(-22.0, 22.0),
    ])
    .expect("picked chain");
    let outline = Region::new(vec![rim]).expect("outline");
    let mut p = params(15.0, 0.0, 6.0);
    p.side = Side::Outside;
    let path = contour_on_picked(&outline, &f, &[], &p).expect("outside contour");
    assert_safe_laps(&path, &top, &f);
}

fn assert_safe_laps(path: &Toolpath, top: &Region, f: &[Triangle]) {
    assert!(path.is_chained() && path.all_finite());
    for z in [9.0, 3.0, 0.0] {
        assert!(
            path.moves.iter().any(|m| m.kind == MoveKind::Feed
                && (m.from.z - z).abs() < 1e-6
                && (m.to.z - z).abs() < 1e-6
                && m.from.x < -24.9),
            "missing outside lap at {z}, {:?}",
            path.notes
        );
    }
    assert!(
        path.moves
            .iter()
            .filter(|m| m.to.z < 15.0)
            .all(|m| m.to.x.abs().max(m.to.y.abs()) > 15.0),
        "stay out of the thread"
    );
    for w in depth_verify(path, top, f, 15.0) {
        assert!(!matches!(w, Warning::Gouge { .. }), "{w:?}");
    }
}

// Mid-edge subdivision preserves winding and shared vertices. Two boxes
// give 6,144 triangles, so each adversary takes the indexed depth reader.
fn subdivide(mut triangles: Vec<Triangle>) -> Vec<Triangle> {
    for _ in 0..4 {
        let mut next = Vec::new();
        for t in triangles {
            let (a, b, c) = (t.a, t.b, t.c);
            let mid = |x: Point3, y: Point3| Point3::new((x.x + y.x) * 0.5, (x.y + y.y) * 0.5, (x.z + y.z) * 0.5);
            let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
            next.extend([
                Triangle::new(a, ab, ca),
                Triangle::new(b, bc, ab),
                Triangle::new(c, ca, bc),
                Triangle::new(ab, bc, ca),
            ]);
        }
        triangles = next;
    }
    triangles
}

#[test]
fn the_top_outline_cannot_cut_through_a_step_undercut_or_nearby_boss() {
    use camcraft_motion::geometry::cube;
    let slab = |x: f64, z0: f64, z1: f64| cube(Point3::new(-x, -x, z0), Point3::new(x, x, z1)).facets.to_vec();
    let plain = slab(20.0, 0.0, 15.0);
    let top = slice::slice(&plain, 14.999).expect("top");
    let mut p = params(15.0, 0.0, 6.0);
    p.side = Side::Outside;
    let naive = contour_whole_bodies(&top, &plain, &[], &p).expect("plain part");
    let boss = cube(Point3::new(-32.0, -6.0, 0.0), Point3::new(-21.0, 6.0, 10.0));
    for (what, layers) in [
        ("step", vec![slab(30.0, 0.0, 5.0), slab(20.0, 5.0, 15.0)]),
        (
            "undercut",
            vec![slab(15.0, 0.0, 4.0), slab(30.0, 4.0, 6.0), slab(20.0, 6.0, 15.0)],
        ),
        ("boss", vec![plain.clone(), boss.facets.to_vec()]),
    ] {
        let mut f = Vec::new();
        let mut bodies = Vec::new();
        for layer in layers {
            let start = f.len();
            f.extend(subdivide(layer));
            bodies.push(start..f.len());
        }
        assert!(f.len() > 4096);
        let gouges = |path: &camcraft_motion::cl::Toolpath| {
            depth_verify(path, &top, &f, 15.0)
                .iter()
                .any(|w| matches!(w, Warning::Gouge { .. }))
        };
        assert!(gouges(&naive), "ignoring the {what} must be caught by verification");
        match contour_whole_bodies(&top, &f, &bodies, &p) {
            Ok(path) => {
                assert!(path.is_chained() && path.all_finite() && !path.moves.is_empty());
                assert!(!gouges(&path), "the contour cuts the {what}");
            }
            Err(why) => {
                assert!(!why.to_string().is_empty(), "{what} must give a diagnostic");
            }
        }
    }
}

#[test]
fn the_index_keeps_every_section_and_open_mesh_refusal() {
    let mut f = threaded_plate();
    let index = slice::SectionStack::new(&f, &[]).expect("threaded plate index");
    for z in [0.0, 3.0, 9.0, 15.0, 9.0 - 1e-8, 9.0 + 1e-8] {
        let (actual, work) = index.above(z);
        assert_eq!(actual, slice::material_above_of(&f, &[], z), "at Z {z}");
        assert!(work < f.len(), "at Z {z} visited {work} out of {}", f.len());
    }
    let start = f.len();
    f.push(Triangle::new(
        Point3::new(0.0, 0.0, 2.0),
        Point3::new(1.0, 0.0, 2.0),
        Point3::new(0.0, 1.0, 4.0),
    ));
    let bodies = [0..start, start..f.len()];
    let before = slice::material_above_of(&f, &bodies, 3.0);
    assert!(before.is_err(), "open sliver");
    if let Some(broken) = slice::SectionStack::new(&f, &bodies) {
        let (after, _) = broken.above(3.0);
        assert_eq!(before, after);
    }
}

#[test]
fn the_index_unions_touching_bodies_and_checks_off_plane_vertices() {
    use camcraft_motion::geometry::cube;
    let a = cube(Point3::ZERO, Point3::new(15.0, 15.0, 9.0 + 1e-6));
    let b = cube(Point3::new(15.0, 0.0, 0.0), Point3::new(30.0, 15.0, 15.0));
    let mut f = a.facets.to_vec();
    let split = f.len();
    f.extend_from_slice(&b.facets);
    let bodies = [0..split, split..f.len()];
    let index = slice::SectionStack::new(&f, &bodies).expect("touching blocks");
    for z in [3.0, 9.0 - 1e-11, 9.0, 9.0 + 1e-11, 15.0] {
        let expected = slice::material_above_of(&f, &bodies, z).expect("readable pair");
        assert_eq!(index.above(z).0.expect("indexed section"), expected, "at Z {z}");
    }
    let floor = f
        .iter_mut()
        .find(|t| t.a.z == 0.0 && t.b.z == 0.0 && t.c.z == 0.0)
        .expect("bottom");
    floor.a.x = f64::NAN;
    assert!(slice::SectionStack::new(&f, &bodies).is_none());
}
