//! Selection list controls on a clean operation, from the interface plate report.
//! Gate map: covers ui::egui_app::holes_page, ui::egui_app::boundary.
use super::*;
use camcraft_app::operation::{BoundaryMode, BoundaryShape, ExtraBoundary};

#[test]
fn bulk_pick_holes_clear_and_undo_preserve_drill_settings() {
    let mut h = hole_op_harness("Drill");
    let st = &mut h.state_mut().state;
    let mut params = st.op_ui.params.clone();
    let OpParams::Drill { holes, .. } = &mut params else { panic!("drill") };
    *holes = (0..9).map(|i| Hole {
        xy: camcraft_app::geo2d::Point2::new(10.0 * f64::from(i), 0.0),
        radius: 5.0,
        entry_z: 10.0,
        floor_z: 0.0,
        through: false,
        stepped: false,
    }).collect();
    st.run(CommandKind::EditOperationParams { name: "Op".into(), params: params.clone() });
    st.sync_ops_ui();
    assert_eq!(stored_holes(st).len(), 9, "{}", st.status);
    let history = st.history.done_len();
    h.run_steps(3);
    assert!(h.query_by_label("9 holes").is_some());
    assert!(h.query_by_label("Remove 1").is_none());
    h.get_by_label("Show all").click();
    h.run_steps(3);
    assert!(h.query_by_label("Remove 1").is_some());
    h.get_by_label("Clear").click();
    h.run_steps(3);
    assert!(stored_holes(&h.state().state).is_empty());
    assert_eq!(h.state().state.history.done_len(), history + 1);
    let mut cleared = params.clone();
    if let OpParams::Drill { holes, .. } = &mut cleared {
        holes.clear();
    }
    assert_eq!(h.state().state.op_ui.params, cleared);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(stored_holes(&h.state().state).len(), 9);
    assert_eq!(h.state().state.op_ui.params, params);
}

#[test]
fn bulk_pick_boundaries_clear_and_undo_preserve_offset() {
    let (mut h, name) = op_harness(OpType::Face, GeoPick::Face);
    let st = &mut h.state_mut().state;
    st.op_tab = SEC_GEO;
    st.op_groups.show_only(OpType::Face, SEC_GEO);
    let mut area = st.op_ui.area.clone();
    area.extra = vec![ExtraBoundary { mode: BoundaryMode::Include, shape: BoundaryShape::Stock }; 9];
    area.offset = 0.25;
    st.run(CommandKind::EditOperationBoundary {
        name,
        params: st.op_ui.params.clone(),
        area: area.clone(),
    });
    st.sync_ops_ui();
    assert_eq!(st.op_ui.area.extra.len(), 9, "{}", st.status);
    let history = st.history.done_len();
    h.run_steps(3);
    if !h.state().state.boundary_view.shown {
        h.get_by_label("Boundary").scroll_to_me();
        h.run();
        h.get_by_label("Boundary").click();
        h.run_steps(3);
    }
    assert!(h.query_by_label("9 boundaries").is_some());
    assert!(h.query_by_label("Boundary 1 role").is_none());
    // Bring the whole collapsed Boundary group into view. The buttons
    // remain reachable without another scroll after expanding the list.
    h.get_by_label("Reset boundary").scroll_to_me();
    h.run();
    if let Some(path) = std::env::var_os("CAMCRAFT_BOUNDARY_SHOT") {
        let _gpu = crate::headless_gpu::gpu_guard();
        let out = std::path::PathBuf::from(path).with_extension("folded.png");
        h.render().expect("render").save(out).expect("save");
    }
    let show = h.get_by_label("Show all").rect();
    let pane = h.get_by_role_and_label(egui::accesskit::Role::Pane, "Properties").rect();
    for action in ["+ Pick a boundary", "+ Pick an open boundary", "+ Stock outline", "+ Part silhouette"] {
        let button = h.get_by_label(action).rect();
        assert!(pane.contains_rect(button), "{action} at {button:?} clipped by {pane:?}");
    }
    h.get_by_label("Show all").click();
    h.run_steps(3);
    if let Some(path) = std::env::var_os("CAMCRAFT_BOUNDARY_SHOT") {
        let _gpu = crate::headless_gpu::gpu_guard();
        h.render().expect("render").save(path).expect("save");
    }
    let pick = h.get_by_label("+ Pick a boundary").rect();
    let clears: Vec<_> = h.query_all_by_label("Clear").map(|n| n.rect()).collect();
    assert!(h.query_by_label("Boundary 1 role").is_some(),
        "Show all {show:?}, pick {pick:?}, pane {pane:?}: {}", h.state().state.status);
    h.query_all_by_label("Clear")
        .find(|n| pane.contains_rect(n.rect()) && pick.y_range().contains(n.rect().center().y))
        .unwrap_or_else(|| panic!("no Clear {clears:?} beside {pick:?} in {pane:?}"))
        .click();
    h.run_steps(3);
    assert!(h.state().state.op_ui.area.extra.is_empty(),
        "Clear {clears:?}, pick {pick:?}, pane {pane:?}: {}", h.state().state.status);
    assert_eq!(h.state().state.op_ui.area.offset, 0.25);
    assert_eq!(h.state().state.history.done_len(), history + 1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(h.state().state.op_ui.area, area);
    assert_eq!(h.state().state.history.done_len(), history);
}
