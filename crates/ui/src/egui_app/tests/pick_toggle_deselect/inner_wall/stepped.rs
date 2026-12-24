//! Click regression for the two-depth pocket from the owner walk.
//! Gate map: covers ui::feature_click, app::pick::outline.

use super::*;
use camcraft_app::machining2d::Side;

/// The back wall is one welded face over both floors (o-twodepth).
fn stepped() -> Mesh {
    let mut tris = Vec::new();
    let mut fan = |v: &[[i32; 3]]| {
        let p = |[x, y, z]: [i32; 3]| Point3::new(x.into(), y.into(), z.into());
        for pair in v[1..].windows(2) {
            tris.push(Triangle::new(p(v[0]), p(pair[0]), p(pair[1])));
        }
    };
    for x in [-30, 0] {
        fan(&[[x, -20, 0], [x, 20, 0], [x + 30, 20, 0], [x + 30, -20, 0]]);
    }
    let outer = [
        [-30, -20],
        [0, -20],
        [30, -20],
        [30, 20],
        [0, 20],
        [-30, 20],
    ];
    for i in 0..6 {
        let [a, b] = outer[i];
        let [c, d] = outer[(i + 1) % 6];
        fan(&[[a, b, 0], [c, d, 0], [c, d, 10], [a, b, 10]]);
        let inset = |z: i32| z - z.signum() * 10;
        fan(&[
            [a, b, 10],
            [c, d, 10],
            [inset(c), inset(d), 10],
            [inset(a), inset(b), 10],
        ]);
    }
    for (x, z) in [(-20, 6), (0, 2)] {
        fan(&[[x, -10, z], [x + 20, -10, z], [x + 20, 10, z], [x, 10, z]]);
    }
    fan(&[[0, -10, 2], [0, 10, 2], [0, 10, 6], [0, -10, 6]]);
    fan(&[[0, -10, 6], [-20, -10, 6], [-20, -10, 10], [0, -10, 10]]);
    fan(&[
        [20, -10, 2],
        [0, -10, 2],
        [0, -10, 6],
        [0, -10, 10],
        [20, -10, 10],
    ]);
    fan(&[[-20, 10, 6], [0, 10, 6], [0, 10, 10], [-20, 10, 10]]);
    fan(&[
        [20, 10, 10],
        [0, 10, 10],
        [0, 10, 6],
        [0, 10, 2],
        [20, 10, 2],
    ]);
    fan(&[[-20, -10, 6], [-20, 10, 6], [-20, 10, 10], [-20, -10, 10]]);
    fan(&[[20, -10, 2], [20, -10, 10], [20, 10, 10], [20, 10, 2]]);
    Mesh::from_facets(tris)
}

#[test]
fn owner_contour_stepped_wall_click_uses_the_floor_under_the_hit() {
    for (x, floor) in [(-10., 6.), (10., 2.)] {
        let mut h = model_page(stepped(), Side::Auto);
        click_world(&mut h, [x, 10., 8.], Mods::default());
        let st = &h.state().state;
        let picked = picks(&h, OP);
        assert!(!picked.is_empty(), "click at X {x}: {}", st.status);
        let entity = model::find_by_name(&st.world, "block").expect("part");
        let f = model::features_of(&st.world, &entity).expect("features");
        let mut corners = std::collections::BTreeSet::new();
        for pick in picked {
            let FeatureSel::Chain(id) = pick.feature else {
                panic!("expected the pocket perimeter, got {pick:?}");
            };
            let chain = model::resolve_chain(&f, id).expect("chain");
            for [px, py, z] in camcraft_app::geometry::feature::chain_points(&f, &chain) {
                assert_eq!(z, floor, "click at X {x} took the other recess");
                corners.insert((px as i32, py as i32));
            }
        }
        let far = (x * 2.) as i32;
        assert_eq!(corners, [(0, -10), (0, 10), (far, -10), (far, 10)].into());
        let op = model::operation_of(&st.world, &model::find_by_name(&st.world, OP).expect("op"))
            .expect("op");
        let OpParams::Contour {
            top_z, bottom_z, ..
        } = op.params
        else {
            panic!("contour")
        };
        for (height, z) in [(top_z, TOP), (bottom_z, floor)] {
            assert_eq!(
                operation::resolve_height(&st.world, None, Some(&op.src), height),
                Some(z)
            );
        }
    }
}

#[test]
fn owner_contour_stepped_wall_hover_follows_the_opposite_edge_at_the_chosen_depth() {
    let mut h = model_page(stepped(), Side::Auto);
    for (x, floor) in [(-10., 6.), (10., 2.)] {
        let p = px_of(h.state(), [x, 10., 8.]);
        let st = &mut h.state_mut().state;
        st.viewport_hot = true;
        interact::update_hover(st, p, false);
        let shown = crate::pick_highlight::resolved_hover(st);
        let endpoint = |q| shown.polylines.iter().any(|line| line.pts.contains(&q));
        assert!(
            endpoint([x * 2., -10., floor]),
            "hover at X {x} misses its rim"
        );
    }
}
