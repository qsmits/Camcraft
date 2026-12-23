//! Unapplied drill edits across calculation and close, from the CamCraft library review.
use super::{GenerateOperation, State, job, page_of};

fn edit_diameter(state: &mut State) {
    state.open_tool_in_library("DR-0600");
    state.with_library_draft(|s, _| s.tool_ui.diameter = 5.97).expect("editor");
    assert!(state.library_fields_changed());
}

#[test]
fn libs_red_s6_generation_preserves_tool_edit() {
    let mut page = page_of(job("DR-0600"), "Drill", "DR-0600");
    let state = page.state_mut();
    edit_diameter(state);
    state.execute_edit(GenerateOperation::new(&state.world, "Op").expect("generate"));
    assert_eq!(state.with_library_draft(|s, _| s.tool_ui.diameter), Some(5.97));
    assert!(state.library_fields_changed());
}

#[test]
fn libs_red_s7_quit_checks_editor_before_clean_history() {
    let mut state = job("DR-0600");
    state.history.mark_clean();
    edit_diameter(&mut state);
    crate::actions::quit(&mut state);
    state.drain_actions();
    assert!(!state.request_quit, "exits with an unapplied tool edit");
    assert!(state.library_fields_changed());
}

#[test]
fn a_batch_finishing_after_typing_keeps_the_edit_before_the_next_draw() {
    let mut shell = super::super::ShellUi::seeded();
    let state = &mut shell.state;
    super::super::generate_progress::stale_contour(state);
    let (round, tx) = state.hold_batch_for_test();
    state.open_tool_in_library("EM-0600-4FL");
    state.with_library_draft(|s, _| s.tool_ui.diameter = 5.97).expect("editor");
    assert!(state.library_fields_changed());
    let before = state.doc_version;
    assert!(tx.send(round.finish()).is_ok());
    state.poll_generation();
    assert!(state.doc_version > before);
    assert!(state.library_fields_changed());
    assert_eq!(state.with_library_draft(|s, _| s.tool_ui.diameter), Some(5.97));
}

#[test]
fn quit_returns_to_the_edited_tab_and_discard_still_checks_the_document() {
    let mut state = job("DR-0600");
    let id = state.document_id();
    edit_diameter(&mut state);
    state.new_document();
    assert_ne!(state.document_id(), id);
    crate::actions::quit(&mut state);
    state.drain_actions();
    assert_eq!(state.document_id(), id);
    assert_eq!(state.unapplied_tool_name(), Some("DR-0600"));
    state.resolve_unsaved(crate::unsaved::UnsavedChoice::Cancel);
    assert!(state.library_fields_changed());
    crate::actions::quit(&mut state);
    state.drain_actions();
    state.discard_tool_and_retry_close();
    state.drain_actions();
    assert!(!state.request_quit);
    assert!(state.unapplied_tool_name().is_none());
    assert!(matches!(state.unsaved_prompt, Some(crate::state::CommandKind::Quit)));
}

#[test]
fn close_checks_a_new_tool_even_on_a_blank_tab() {
    let mut state = State::new();
    state.new_tool_in_library();
    state.with_library_draft(|s, _| s.tool_ui.diameter += 1.0).expect("editor");
    state.request_close_document(state.document_id());
    assert!(state.unsaved_prompt.is_some());
    assert!(state.unapplied_tool_name().is_some());
}

#[test]
fn the_quit_question_returns_to_the_edit_or_discards_only_that_edit() {
    use super::super::{rack, shell_harness};
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;

    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &["DR-0600"]);
    h.run_steps(3);
    h.state_mut().state.history.mark_clean();
    edit_diameter(&mut h.state_mut().state);
    h.run_steps(3);
    let done = h.state().state.history.done_len();

    crate::actions::quit(&mut h.state_mut().state);
    h.run_steps(4);
    h.get_by_label("Unapplied tool edit");
    assert!(h.query_all_by_label_contains("Discard the changes to DR-0600").next().is_some());
    h.get_by_role_and_label(Role::Button, "Back to tool").click();
    h.run_steps(4);
    let state = &mut h.state_mut().state;
    assert!(!state.request_quit && state.unsaved_prompt.is_none());
    assert_eq!(state.with_library_draft(|s, _| s.tool_ui.diameter), Some(5.97));
    assert!(state.library_fields_changed());

    crate::actions::quit(state);
    h.run_steps(4);
    h.get_by_role_and_label(Role::Button, "Discard tool edit").click();
    h.run_steps(4);
    let state = &h.state().state;
    assert!(state.request_quit && state.unsaved_prompt.is_none());
    assert_eq!(state.history.done_len(), done);
    let drill = camcraft_app::model::find_by_name(&state.world, "DR-0600").expect("drill");
    assert_eq!(camcraft_app::model::tool_of(&state.world, &drill).expect("tool").diameter, 6.0);
}

#[test]
fn enter_and_escape_keep_an_unapplied_tool_edit() {
    use super::super::{rack, shell_harness};
    use egui_kittest::kittest::Queryable;

    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &["DR-0600"]);
    h.run_steps(3);
    h.state_mut().state.history.mark_clean();
    edit_diameter(&mut h.state_mut().state);
    h.run_steps(3);
    for key in [egui::Key::Enter, egui::Key::Escape] {
        crate::actions::quit(&mut h.state_mut().state);
        h.run_steps(4);
        h.get_by_label("Unapplied tool edit");
        h.key_press(key);
        h.run_steps(4);
        assert!(h.query_by_label("Unapplied tool edit").is_none(), "{key:?} answers");
        let state = &mut h.state_mut().state;
        assert!(!state.request_quit && state.unsaved_prompt.is_none(), "{key:?}");
        assert_eq!(state.with_library_draft(|s, _| s.tool_ui.diameter), Some(5.97), "{key:?} keeps the edit");
    }
}
