//! A second Drill on the interface plate, through the same page and
//! operation commands as the window. Provenance: our own plate and shell.
//! Gate map: covers ui::actions, ui::op_draft_tool, ui::egui_app::op_page.

use std::sync::Arc;

use egui::accesskit::Role;
use camcraft_app::commands::{CreateSetup, ImportModel};
use camcraft_app::drilling::Hole;
use camcraft_app::operation::OpType;

use super::*;
use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_GEO};
use crate::frame_cache::hole_marks;

type H = Harness<'static, ShellUi>;
const TAKE: &str = "Take DR-0800 from the library";
const DONE: &str = "All holes have an operation. Pick holes in the view.";

fn plate(tools: &[&str]) -> H {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    st.history.execute(&st.world, ImportModel::new(&file).expect("interface plate"));
    st.history.execute(&st.world, CreateSetup::new(&st.world, None, None).expect("Setup1"));
    st.run(CommandKind::StockFit { margin: 2.0, shape: 0 });
    rack(st, tools);
    st.cam = crate::viewport::Camera {
        projection: crate::viewport::ProjectionMode::Orthographic,
        ..crate::viewport::Camera::frame([22.0, 89.5, 7.5], 57.0).toward([0.38, -0.21, 1.0])
    };
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named("dark".to_owned()));
    h.run_steps(4);
    h
}

fn new_op(h: &mut H, kind: OpType) {
    let st = &mut h.state_mut().state;
    crate::actions::add_operation(st, kind.ordinal());
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!(st.op_ui.params.kind(), kind, "{}", st.status);
    st.op_tab = SEC_GEO;
    st.op_groups.show_only(kind, SEC_GEO);
    h.run_steps(5);
}

fn drill(params: &OpParams) -> &[Hole] {
    let OpParams::Drill { holes, .. } = params else { panic!("expected Drill") };
    holes
}

fn page(h: &H) -> &[Hole] {
    drill(&h.state().state.op_ui.params)
}

fn stored(h: &H, name: &str) -> camcraft_app::schema::Operation {
    let w = &h.state().state.world;
    model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("live operation")
}

fn check(h: &H, n: usize, dia: f64) {
    let holes = page(h);
    assert_eq!(holes.len(), n, "{holes:?}");
    assert!(holes.iter().all(|hole| (hole.radius * 2.0 - dia).abs() < 0.02), "{holes:?}");
}

#[test]
fn tool_changes_follow_the_proposal_only_until_the_first_removal() {
    let mut h = plate(&["DR-0550", "DR-0800"]);
    new_op(&mut h, OpType::Drill);
    check(&h, 8, 5.5);
    assert_eq!(h.state().state.op_ui.tool, "DR-0550");
    let name = h.state().state.op_ui.name.clone();
    h.state_mut().state.op_groups.show_only(OpType::Drill, SEC_FEEDS);
    h.run_steps(4);
    for (tool, n, diameter) in [("DR-0800", 4, 8.0), ("DR-0550", 8, 5.5)] {
        h.get_by_role_and_label(Role::ComboBox, "Tool").click();
        h.run_steps(3);
        h.get_by_role_and_label(Role::Button, tool).click();
        h.run_steps(3);
        check(&h, n, diameter);
        assert_eq!(drill(&stored(&h, &name).params).len(), 8, "before Apply");
    }
    h.state_mut().state.op_groups.show_only(OpType::Drill, SEC_GEO);
    h.run_steps(4);
    h.get_by_label("Remove 1").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("Remove 1").click();
    h.run_steps(5);
    check(&h, 7, 5.5);
    let own = page(&h).to_vec();
    h.state_mut().state.put_tool_in_draft("DR-0800");
    h.run_steps(3);
    assert_eq!(page(&h), own);
}

