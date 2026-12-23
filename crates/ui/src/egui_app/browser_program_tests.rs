//! Gate map: ui::egui_app::browser_tree and program entry order.
//! Provenance: CamCraft's setup membership, Browser and frame cost rules.

use camcraft_app::commands::CreateSetup;
use camcraft_app::operation::AfterOperation;
use camcraft_app::schema::ProgramEntry;
use camcraft_app::world::Entity;
use camcraft_app::{model, testkit};
use std::sync::Arc;

use super::{State, setup_ops};

fn document() -> (State, Entity) {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    let first = model::find_by_name(&state.world, "Contour1").expect("operation");
    (state, first)
}

fn check(state: &State, names: &[&str], tools: usize, builds: u32) {
    let (rows, costs) = crate::frame_cost::record(|| {
        let rows = setup_ops(state, None);
        assert!(Arc::ptr_eq(&rows, &setup_ops(state, None)));
        rows
    });
    let count: u32 = costs.iter().filter(|c| c.name == "browser/sequence.build").map(|c| c.count).sum();
    assert_eq!(count, builds);
    assert_eq!(rows.ops.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), names);
    assert_eq!(rows.tools, tools);
}

#[test]
fn the_mouse_and_the_selection_leave_the_sequence_alone() {
    let (mut state, _) = document();
    check(&state, &["Contour1"], 1, 1);
    state.viewport_hot = true;
    state.hover = Some(crate::state::HoverHit { entity: "Block".into(), facet: 1, feature: None });
    state.selection.clear();
    check(&state, &["Contour1"], 1, 0);
}

#[test]
fn a_history_reset_drops_the_old_entity_list() {
    let (mut state, _) = document();
    check(&state, &["Contour1"], 1, 1);
    state.history.clear();
    check(&state, &["Contour1"], 1, 1);
}

#[test]
fn a_new_tool_on_an_existing_row_changes_the_distinct_count() {
    let (state, first) = document();
    let w = &state.world;
    let second = testkit::model(w, "Contour2");
    let mut op = model::operation_of(w, &first).expect("operation");
    second.entity_view(w).set(op.clone());
    check(&state, &["Contour1", "Contour2"], 1, 1);
    op.tool = "Other cutter".into();
    second.entity_view(w).set(op);
    check(&state, &["Contour1", "Contour2"], 2, 1);
}

#[test]
fn a_pause_has_a_position_but_no_tool() {
    let (state, first) = document();
    let w = &state.world;
    let pause = testkit::model(w, "Pause");
    let position = |e: Entity, order| {
        let mut meta = model::operation_meta_of(w, &e);
        meta.order = Some(order);
        e.entity_view(w).set(meta);
    };
    position(first, 1);
    position(pause, 2);
    check(&state, &["Contour1"], 1, 1);
    pause.entity_view(w).set(ProgramEntry { action: AfterOperation::ProgramStop, setup: None, suppressed: false });
    check(&state, &["Contour1", "Pause"], 1, 1);
    position(pause, 0);
    check(&state, &["Pause", "Contour1"], 1, 1);
}

#[test]
fn each_setup_keeps_its_own_rows_when_an_operation_moves() {
    let (mut state, first) = document();
    let w = &state.world;
    for name in ["Setup1", "Setup2"] {
        state.history.execute(w, CreateSetup::new(w, Some(name), None).expect("setup"));
    }
    let one = Some("Setup1");
    let two = Some("Setup2");
    let before = setup_ops(&state, one);
    assert_eq!(before.ops[0].1, first);
    assert_eq!(before.tools, 1);
    let empty = setup_ops(&state, two);
    assert!(empty.ops.is_empty());
    assert_eq!(empty.tools, 0);
    assert!(Arc::ptr_eq(&before, &setup_ops(&state, one)));
    let mut op = model::operation_of(w, &first).expect("operation");
    op.setup = Some("Setup2".into());
    first.entity_view(w).set(op);
    assert!(setup_ops(&state, one).ops.is_empty());
    let after = setup_ops(&state, two);
    assert_eq!(after.ops[0].1, first);
    assert_eq!(after.tools, 1);
}
