//! Provenance: the owner's contour pick with a navigation tool active, in our shell.
//! Gate map: covers ui::interact, ui::egui_app::shell, ui::feature_click.

use super::*;

/// The face is a wall of the block: a click takes the outline that it stands on.
fn taken(h: &Harness<'static, ShellUi>, wall: &GeoSel) -> bool {
    let rim = picks(h);
    rim.len() == 4
        && rim.iter().all(|g| matches!(g.feature, camcraft_app::operation::FeatureSel::Chain(_)))
        && interact::shown_picks(&h.state().state).contains(wall)
}

/// What lights is what a click takes: a wall lights with all walls of its
/// outline. With Shift the click adds the one face, so only that one lights.
#[test]
fn a_wall_lights_the_whole_outline_that_a_click_takes() {
    let (mut h, p, wall) = open_with_other_face();
    set_pos(&mut h, p);
    let lit = h.state().state.pick_preview.walls.clone();
    assert_eq!(lit.len(), 4, "{lit:?}");
    assert!(lit.contains(&wall));
    let drawn = crate::pick_highlight::resolved_hover(&h.state().state);
    assert_eq!(drawn.polylines.len(), 4, "each wall is drawn");

    let st = &mut h.state_mut().state;
    let shift = Mods { shift: true, ..Mods::default() };
    interact::update_hover_with_mods(st, [p.x, p.y], false, shift);
    assert!(st.pick_preview.walls.is_empty(), "Shift adds one face, no outline");

    click_viewport(&mut h, p);
    assert!(taken(&h, &wall));
    let shown = interact::shown_picks(&h.state().state);
    assert!(lit.iter().all(|g| shown.contains(g)), "the click took what was lit");
    let up = egui::pos2(p.x, h.state().state.viewport_rect.0[1] + 4.0);
    set_pos(&mut h, up);
    assert!(h.state().state.pick_preview.walls.is_empty(), "no light away from the part");
}

#[test]
fn a_lit_contour_face_is_taken_with_each_view_tool() {
    for mode in [DragMode::Orbit, DragMode::Pan, DragMode::Zoom] {
        let (mut h, p, face) = open_with_other_face();
        h.state_mut().state.nav_tool = Some(mode);
        set_pos(&mut h, p);
        let hit = h.state().state.hover.as_ref().expect("a lit face");
        assert_eq!(hit.entity, face.entity);
        assert_eq!(hit.feature.as_ref(), Some(&face.feature));
        click_viewport(&mut h, p);
        assert!(taken(&h, &face), "{mode:?} swallowed a click on the lit face");
        assert_eq!(h.state().state.nav_tool, Some(mode));
    }
}

#[test]
fn escape_ends_the_pick_before_it_ends_navigation() {
    let (mut h, p, _) = open_with_other_face();
    show_only(&mut h, crate::egui_app::op_tabs::SEC_LEADS);
    let st = &mut h.state_mut().state;
    st.nav_tool = Some(DragMode::Orbit);
    crate::start_exit_pick::arm(st, crate::start_exit_pick::StartExitRole::Start);
    set_pos(&mut h, p);
    assert!(crate::start_exit_pick::collecting(&h.state().state));
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert!(h.state().state.op_ui.start_exit_pick.is_none());
    assert_eq!(h.state().state.nav_tool, Some(DragMode::Orbit));
    h.key_press(egui::Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().state.nav_tool, None);
}