#[test]
fn second_drill_keeps_the_tool_and_offers_the_missing_size() {
    let mut h = plate(&["DR-0550"]);
    new_op(&mut h, OpType::Drill);
    check(&h, 8, 5.5);
    let first = h.state().state.op_ui.name.clone();
    let original = stored(&h, &first);
    let before = hole_marks::read(&h.state().state);
    new_op(&mut h, OpType::Drill);
    shot(&mut h, "holes-1");
    check(&h, 4, 8.0);
    let second = hole_marks::read(&h.state().state);
    assert!(!Arc::ptr_eq(&before, &second));
    assert!(!second.lines.is_empty() && !second.all_made);
    h.run_steps(3);
    assert!(Arc::ptr_eq(&second, &hole_marks::read(&h.state().state)), "a still view uses the same marks");
    assert_eq!(h.state().state.op_ui.tool, "DR-0550");
    if !h.state().state.section_shown(SEC_FEEDS) {
        h.get_by_label("Tool group").click();
        h.run_steps(5);
    }
    h.get_by_label(TAKE).scroll_to_me();
    h.run_steps(4);
    h.get_by_label(TAKE).click();
    h.run_steps(5);
    let st = &h.state().state;
    assert_eq!(st.op_ui.tool, "DR-0800", "{}", st.status);
    assert!(st.tool_names().iter().any(|t| t == "DR-0800"));
    assert_eq!(stored(&h, &first), original);
    check(&h, 4, 8.0);
}

#[test]
fn all_holes_have_an_operation_the_next_drill_waits_for_a_pick() {
    let mut h = plate(&["DR-0550", "DR-0800", "TM-0600-P125"]);
    new_op(&mut h, OpType::Drill);
    new_op(&mut h, OpType::Drill);
    // The pair of modelled threads is a separate size.
    new_op(&mut h, OpType::Thread);
    new_op(&mut h, OpType::Drill);
    shot(&mut h, "holes-2");
    assert!(hole_marks::read(&h.state().state).all_made);
    assert!(page(&h).is_empty(), "{:?}", page(&h));
    assert!(h.query_by_label(DONE).is_some(), "{:?}", structural::painted(&h));
}

/// Optional evidence. Replace the harness's placeholder with the actual
/// 3D pass at the workspace's projection, including the operation marks.
fn shot(h: &mut H, name: &str) {
    let Some(dir) = std::env::var_os("CAMCRAFT_HOLE_SHOTS") else { return };
    let gpu = crate::headless_gpu::test_gpu("hole proposals").expect("headless GPU").expect("adapter");
    let _guard = snapshot_guard();
    let sh = h.state_mut();
    let [w, height] = sh.viewport_points.map(|n| n.max(1.0).round() as u32);
    let mut view = crate::viewport::View3D::new(&gpu.device, crate::egui_app::shell::VIEW3D_FORMAT, w, height);
    crate::egui_app::view_lens::settle(&mut sh.state, (w, height));
    let lens = crate::egui_app::view_lens::frame_of(&sh.state, (w, height));
    let scene = world::collect(&sh.state);
    view.set_document(&gpu.device, &gpu.queue, &scene.parts);
    view.set_shade(&gpu.device, &gpu.queue, &scene.shade);
    view.set_overlay(&gpu.device, &gpu.queue, &scene.overlay.flat());
    view.set_arrows(&gpu.device, &gpu.queue, &scene.arrows.flat());
    view.set_marks(&gpu.device, &gpu.queue, &scene.marks.flat());
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    view.render(&gpu.queue, &mut enc, &lens.mvp, sh.state.cam.eye_f32(), sh.state.display);
    gpu.queue.submit([enc.finish()]);
    let (rgba, w, height) = view.snapshot_rgba(&gpu.device, &gpu.queue).expect("viewport");
    let img = ColorImage::from_rgba_unmultiplied([w as usize, height as usize], &rgba);
    sh.viewport_tex.as_mut().expect("shell").set(img, TextureOptions::LINEAR);
    h.run_steps(2);
    std::fs::create_dir_all(&dir).expect("evidence directory");
    h.render().expect("render").save(std::path::PathBuf::from(dir).join(format!("{name}.png"))).expect("save");
}
