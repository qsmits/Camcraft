//! Deleting a page target, a used source or an operation through the UI queue.
//! Gate map: covers ui::state, app::commands.
//! Provenance: CamCraft operation command and history tests.

use super::*;

pub(super) fn delete_used(state: &mut State, name: &str) {
    state.pending.push_back(CommandKind::DeleteByName(name.into()));
    state.drain_actions();
    let revision = state.history.revision().get();
    state.pending.push_back(CommandKind::AnswerDelete { revision, delete: true });
    state.drain_actions();
}

#[test]
fn pane_target_routes_then_falls_back_to_selection() {
    let mut state = State::new();
    stock_and_tool(&mut state);
    create_face(&mut state);

    // Selection alone routes the pane (the fallback).
    state.pending.push_back(CommandKind::Select(Some("Face1".into())));
    state.drain_actions();
    assert_eq!(state.pane_target(), UiTarget::Operation("Face1".into()));

    // An explicit target wins over the selection...
    state.ui_target = UiTarget::Tool("EM-0400-2FL".into());
    assert_eq!(state.pane_target(), UiTarget::Tool("EM-0400-2FL".into()));

    // Neither UI command can strand an operation without its tool.
    let before = state.history.done_len();
    for cmd in [CommandKind::DeleteTool("EM-0400-2FL".into()), CommandKind::DeleteByName("EM-0400-2FL".into())] {
        state.pending.push_back(cmd);
        state.drain_actions();
        assert_eq!(state.history.done_len(), before);
        assert!(state.status.contains("Face1"), "{}", state.status);
        assert_eq!(state.pane_target(), UiTarget::Tool("EM-0400-2FL".into()));
    }

    // Simulate a pre-existing broken document. The fallback (the selected
    // operation) takes over once the target no longer resolves.
    let gone = camcraft_app::commands::DeleteTool::new(&state.world, "EM-0400-2FL").expect("tool");
    state.history.execute(&state.world, gone);
    assert_eq!(state.pane_target(), UiTarget::Operation("Face1".into()));

    // The stock page is a target even with no stock yet: creating it is
    // what that page is for.
    delete_used(&mut state, STOCK_NAME);
    state.ui_target = UiTarget::Stock;
    assert_eq!(state.pane_target(), UiTarget::Stock);
}

#[test]
fn delete_operation_round_trips_through_the_queue() {
    let mut state = State::new();
    stock_and_tool(&mut state);
    create_face(&mut state);
    state.pending.push_back(CommandKind::GenerateOperation("Face1".into()));
    state.drain_actions();
    let first = cache(&state, "Face1").expect("cache");

    state.pending.push_back(CommandKind::DeleteOperation("Face1".into()));
    state.drain_actions();
    assert_eq!(state.status, "deleted operation Face1");
    assert!(model::find_by_name(&state.world, "Face1").is_none());

    state.pending.push_back(CommandKind::Undo);
    state.drain_actions();
    assert_eq!(cache(&state, "Face1"), Some(first), "the cached path rides the undo snapshot");
    assert_eq!(status(&state, "Face1"), OpStatus::Ok);
}