#[test]
fn view_tools_wait_for_drag_distance_and_never_pick_on_return() {
    for mode in [DragMode::Orbit, DragMode::Pan, DragMode::Zoom] {
        let (mut h, p, _) = open_with_other_face();
        h.state_mut().state.nav_tool = Some(mode);
        set_pos(&mut h, p);
        let before = picks(&h);
        let camera = |h: &Harness<'static, ShellUi>| {
            let c = &h.state().state.cam;
            (c.yaw, c.target, c.dist)
        };
        let still = camera(&h);
        h.input_mut().events.push(button(p, true, Modifiers::NONE));
        h.run();
        set_pos(&mut h, p + egui::vec2(interact::CLICK_TRAVEL_PX, 0.0));
        assert_eq!(camera(&h), still, "{mode:?} moved the view on a click");
        set_pos(&mut h, p + egui::vec2(23.0, 17.0));
        assert_eq!(h.state().state.drag, Some(mode));
        assert_ne!(camera(&h), still, "{mode:?} did not move the view on drag");
        set_pos(&mut h, p);
        h.input_mut().events.push(button(p, false, Modifiers::NONE));
        h.run_steps(3);
        assert_eq!(picks(&h), before, "{mode:?} drag ending over the face must not pick");
    }
}

fn take(st: &mut State, p: egui::Pos2) -> GeoSel {
    st.viewport_hot = true;
    interact::update_hover(st, [p.x, p.y], false);
    let hit = st.hover.as_ref().unwrap_or_else(|| panic!("no light in {:?} / {:?} at {p:?}", st.geo_pick, crate::pick_collectors::current(st)));
    let g = GeoSel { entity: hit.entity.clone(), feature: hit.feature.clone().expect("a feature") };
    interact::pick_at(st, [p.x, p.y], Mods::default());
    g
}

#[test]
fn hover_and_click_agree_across_pick_modes() {
    use crate::egui_app::tests as cases;
    use crate::start_exit_pick::StartExitRole;
    use camcraft_app::operation::FeatureSel;
    for nav in [None, Some(DragMode::Orbit), Some(DragMode::Zoom), Some(DragMode::Pan)] {
        let (mut h, p, face) = open_with_other_face();
        let st = &mut h.state_mut().state;
        st.nav_tool = nav;
        assert_eq!(take(st, p), face);
        st.drain_actions();
        assert!(taken(&h, &face));

        let st = &mut h.state_mut().state;
        st.geo_pick = GeoPick::Model;
        interact::update_hover(st, [p.x, p.y], false);
        let hit = st.hover.clone().expect("model");
        assert!(hit.feature.is_none());
        interact::pick_at(st, [p.x, p.y], Mods::default());
        assert!(matches!(st.pending.back(), Some(CommandKind::Select(Some(name))) if name == &hit.entity));
    }
    let mut locked = locked_harness();
    let p = vp_center(locked.state());
    let before = picks(&locked);
    set_pos(&mut locked, p);
    assert!(locked.state().state.hover.is_none());
    click_viewport(&mut locked, p);
    assert_eq!(picks(&locked), before);

    let (mut h, _, _) = open_with_other_face();
    let st = &mut h.state_mut().state;
    st.cam = crate::viewport::Camera::frame([30.0, 30.0, 15.0], 120.0).toward([0.0, 0.0, 1.0]);
    let face = cases::wire_sync_viewport::pixel(h.state(), [30.0, 30.0, 30.0]);
    let edge = cases::wire_sync_viewport::pixel(h.state(), [30.0, 0.0, 30.0]);
    let st = &mut h.state_mut().state;
    st.geo_pick = GeoPick::Edge;
    let g = take(st, edge);
    assert!(matches!(g.feature, FeatureSel::Chain(_)));
    st.drain_actions();
    assert_eq!(picks(&h), vec![g]);

    let st = &mut h.state_mut().state;
    st.geo_pick = GeoPick::Model;
    crate::pick_collectors::arm_boundary(st, crate::state::BoundaryPick::DoNotTouch);
    let g = take(st, face);
    assert_eq!(st.op_ui.area.do_not_touch.picks, vec![g]);
    crate::wcs_pick::arm(st, "Setup1");
    let g = take(st, edge);
    assert_eq!(st.wcs_pick.as_ref().unwrap().picks[0].0, g);
    crate::plane_pick::arm(st, "Setup1");
    let g = take(st, face);
    assert_eq!(st.plane_pick.as_ref().unwrap().picks, vec![g]);
    crate::locate_pick::arm(st, "vise", Some("Block"));
    crate::locate_pick::set_body(st, camcraft_app::fixture_locate::LocateBody::Part);
    let g = take(st, face);
    assert_eq!(st.locate_pick.as_ref().unwrap().half.as_ref(), Some(&g));
    st.geo_pick = GeoPick::Edge;
    interact::update_hover(st, [edge.x, edge.y], false);
    assert!(st.hover.is_none(), "an edge is not a mate");
    interact::pick_at(st, [edge.x, edge.y], Mods::default());
    assert!(st.status.contains("not a mate"));
    assert_eq!(st.locate_pick.as_ref().unwrap().half.as_ref(), Some(&g));

    for role in [StartExitRole::Start, StartExitRole::Exit] {
        let (mut h, p, _) = open_with_other_face();
        show_only(&mut h, crate::egui_app::op_tabs::SEC_LEADS);
        let st = &mut h.state_mut().state;
        crate::start_exit_pick::arm(st, role);
        let g = take(st, p);
        assert!(st.status.contains(g.entity.as_str()), "{}", st.status);
        let path = st.op_ui.params.path_picks_mut().unwrap();
        assert_eq!(match role { StartExitRole::Start => path.start.len(), StartExitRole::Exit => path.exit.len() }, 1);
    }
    cases::check_vertex_hover();
    cases::wire_sync_viewport::check_sync_hover();
    cases::setup_home_wire_pick::check_wire_start_hover();
    cases::do_not_touch_click::hole_pick_click::hover_and_click();
}

