//! Wall pick regressions using our own interface plate examples.
//! Gate map: covers ui::feature_click, ui::egui_app::geo_page.
use super::*;

#[test]
fn owner_contour_wall_click_selects_the_bottom_outline() {
    let (mut h, name) = op_harness(OpType::Contour, GeoPick::Face);
    h.state_mut().state.cam = crate::viewport::Camera::frame([X0 + 20.0, 20.0, 5.0], 60.0).toward([0.0, -1.0, 0.4]);
    h.run_steps(2);
    click_world(&mut h, [X0 + 20.0, 0.0, 5.0], Mods::default());
    let all = picks(&h, &name);
    assert!(!all.is_empty(), "{}", h.state().state.status);
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "box_part").expect("part");
    let f = model::features_of(&st.world, &e).expect("features");
    let mut length = 0.0;
    for pick in &all {
        let FeatureSel::Chain(id) = pick.feature else {
            panic!("expected edge, got {pick:?}")
        };
        let chain = model::resolve_chain(&f, id).expect("chain");
        let mut pts = camcraft_app::geometry::feature::chain_points(&f, &chain);
        assert!(pts.iter().all(|q| q[2].abs() < 1e-9));
        if chain.closed {
            pts.push(pts[0]);
        }
        for w in pts.windows(2) {
            length += (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        }
    }
    assert!((length - 160.0).abs() < 1e-6);
    undo(&mut h);
    assert!(picks(&h, &name).is_empty());
}
