//! Regressions for Select all on two offset bodies and a blind pocket.
//! Gate map: covers ui::geo_pick_toggle, app::pick::outline.

use super::*;
use camcraft_app::{commands::TagFixture, geometry::cube, machining2d::Side};

fn body(x: f64, z: f64) -> Mesh {
    cube(Point3::new(x, 0., z), Point3::new(x + 30., 30., z + 10.))
}

/// The Bottom as Apply stores it: a pick waits while the page holds edits.
fn set_bottom(st: &mut State, name: &str, z: f64) {
    let mut params = st.op_ui.params.clone();
    let OpParams::Contour { bottom_z, .. } = &mut params else { panic!("contour") };
    *bottom_z = Height::fixed(z);
    st.run(CommandKind::EditOperationParams { name: name.to_owned(), params });
    st.sync_ops_ui();
}

fn click_all(h: &mut Harness<'static, ShellUi>) {
    h.pick_choice("Click selects", "Edges");
    h.get_by_label("Select all").scroll_to_me();
    h.run_steps(2);
    h.get_by_label("Select all").click();
    h.run_steps(3);
}

#[test]
fn owner_contour_scoped_select_all_keeps_the_named_part_only() {
    let mut h = model_page(body(0., 0.), Side::Outside);
    let st = &mut h.state_mut().state;
    for (name, x, z) in [
        ("high", 45., 30.),
        ("unrelated", 90., 0.),
        ("fixture", 135., 0.),
    ] {
        st.history
            .execute(&st.world, ImportModel::from_mesh(name, body(x, z)));
    }
    st.history.execute(
        &st.world,
        TagFixture::new(&st.world, "fixture", None).expect("tag fixture"),
    );
    st.hidden_stocks.clear();
    h.run_steps(3);
    click_all(&mut h);
    let all = picks(&h, OP);
    assert_eq!(all.len(), 4, "one perimeter only, got {all:?}");
    assert!(all.iter().all(|p| p.entity == "block"));
    assert!(h.query_by_label_contains("outline at Z 0.000").is_some());
}

#[test]
fn owner_contour_scoped_select_all_resolves_one_level_across_the_setup() {
    let (mut h, name) = op_harness(OpType::Contour, GeoPick::Edge);
    let st = &mut h.state_mut().state;
    st.history
        .execute(&st.world, ImportModel::from_mesh("high", body(45., 30.)));
    set_bottom(st, name.as_str(), 0.);
    crate::geo_pick_toggle::select_outlines(st, false);
    st.drain_actions();
    let all = picks(&h, &name);
    assert!(all.iter().any(|p| p.entity == "box_part"));
    assert!(
        !all.iter().any(|p| p.entity == "high"),
        "selected the other depth {all:?}"
    );
    let st = &h.state().state;
    for item in all {
        let entity = model::find_by_name(&st.world, &item.entity).expect("part");
        assert!(!model::is_fixture(&st.world, &entity) && !model::is_stock(&st.world, &entity));
        let f = model::features_of(&st.world, &entity).expect("features");
        let FeatureSel::Chain(id) = item.feature else {
            panic!("expected edge")
        };
        let chain = model::resolve_chain(&f, id).expect("chain");
        for [_, _, z] in camcraft_app::geometry::feature::chain_points(&f, &chain) {
            assert_eq!(z, 0.);
        }
    }
}

#[test]
fn owner_contour_scoped_outside_excludes_the_pocket_floor_at_bottom() {
    outside_at_floor(block(false), false);
}

fn outside_at_floor(mesh: Mesh, round: bool) {
    let mut h = model_page(mesh, Side::Outside);
    let st = &mut h.state_mut().state;
    set_bottom(st, OP, FLOOR);
    crate::geo_pick_toggle::select_outlines(st, false);
    st.drain_actions();
    let st = &h.state().state;
    let entity = model::find_by_name(&st.world, "block").expect("part");
    let f = model::features_of(&st.world, &entity).expect("features");
    let selected = picks(&h, OP);
    assert!(!selected.is_empty(), "no exterior outline: {}", st.status);
    for item in selected {
        let FeatureSel::Chain(id) = item.feature else {
            panic!("expected edge")
        };
        let chain = model::resolve_chain(&f, id).expect("chain");
        for [x, y, z] in camcraft_app::geometry::feature::chain_points(&f, &chain) {
            assert_eq!(z, 0., "nearest exterior level");
            let r = if round {
                x.hypot(y)
            } else {
                x.abs().max(y.abs())
            };
            assert!((r - 20.).abs() < 1e-5, "cut into the pocket at {x},{y},{z}");
        }
    }
}

#[test]
fn owner_contour_scoped_outside_excludes_the_counterbore_shoulder() {
    // Revolve the closed cross section of a washer with a counterbore.
    let section = [
        (20., 0.),
        (20., TOP),
        (12., TOP),
        (12., FLOOR),
        (5., FLOOR),
        (5., 0.),
        (20., 0.),
    ];
    let mut tris = Vec::new();
    for i in 0..32 {
        let at = |n: i32, (r, z)| {
            let (y, x) = (std::f64::consts::TAU * f64::from(n % 32) / 32.).sin_cos();
            Point3::new(r * x, r * y, z)
        };
        for pts in section.windows(2) {
            let (a, b) = (at(i, pts[0]), at(i + 1, pts[0]));
            let (c, d) = (at(i + 1, pts[1]), at(i, pts[1]));
            tris.push(Triangle::new(a, b, c));
            tris.push(Triangle::new(a, c, d));
        }
    }
    outside_at_floor(Mesh::from_facets(tris), true);
}