#[test]
fn hover_tracks_the_live_triangle_across_one_planar_wall() {
    use crate::egui_app::tests::wire_sync_viewport::pixel;
    use crate::feature_click::{ask, feature_at, hover_of};

    let (mut h, p, wall) = open_with_other_face();
    let st = &h.state().state;
    let (centre, _) = feature_at(st, [p.x, p.y], ask(st, Mods::default())).expect("wall centre");
    let [x, y, _] = centre.at;
    // Both points are inside the same face, on opposite sides of its diagonal.
    let facets = [7.5, 22.5].map(|z| {
        let p = pixel(h.state(), [x, y, z]);
        set_pos(&mut h, p);
        let st = &h.state().state;
        let (found, sel) = feature_at(st, [p.x, p.y], ask(st, Mods::default())).expect("wall hit");
        assert_eq!(sel.as_ref(), Some(&wall.feature));
        let expected = hover_of(&found, sel);
        let actual = st.hover.as_ref().expect("lit wall");
        assert_eq!(actual.facet, expected.facet, "a move must refresh the triangle");
        actual.facet
    });
    assert_ne!(facets[0], facets[1], "the pointer crossed the diagonal");
}

#[test]
fn a_stationary_hover_reuses_validation_until_the_geometry_changes() {
    let (mut h, p, face) = open_with_other_face();
    set_pos(&mut h, p);
    let count = h.state().state.pick_preview.builds;
    assert!(count > 0);
    h.run_steps(3);
    assert_eq!(h.state().state.pick_preview.builds, count);
    click_viewport(&mut h, p);
    assert!(taken(&h, &face));
    assert!(h.state().state.pick_preview.builds > count, "editing operation geometry invalidates the pick preview");
}

