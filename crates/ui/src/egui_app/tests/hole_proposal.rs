//! A second Drill on the interface plate, through the same page and
//! operation commands as the window. Provenance: our own plate and shell.
//! Gate map: covers ui::actions, ui::state_sync, ui::egui_app::op_page.

use std::sync::Arc;

use camcraft_app::commands::{CreateSetup, ImportModel};
use camcraft_app::drilling::Hole;
use camcraft_app::operation::OpType;

use super::*;
use crate::egui_app::op_tabs::SEC_GEO;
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
fn second_drill_takes_the_unique_standard_library_drill_in_the_creation_step() {
    let mut h = plate(&["DR-0550"]);
    new_op(&mut h, OpType::Drill);
    check(&h, 8, 5.5);
    let first = h.state().state.op_ui.name.clone();
    let original = stored(&h, &first);
    let before = hole_marks::read(&h.state().state);
    new_op(&mut h, OpType::Drill);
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
    check(&h, 4, 8.0);
    assert_eq!(drill(&stored(&h, &name).params), drill(&before.params));
    assert!(h.query_by_label("No Ø4.000 holes in this part. There are: Ø5.500 (8), M8 (2), Ø8.000 (4).").is_some(), "{:?}", structural::painted(&h));
}

#[test]
fn all_holes_have_an_operation_the_next_drill_waits_for_a_pick() {
    let mut h = plate(&["DR-0550", "DR-0800", "TM-0600-P125"]);
    new_op(&mut h, OpType::Drill);
    new_op(&mut h, OpType::Drill);
    // The pair of modelled threads is a separate size.
    new_op(&mut h, OpType::Thread);
    new_op(&mut h, OpType::Drill);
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

/// A list is the user's once it stands: another tool keeps it, and the page
/// offers the drill that makes it.
#[test]
fn another_tool_keeps_the_list_and_the_size_buttons_and_all_take_theirs() {
    let mut h = plate(&["DR-0550", "DR-0800"]);
    new_op(&mut h, OpType::Drill);
    check(&h, 8, 5.5);
    let name = h.state().state.op_ui.name.clone();
    h.state_mut().state.put_tool_in_draft("DR-0800");
    h.run_steps(4);
    check(&h, 8, 5.5);
    assert!(h.query_by_label("Take DR-0550").is_some(), "{:?}", structural::painted(&h));
    click(&mut h, "Detect holes");
    check(&h, 4, 8.0);
    assert_eq!(drill(&stored(&h, &name).params).len(), 4);
    click(&mut h, "All holes");
    assert_eq!(page(&h).len(), 14);
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    assert_eq!(drill(&stored(&h, &name).params).len(), 4, "one step back");
}

/// A spot goes on each hole: it has no size of its own.
#[test]
fn a_spot_drill_detects_every_hole() {
    let mut h = plate(&["DR-0550"]);
    let st = &mut h.state_mut().state;
    let drill = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").expect("a drill").1;
    let tool = camcraft_app::tools::Tool { kind: camcraft_app::tools::ToolKind::SpotDrill, tip_angle: 90.0, ..drill };
    st.pending.push_back(CommandKind::AddTool { name: "SP-0600-90".into(), tool });
    st.drain_actions();
    new_op(&mut h, OpType::Drill);
    h.state_mut().state.put_tool_in_draft("SP-0600-90");
    h.run_steps(4);
    click(&mut h, "Detect holes");
    assert_eq!(page(&h).len(), 14);
}

/// A tool that the user names in the library stays the tool.
#[test]
fn a_named_tool_is_never_exchanged() {
    let mut h = plate(&["DR-0550", "DR-0400"]);
    let st = &mut h.state_mut().state;
    crate::actions::add_operation_with(st, OpType::Drill.ordinal(), "DR-0400");
    st.drain_actions();
    st.sync_ops_ui();
    assert_eq!(st.op_ui.tool, "DR-0400", "{}", st.status);
}
