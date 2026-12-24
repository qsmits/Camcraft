//! #8476: a library window on top owns the keys. Delete with the Tool
//! library open must not delete the model selected behind it, and the
//! same key still deletes once no window is open. Driven through the
//! shell's own keyboard layer and drain, as a real frame runs them.
//! Provenance: our own keyboard law; no vendor material consulted.
//!
//! Gate map: covers ui::egui_app::panes::key_owner.

use egui::{Event, Key, Modifiers, Vec2};

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;

use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, State};

/// One model, imported and selected, as a Browser click leaves it.
fn with_block() -> State {
    let mut state = State::new();
    state.history.execute(
        &state.world,
        ImportModel::from_mesh("Block", cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 20.0, 10.0))),
    );
    state.doc_version += 1;
    state.pending.push_back(CommandKind::Select(Some("Block".into())));
    state.drain_actions();
    state
}

/// The keyboard layer, then the drain: the shell's order.
fn frame(ui: &mut egui::Ui, st: &mut State) {
    super::panes::shortcuts(ui, st);
    st.drain_actions();
}

fn press_delete(state: State) -> Harness<'static, State> {
    let mut harness = Harness::builder().with_size(Vec2::new(400.0, 300.0)).build_ui_state(frame, state);
    harness.run();
    harness.input_mut().events.push(Event::Key {
        key: Key::Delete,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    harness.run_steps(2);
    harness
}

fn has_block(state: &State) -> bool {
    model::find_by_name(&state.world, "Block").is_some()
}

#[test]
fn delete_with_the_tool_library_open_keeps_the_model_behind_it() {
    let mut state = with_block();
    state.open_tool_library();
    assert!(state.tool_library.is_some(), "the Tool library opens");

    let harness = press_delete(state);
    let st = harness.state();
    assert!(has_block(st), "Delete in Tool library removed Block behind it");
    assert!(st.tool_library.is_some(), "the window stays open");
    let status = st.status.to_string();
    assert!(
        status.contains("Del did nothing") && status.contains("Tool library"),
        "the held key says why on the status line: {status}"
    );
}

#[test]
fn delete_with_no_window_open_still_deletes_the_selection() {
    let state = with_block();
    assert!(has_block(&state), "the fixture imports Block");
    assert!(state.tool_library.is_none(), "no window is open");

    let harness = press_delete(state);
    assert!(!has_block(harness.state()), "Delete with no window on top deletes the selected model");
}