#[test]
fn armed_pick_names_the_operation_and_passes_clicks_through_the_prompt() {
    use crate::egui_app::tests::structural::painted;
    use crate::viewport::{Camera, ProjectionMode};

    let (mut h, _, _) = open_with_other_face();
    let before = picks(&h);
    // Fill the view with a face outside the current selection.
    for (center, direction) in [
        ([30.0, 30.0, 30.0], [0.0, 0.0, 1.0]),
        ([60.0, 30.0, 15.0], [1.0, 0.0, 0.0]),
        ([30.0, 0.0, 15.0], [0.0, -1.0, 0.0]),
    ] {
        h.state_mut().state.cam = Camera {
            projection: ProjectionMode::Orthographic,
            ..Camera::frame(center, 5.0).toward(direction)
        };
        h.run_steps(3);
        let (text, at) = painted(&h).into_iter().find(|(t, _)| t.starts_with("Picking faces")).expect("the pick prompt");
        assert!(text.contains("Contour1") && text.ends_with(" · Esc to stop"), "{text}");
        let at = at + egui::vec2(4.0, 4.0);
        let st = &h.state().state;
        let ask = crate::feature_click::ask(st, Mods::default());
        let Some((hit, Some(feature))) = crate::feature_click::feature_at(st, [at.x, at.y], ask) else { continue };
        let face = GeoSel { entity: hit.entity, feature };
        if !before.contains(&face) {
            set_pos(&mut h, at);
            let lit = h.state().state.hover.as_ref().expect("the text lets the hit light");
            assert_eq!(lit.entity, face.entity);
            assert_eq!(lit.feature.as_ref(), Some(&face.feature));
            click_viewport(&mut h, at);
            assert!(taken(&h, &face), "the text does not intercept the click");
            return;
        }
    }
    panic!("no unpicked face under the prompt");
}

#[test]
fn the_release_frame_can_be_the_first_frame_that_moves() {
    for together in [false, true] {
        let (mut h, p, _) = open_with_other_face();
        let before = picks(&h);
        h.state_mut().state.nav_tool = Some(DragMode::Pan);
        set_pos(&mut h, p);
        let target = h.state().state.cam.target;
        let to = p + egui::vec2(23.0, 17.0);
        h.input_mut().events.push(button(p, true, Modifiers::NONE));
        if !together {
            h.run();
        }
        h.input_mut().events.push(Event::PointerMoved(to));
        h.input_mut().events.push(button(to, false, Modifiers::NONE));
        h.run_steps(3);
        assert_ne!(h.state().state.cam.target, target, "fast drag should pan (together={together})");
        assert_eq!(h.state().state.drag, None);
        assert_eq!(picks(&h), before);
    }
}

/// The pointer rests on a face. What a click takes changes without a move of the
/// pointer: the light of before is gone in the next frame, or it is the new one.
#[test]
fn no_old_light_stays_when_the_pick_changes_under_a_resting_pointer() {
    use std::sync::atomic::Ordering::Relaxed;

    let (mut h, p, face) = open_with_other_face();
    h.state_mut().state.nav_tool = Some(DragMode::Orbit);
    set_pos(&mut h, p);
    let lit = |h: &Harness<'static, ShellUi>| h.state().state.hover.as_ref().map(|hit| (hit.entity.clone(), hit.feature.clone()));
    let on_face = Some((face.entity.clone(), Some(face.feature.clone())));
    assert_eq!(lit(&h), on_face);

    // Another pick is armed: a vertex wanted, a face under the pointer.
    crate::origin_pick::arm(&mut h.state_mut().state, "Setup1");
    h.run_steps(1);
    assert_ne!(lit(&h), on_face, "a face is no origin");
    assert!(crate::interact::cancel_armed_pick(&mut h.state_mut().state));
    h.run_steps(1);
    assert_ne!(lit(&h), on_face, "the pick mode ended: a click takes the model");

    h.state_mut().state.geo_pick = GeoPick::Face;
    h.run_steps(1);
    assert_eq!(lit(&h), on_face, "armed again");
    // A new mesh is indexed: no light, and a click still takes the face.
    h.state_mut().state.frame_cache.preparing_picks.store(true, Relaxed);
    h.run_steps(1);
    assert_eq!(lit(&h), None);
    h.state_mut().state.frame_cache.preparing_picks.store(false, Relaxed);
    h.run_steps(1);
    assert_eq!(lit(&h), on_face);
    // The view tool ends: the pick goes on.
    h.state_mut().state.nav_tool = None;
    h.run_steps(1);
    assert_eq!(lit(&h), on_face);
}
