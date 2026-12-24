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
use crate::frame_cache::{hole_choices, hole_marks};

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

fn choices(h: &mut H) -> Arc<hole_choices::Choices> {
    let st = &mut h.state_mut().state;
    let marks = hole_marks::read(st);
    let tool = model::find_by_name(&st.world, &st.op_ui.tool).and_then(|e| model::tool_of(&st.world, &e));
    hole_choices::read(st, &marks, tool.as_ref())
}

#[test]
fn tool_changes_follow_the_proposal_only_until_the_first_removal() {
    let mut h = plate(&["DR-0550", "DR-0800"]);
    new_op(&mut h, OpType::Drill);
    check(&h, 8, 5.5);
    assert_eq!(h.state().state.op_ui.tool, "DR-0550");
    let name = h.state().state.op_ui.name.clone();
    let scans = camcraft_app::operation::hole_scan_count(&h.state().state.world);
    h.state_mut().state.op_groups.show_only(OpType::Drill, SEC_FEEDS);
    h.run_steps(4);
    for (tool, n, diameter) in [("DR-0800", 4, 8.0), ("DR-0550", 8, 5.5)] {
        h.get_by_role_and_label(Role::ComboBox, "Tool").click();
        h.run_steps(3);
        h.get_by_role_and_label(Role::Button, tool).click();
        h.run_steps(3);
        check(&h, n, diameter);
        assert_eq!(camcraft_app::operation::hole_scan_count(&h.state().state.world), scans);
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
    let before = choices(&mut h);
    h.run_steps(3);
    assert!(Arc::ptr_eq(&before, &choices(&mut h)));
    h.state_mut().state.put_tool_in_draft("DR-0800");
    h.run_steps(3);
    assert_eq!(page(&h), own);
    assert!(!Arc::ptr_eq(&before, &choices(&mut h)));
    assert_eq!(camcraft_app::operation::hole_scan_count(&h.state().state.world), scans);
}

#[test]
fn an_empty_rack_takes_the_standard_drill_and_undo_removes_both() {
    let mut h = plate(&[]);
    assert!(h.state().state.tool_names().is_empty());
    new_op(&mut h, OpType::Drill);
    check(&h, 8, 5.5);
    let st = &mut h.state_mut().state;
    let name = st.op_ui.name.clone();
    assert_eq!(st.op_ui.tool, "DR-0550");
    assert!(st.history.undo(&st.world));
    assert!(model::find_by_name(&st.world, &name).is_none());
    assert!(model::find_by_name(&st.world, "DR-0550").is_none());
}

#[test]
fn a_size_pick_owns_the_list_on_either_side_of_a_tool_edit() {
    let mut h = plate(&["DR-0550", "DR-0800"]);
    for tool_first in [true, false] {
        new_op(&mut h, OpType::Drill);
        let name = h.state().state.op_ui.name.clone();
        let initial = h.state().state.op_ui.tool.clone();
        let (tool, label, n, diameter) = if initial == "DR-0550" {
            ("DR-0800", "Ø5.500 (8)", 8, 5.5)
        } else {
            ("DR-0550", "Ø8.000 (4)", 4, 8.0)
        };
        if tool_first {
            h.state_mut().state.put_tool_in_draft(tool);
            h.run_steps(4);
        }
        click(&mut h, label);
        if !tool_first {
            h.state_mut().state.put_tool_in_draft(tool);
            h.run_steps(4);
        }
        check(&h, n, diameter);
        assert_eq!(h.state().state.op_ui.tool, tool);
        let st = &mut h.state_mut().state;
        st.apply_operation_params(&name);
        st.drain_actions();
        let saved = stored(&h, &name);
        assert_eq!(saved.tool, tool);
        assert_eq!(drill(&saved.params).len(), n);
        assert!(!camcraft_app::operation::hole_proposal::automatic(&saved));
    }
}

#[test]
fn second_drill_takes_the_unique_standard_library_drill_in_the_creation_step() {
    let mut h = plate(&["DR-0550"]);
    new_op(&mut h, OpType::Drill);
    check(&h, 8, 5.5);
    let first = h.state().state.op_ui.name.clone();
    let original = stored(&h, &first);
    let before = hole_marks::read(&h.state().state);
    new_op(&mut h, OpType::Drill);
    shot(&mut h, "holes-3");
    check(&h, 4, 8.0);
    let second = hole_marks::read(&h.state().state);
    assert!(!Arc::ptr_eq(&before, &second));
    assert!(!second.lines.is_empty() && !second.all_made);
    // The full region has every hole. Neither its outline nor its fill
    // should compete with the operation marks while editing this list.
    assert!(crate::region_plane::region_lines(&h.state().state).is_empty());
    assert!(crate::region_plane::shown_regions(&h.state().state).is_empty());
    h.run_steps(3);
    assert!(Arc::ptr_eq(&second, &hole_marks::read(&h.state().state)), "a still view uses the same marks");
    let name = h.state().state.op_ui.name.clone();
    assert_eq!(h.state().state.op_ui.tool, "DR-0800");
    let rows = choices(&mut h);
    assert_eq!(rows.labels[rows.taken.expect("marked size")], "Ø8.000 (4)");
    assert!(h.query_by_label("tool DR-0800 taken for these holes").is_some(), "{:?}", structural::painted(&h));
    assert_eq!(stored(&h, &first), original);
    for label in ["Ø5.500 (8)", "Ø8.000 (4)", "M8 (2)", "All holes"] {
        assert!(h.query_by_label(label).is_some(), "{label}: {:?}", structural::painted(&h));
    }
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    assert!(model::find_by_name(&st.world, &name).is_none());
    assert!(model::find_by_name(&st.world, "DR-0800").is_none());
    assert!(st.history.redo(&st.world));
    assert_eq!(stored(&h, &first), original);
    assert_eq!(drill(&stored(&h, &name).params).len(), 4);
    assert!(h.state().state.tool_names().iter().any(|t| t == "DR-0800"));
}

fn click(h: &mut H, label: &str) {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(3);
    h.get_by_label(label).click();
    h.run_steps(5);
}

#[test]
fn explicit_size_offers_the_drill_in_geometry_from_the_library_then_the_document() {
    let mut h = plate(&["DR-0550"]);
    new_op(&mut h, OpType::Drill);
    click(&mut h, "Ø8.000 (4)");
    check(&h, 4, 8.0);
    assert!(h.query_by_label_contains("DR-0550 does not make Ø8.000").is_some(), "{:?}", structural::painted(&h));
    click(&mut h, TAKE);
    let st = &h.state().state;
    assert_eq!(st.op_ui.tool, "DR-0800", "{}", st.status);
    assert!(st.tool_names().iter().any(|t| t == "DR-0800"));
    check(&h, 4, 8.0);
    click(&mut h, "Ø5.500 (8)");
    click(&mut h, "Take DR-0550");
    assert_eq!(h.state().state.op_ui.tool, "DR-0550");
    check(&h, 8, 5.5);
}

#[test]
fn detect_with_no_match_keeps_the_list_and_names_the_available_sizes() {
    let mut h = plate(&["DR-0550", "DR-0400"]);
    new_op(&mut h, OpType::Drill);
    click(&mut h, "Ø8.000 (4)");
    let name = h.state().state.op_ui.name.clone();
    let before = stored(&h, &name);
    h.state_mut().state.put_tool_in_draft("DR-0400");
    h.run_steps(4);
    click(&mut h, "Detect holes");
    shot(&mut h, "holes-4");
    check(&h, 4, 8.0);
    assert_eq!(stored(&h, &name), before);
    assert!(h.query_by_label("No Ø4.000 holes in this part. There are: Ø5.500 (8), M8 (2), Ø8.000 (4).").is_some(), "{:?}", structural::painted(&h));
}

#[test]
fn all_holes_fold_after_eight_and_detect_returns_to_the_drill_size() {
    let mut h = plate(&["DR-0550"]);
    new_op(&mut h, OpType::Drill);
    click(&mut h, "All holes");
    assert_eq!(page(&h).len(), 14);
    assert!(h.query_by_label("Remove 9").is_none());
    click(&mut h, "Show all");
    assert!(h.query_by_label("Remove 9").is_some());
    click(&mut h, "Detect holes");
    check(&h, 8, 5.5);
}

#[test]
fn tab_reaches_clear_each_size_and_every_unfolded_hole() {
    let mut h = plate(&["DR-0550"]);
    new_op(&mut h, OpType::Drill);
    let tab = |h: &mut H, label: &str| {
        h.key_press(egui::Key::Tab);
        h.run_steps(3);
        assert!(h.query_all_by_label(label).any(|n| n.is_focused()), "Tab must reach {label}");
    };
    let sizes = choices(&mut h);
    assert_eq!(sizes.labels.len(), 3);
    h.get_by_label("Detect holes").focus();
    h.run_steps(2);
    tab(&mut h, "Clear");
    for label in &sizes.labels {
        tab(&mut h, label);
    }
    tab(&mut h, "All holes");
    h.key_press(egui::Key::Enter);
    h.run_steps(5);
    let all = page(&h).to_vec();
    assert_eq!(all.len(), 14);
    assert!(h.query_by_label("Remove 1").is_none());
    tab(&mut h, "Show all");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    for i in 1..=all.len() {
        tab(&mut h, &format!("Remove {i}"));
    }
    h.key_press(egui::Key::Enter);
    h.run_steps(5);
    assert_eq!(page(&h), &all[..13]);
    h.get_by_label("Detect holes").focus();
    h.run_steps(2);
    tab(&mut h, "Clear");
    h.key_press(egui::Key::Enter);
    h.run_steps(5);
    assert!(page(&h).is_empty());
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

/// The drawn M8 of the plate: a Drill cuts into it until a Tap is there.
#[test]
fn a_third_drill_starts_empty_and_a_tap_brings_its_drill_before_it() {
    const M8: &str = "2 holes have a modeled M8x1.25 thread: add a Tap for them, then a Drill Ø6.8 is allowed, or use Thread.";
    let mut h = plate(&[]);
    for (n, d) in [(8, 5.5), (4, 8.0)] {
        new_op(&mut h, OpType::Drill);
        check(&h, n, d);
    }
    new_op(&mut h, OpType::Drill);
    let third = h.state().state.op_ui.name.clone();
    assert!(page(&h).is_empty(), "{:?}", page(&h));
    assert!(h.query_by_label(M8).is_some(), "{:?}", structural::painted(&h));
    assert!(h.query_by_label(DONE).is_none());
    click(&mut h, "M8 (2)");
    assert_eq!(page(&h).len(), 2, "by hand they are taken");
    let st = &mut h.state_mut().state;
    while model::find_by_name(&st.world, &third).is_some() {
        assert!(st.history.undo(&st.world));
    }

    // What the line says: a Tap in the document, then Drill twice.
    rack(st, &["TAP-M8"]);
    new_op(&mut h, OpType::Drill);
    let tap = h.state().state.op_ui.name.clone();
    assert_eq!(h.state().state.op_ui.tool, "TAP-M8", "{}", h.state().state.status);
    assert_eq!(page(&h).len(), 2);
    new_op(&mut h, OpType::Drill);
    let st = &h.state().state;
    assert_eq!(st.op_ui.tool, "DR-0680", "{}", st.status);
    assert_eq!(page(&h).len(), 2);
    let order: Vec<String> = camcraft_app::setup::operation_order(&st.world).into_iter().map(|(n, _)| n).collect();
    let place = |n: &str| order.iter().position(|o| o == n).expect("in the program");
    assert_eq!(place(&st.op_ui.name) + 1, place(&tap), "{order:?}");
    let name = st.op_ui.name.clone();
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world), "one step");
    assert!(model::find_by_name(&st.world, &name).is_none());
    assert!(model::find_by_name(&st.world, "DR-0680").is_none());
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
