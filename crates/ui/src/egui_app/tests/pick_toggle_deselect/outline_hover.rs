//! The pointer lights the outline that a click takes, before the click (#6099).
//! Gate map: covers ui::geo_pick_toggle, ui::feature_click, ui::pick_highlight.
use super::*;

fn over_the_wall(kind: OpType) -> (Harness<'static, ShellUi>, String, [f32; 2]) {
    let (mut h, name) = op_harness(kind, GeoPick::Face);
    h.state_mut().state.cam = crate::viewport::Camera::frame([X0 + 20.0, 20.0, 5.0], 60.0).toward([0.0, -1.0, 0.4]);
    h.run_steps(2);
    let p = px_of(h.state(), [X0 + 20.0, 0.0, 5.0]);
    let st = &mut h.state_mut().state;
    st.viewport_hot = true;
    interact::update_hover(st, p, false);
    (h, name, p)
}

fn drawn(h: &Harness<'static, ShellUi>) -> usize {
    crate::pick_highlight::resolved_hover(&h.state().state).polylines.len()
}

#[test]
fn a_wall_of_a_contour_lights_all_walls_of_its_outline() {
    let (h, name, _) = over_the_wall(OpType::Contour);
    assert_eq!(drawn(&h), 4, "each wall of the box is drawn");
    assert!(picks(&h, &name).is_empty(), "the pointer alone picks nothing");
}

#[test]
fn another_kind_lights_the_one_wall_as_before() {
    let (h, _, _) = over_the_wall(OpType::Trace);
    assert_eq!(drawn(&h), 1);
}

#[test]
fn a_double_click_keeps_the_outline_of_the_first_click() {
    let (mut h, name, _) = over_the_wall(OpType::Contour);
    let at = [X0 + 20.0, 0.0, 5.0];
    click_world(&mut h, at, Mods::default());
    let taken = picks(&h, &name);
    assert_eq!(taken.len(), 4, "{}", h.state().state.status);
    click_world(&mut h, at, Mods { double: true, ..Mods::default() });
    assert_eq!(picks(&h, &name), taken);
}

#[test]
fn a_bottom_that_the_user_set_survives_the_click_on_a_wall() {
    let (mut h, name, _) = over_the_wall(OpType::Contour);
    let st = &mut h.state_mut().state;
    let mut params = st.op_ui.params.clone();
    let OpParams::Contour { bottom_z, .. } = &mut params else { panic!("contour") };
    let typed = Height::fixed(3.0);
    *bottom_z = typed;
    st.run(CommandKind::EditOperationParams { name: name.clone(), params });
    st.sync_ops_ui();
    click_world(&mut h, [X0 + 20.0, 0.0, 5.0], Mods::default());
    assert_eq!(picks(&h, &name).len(), 4, "{}", h.state().state.status);
    let st = &h.state().state;
    let op = model::find_by_name(&st.world, &name).and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    let OpParams::Contour { bottom_z, .. } = op.params else { panic!("contour") };
    assert_eq!(bottom_z, typed);
}

#[test]
fn a_running_select_all_stops_and_leaves_the_selection() {
    let (mut h, name) = op_harness(OpType::Contour, GeoPick::Edge);
    let st = &mut h.state_mut().state;
    // More facets than one frame reads, so the worker takes it.
    let mut ring = Vec::new();
    for i in 0..400 {
        let at = |k: i32, z: f64| {
            let (y, x) = (std::f64::consts::TAU * f64::from(k % 400) / 400.0).sin_cos();
            Point3::new(300.0 + 20.0 * x, 20.0 * y, z)
        };
        ring.push(Triangle::new(at(i, 0.0), at(i + 1, 0.0), at(i + 1, TOP)));
        ring.push(Triangle::new(at(i, 0.0), at(i + 1, TOP), at(i, TOP)));
        ring.push(Triangle::new(Point3::new(300.0, 0.0, TOP), at(i, TOP), at(i + 1, TOP)));
        ring.push(Triangle::new(Point3::new(300.0, 0.0, 0.0), at(i + 1, 0.0), at(i, 0.0)));
    }
    st.history.execute(&st.world, ImportModel::from_mesh("round", Mesh::from_facets(ring)));
    crate::geo_pick_toggle::select_outlines(st, false);
    assert!(crate::geo_pick_toggle::selecting(st));
    crate::geo_pick_toggle::poll(st, true);
    st.drain_actions();
    assert!(!crate::geo_pick_toggle::selecting(st));
    assert!(picks(&h, &name).is_empty());
}
