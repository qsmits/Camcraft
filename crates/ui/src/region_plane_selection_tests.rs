//! Gate map: covers ui::region_plane.
//! Provenance: CamCraft's selected region overlay and seeded contour.

use std::sync::Arc;

use camcraft_app::commands::SelectEntity;
use camcraft_app::{model, operation};

use super::selected_ops;
use crate::state::State;

fn document() -> State {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    let list = selected_ops(&state);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].0, "Contour1");
    assert!(Arc::ptr_eq(&list, &selected_ops(&state)));
    state
}

#[test]
fn a_new_history_rebuilds_the_selected_operations() {
    let mut state = document();
    let before = selected_ops(&state);
    let display = operation::display_revision(&state.world);
    state.history.clear();
    assert_eq!(operation::display_revision(&state.world), display);
    let after = selected_ops(&state);
    assert!(!Arc::ptr_eq(&before, &after));
    assert_eq!(before[0].0, after[0].0);
    assert!(Arc::ptr_eq(&after, &selected_ops(&state)));
}

#[test]
fn a_direct_operation_write_refreshes_the_selected_operation_without_a_history_step() {
    let state = document();
    let revision = state.history.revision();
    let before = selected_ops(&state);
    let entity = model::find_by_name(&state.world, "Contour1").expect("selected contour");
    let mut op = before[0].1.clone();
    op.suppressed = !op.suppressed;
    entity.entity_view(&state.world).set(op);
    assert_eq!(state.history.revision(), revision);
    let after = selected_ops(&state);
    assert!(!Arc::ptr_eq(&before, &after));
    assert_ne!(before[0].1.suppressed, after[0].1.suppressed);
    assert!(Arc::ptr_eq(&after, &selected_ops(&state)));
}

#[test]
fn changing_picks_refreshes_the_list_and_omits_non_operations() {
    let mut state = document();
    let revision = state.history.revision();
    let display = operation::display_revision(&state.world);
    let version = state.selection_version;
    let before = selected_ops(&state);
    assert!(SelectEntity::new(Some("Block")).select(&state.world, &mut state.selection));
    let block = selected_ops(&state);
    assert!(!Arc::ptr_eq(&before, &block));
    assert!(block.is_empty());
    assert!(Arc::ptr_eq(&block, &selected_ops(&state)));
    assert!(SelectEntity::new(Some("Contour1")).add_to(&state.world, &mut state.selection));
    let both = selected_ops(&state);
    assert_eq!(both.len(), 1);
    assert_eq!(both[0].0, "Contour1");
    assert!(Arc::ptr_eq(&both, &selected_ops(&state)));
    assert_eq!(state.selection_version, version);
    assert_eq!(state.history.revision(), revision);
    assert_eq!(operation::display_revision(&state.world), display);
}
