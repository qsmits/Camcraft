//! Differential section tests on synthetic solids, following the half-open plane rule.
use super::*;
use crate::geometry::Point3;

fn panel(z: f64) -> Triangle {
    Triangle {
        a: Point3::new(0.0, 0.0, z),
        b: Point3::new(1.0, 0.0, z),
        c: Point3::new(0.0, 1.0, z),
    }
}

#[test]
fn section_index_requires_a_complete_partition() {
    let facets = [panel(0.0); 6];
    assert!(SectionStack::new(&facets, &[0..3, 3..6]).is_some());
    for bad in [[0..2, 4..6], [1..3, 3..6], [0..3, 3..5], [0..4, 3..6], [0..3, 3..7], [0..0, 0..6]] {
        assert!(SectionStack::new(&facets, &bad).is_none(), "{bad:?}");
    }
}

#[test]
fn indexed_equals_full_across_snap_limits_import_units_and_facet_orders() {
    use crate::geometry::cube;
    let check = |facets: &[Triangle], z| {
        let stack = SectionStack::new(facets, &[]).expect("finite part");
        assert_eq!(stack.above(z).0, material_above_of(facets, &[], z), "at Z {z}");
    };
    for (probe, snap) in [(0.0_f64, 1e-10), (20000., 1e-8)] {
        let z = probe - 1e-6;
        for edge in [probe - snap, probe, probe + snap] {
            for shelf in [edge.next_down(), edge, edge.next_up()] {
                let slab = cube(Point3::new(-1., -1., probe - 3.), Point3::new(1., 1., shelf));
                check(&slab.facets, z);
                let mut sliver = slab.facets.to_vec();
                for t in &mut sliver {
                    for p in [&mut t.a, &mut t.b, &mut t.c] {
                        if p.z == shelf && p.x > 0. {
                            p.z += snap * 2.;
                        }
                    }
                }
                check(&sliver, z);
            }
        }
    }
    for scale in [1., 25.4] {
        // internal millimetres after mm and inch imports
        for tilt in [0_f64, 37., 180.] {
            let (s, c) = tilt.to_radians().sin_cos();
            let mut f = cube(Point3::new(-1., -1., -1.), Point3::new(1., 1., 1.))
                .facets
                .to_vec();
            for t in &mut f {
                for p in [&mut t.a, &mut t.b, &mut t.c] {
                    *p = Point3::new(p.x * scale, (p.y * c - p.z * s) * scale, (p.y * s + p.z * c) * scale);
                }
            }
            for order in 0..3 {
                if order == 1 {
                    f.reverse();
                } else if order == 2 {
                    for k in 0..f.len() {
                        let j = (k * 7 + 5) % f.len();
                        f.swap(k, j);
                        let t = &mut f[k];
                        std::mem::swap(&mut t.b, &mut t.c);
                    }
                }
                for z in [-0., 0., -scale, scale - 1e-6, scale, f[0].a.z - 1e-6] {
                    check(&f, z);
                }
            }
        }
    }
    for x in [f64::NAN, f64::INFINITY, f64::MAX] {
        let mut f = cube(Point3::ZERO, Point3::new(1., 1., 1.)).facets.to_vec();
        let mut invalid = panel(90.);
        invalid.a.x = x;
        f.push(invalid);
        assert!(SectionStack::new(&f, &[]).is_none());
        assert!(material_above_of(&f, &[], 0.5).is_err());
    }
    // A dangling chord at the first one or two probes. The full reader
    // recovers above it. The index must spend a full read and agree.
    for height in [1.5e-6, 2.5e-6] {
        let mut f = cube(Point3::ZERO, Point3::new(1., 1., 1.)).facets.to_vec();
        f.push(Triangle::new(
            Point3::new(3., 0., 0.),
            Point3::new(4., 0., 0.),
            Point3::new(4., 1., height),
        ));
        let stack = SectionStack::new(&f, &[]).unwrap();
        assert!(stack.first_probe(1e-6).is_err());
        let full = material_above_of(&f, &[], 0.);
        assert!(full.is_ok());
        assert_eq!(stack.above(0.), (full, f.len()));
    }
}
