//! The Tool library's Remove menu and keys share a question for an unused
//! tool. A tool still in use must remain present, with the operations named.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::egui_app::kit_prompt,
//! ui::egui_app::tool_settings, ui::state.
//! Provenance: our own structural tests over the AccessKit tree and the
//! command history; no HSMWorks material involved.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use super::tool_library_editor::{H, click_window_button, open_in_window};
use super::*;
use crate::egui_app::tool_library_dialog::item_actions::REMOVE as DELETE;

const USED: &str = "EM-0600-4FL";
const TOOL: &str = "EM-0800-4FL";
/// The prompt's confirm: `kit_prompt::named("Delete", [tool])`.
const CONFIRM: &str = "Delete EM-0800-4FL";

fn exists(h: &H, name: &str) -> bool {
    model::find_by_name(&h.state().state.world, name).is_some()
}

/// Editor over an unused tool, alongside the seeded operation's cutter.
fn unused() -> H {
    let mut h = shell_harness();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).expect("catalog tool").1;
    h.state_mut().state.pending.push_back(CommandKind::AddCatalogTool { name: TOOL.into(), tool });
    h.run_steps(3);
    open_in_window(&mut h, TOOL);
    h
}

fn clicked() -> H {
    let mut h = unused();
    click_window_button(&mut h, DELETE);
    h
}

fn editing(h: &H) -> bool {
    h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()) == Some(TOOL)
}

fn queued(h: &H) -> bool {
    h.state().state.pending.iter().any(|c| matches!(c, CommandKind::DeleteTool(_)))
}

fn asking(h: &H) -> bool {
    h.query_by_label(CONFIRM).is_some()
}

fn key(h: &mut H, k: egui::Key) {
    h.input_mut().events.push(egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(3);
}

#[test]
fn one_click_asks_and_deletes_nothing() {
    let h = clicked();
    assert!(exists(&h, TOOL), "one click deleted the tool");
    assert!(asking(&h), "the click opens the prompt, whose confirm names the tool");
    assert!(!queued(&h), "the question queues no command");
    assert_eq!(
        h.state().state.tool_library.as_ref().and_then(|v| v.tool_delete_ask.as_deref()),
        Some(TOOL),
        "the window knows which tool it asks about"
    );
}

#[test]
fn cancel_keeps_the_tool_and_the_window() {
    let mut h = clicked();
    h.get_all_by_label("Cancel").last().expect("the prompt's Cancel").click();
    h.run_steps(3);
    assert!(!asking(&h) && exists(&h, TOOL));
    assert!(h.state().state.tool_library.is_some(), "the window stays open");
    assert!(editing(&h), "the editor is still there");
}

#[test]
fn the_named_confirm_deletes_in_one_undo_step() {
    let mut h = clicked();
    h.get_by_label(CONFIRM).click();
    h.run_steps(3);
    assert!(!exists(&h, TOOL), "the confirm deleted the tool");
    assert!(!asking(&h), "the question closed");
    assert!(h.state().state.tool_library.is_some(), "the window stays open on its list");
    assert!(
        h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).is_none(),
        "the editor closed with its tool"
    );

    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(exists(&h, TOOL), "undo restores the tool with every record");
}

#[test]
fn enter_answers_the_prompt_nothing() {
    let mut h = clicked();
    key(&mut h, egui::Key::Enter);
    assert!(exists(&h, TOOL), "Enter deleted the tool");
    assert!(asking(&h), "Enter answers nothing");
}

#[test]
fn escape_drops_only_the_question() {
    let mut h = clicked();
    key(&mut h, egui::Key::Escape);
    assert!(!asking(&h), "Escape drops the question");
    assert!(exists(&h, TOOL));
    assert!(h.state().state.tool_library.is_some(), "the window stays open");
    assert!(editing(&h));
}

/// #6301: the kit order (the named confirm, then Cancel); the keys are
/// pinned by the Enter and Escape tests above.
#[test]
fn the_delete_prompt_keeps_the_kit_order() {
    use crate::egui_app::kit_prompt::pin::{assert_kit_order, prompt_rect};
    let h = clicked();
    assert_kit_order(prompt_rect(&h.ctx, "tool-library-tool-delete-prompt"), h.get_all_by_role(Role::Button), &[CONFIRM, "Cancel"]);
}

/// The document must own the name: a catalog entry, a library component or a
/// name that is gone is never asked about and never deleted.
#[test]
fn a_question_about_a_tool_the_document_does_not_own_deletes_nothing() {
    let mut h = shell_harness();
    h.run_steps(2);
    let Some((catalog, _)) = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| model::find_by_name(&h.state().state.world, n).is_none())
    else {
        panic!("the catalog has a tool the document does not");
    };
    {
        let state = &mut h.state_mut().state;
        state.open_tool_library();
        state.tool_library.as_mut().expect("the window is open").tool_delete_ask = Some(catalog.to_string());
    }
    h.run_steps(3);
    let state = &h.state().state;
    assert!(!state.pending.iter().any(|c| matches!(c, CommandKind::DeleteTool(_))), "no delete of a name the document lacks");
    assert!(
        state.tool_library.as_ref().is_some_and(|v| v.tool_delete_ask.is_none()),
        "the question drops with its subject"
    );
    assert!(h.query_by_label(&format!("Delete {catalog}")).is_none(), "no prompt is drawn");
}

#[test]
fn remove_and_both_keys_refuse_the_used_tool_by_operation_name() {
    for k in [None, Some(Key::Delete), Some(Key::Backspace)] {
        let mut h = shell_harness();
        open_in_window(&mut h, USED);
        let done = h.state().state.history.done_len();
        if let Some(k) = k {
            key(&mut h, k);
        } else {
            click_window_button(&mut h, DELETE);
        }
        let st = &h.state().state;
        let v = st.tool_library.as_ref().expect("library stays open");
        assert!(v.tool_delete_ask.is_none() && !queued(&h));
        assert!(exists(&h, USED) && exists(&h, "Contour1"));
        assert_eq!(st.history.done_len(), done);
        assert!(v.shelf.note.as_deref().is_some_and(|s| s.contains("Contour1")), "{k:?}: {:?}", v.shelf.note);
        let op = model::find_by_name(&st.world, "Contour1").expect("the operation");
        assert_ne!(crate::operation_state::OperationState::of(&st.world, &op).word, crate::operation_state::Word::Blocked);
    }
}

#[test]
fn both_keys_open_the_same_question_and_delete_an_unused_tool_in_one_step() {
    for k in [Key::Delete, Key::Backspace] {
        let mut h = unused();
        let done = h.state().state.history.done_len();
        key(&mut h, k);
        assert!(asking(&h) && exists(&h, TOOL), "{k:?} asks about the editor's tool");
        key(&mut h, Key::Enter);
        assert!(asking(&h) && exists(&h, TOOL), "Enter does not delete");
        h.get_by_label(CONFIRM).click();
        h.run_steps(4);
        assert!(!exists(&h, TOOL) && exists(&h, USED));
        assert_eq!(h.state().state.history.done_len(), done + 1);
        h.state_mut().state.pending.push_back(CommandKind::Undo);
        h.run_steps(3);
        assert!(exists(&h, TOOL) && exists(&h, "Block"));
    }
}

#[test]
fn both_keys_stay_in_the_search_field() {
    for k in [Key::Delete, Key::Backspace] {
        let mut h = unused();
        let field = crate::egui_app::tool_library_dialog::list::SEARCH;
        super::tool_library_editor::click_window_button(&mut h, crate::egui_app::tool_library_dialog::PAGES[0]);
        h.get_by_role_and_label(Role::TextInput, field).focus();
        h.run_steps(2);
        h.get_by_role_and_label(Role::TextInput, field).type_text("EM");
        h.run_steps(2);
        key(&mut h, k);
        assert!(!asking(&h) && exists(&h, TOOL) && exists(&h, "Block"));
        assert_eq!(h.state().state.tool_search, if k == Key::Backspace { "E" } else { "EM" });
    }
}

/// Some tests need a previously broken document, which the UI now refuses
/// to create. Build that fixture with the raw command as in mcp_live_generate.
pub(super) fn missing_tool(st: &mut State, name: &str) {
    let gone = camcraft_app::commands::DeleteTool::new(&st.world, name).expect("tool exists");
    st.history.execute(&st.world, gone);
    st.doc_version += 1;
}

/// Regression for lost work when a tool is selected over a selected model.
#[test]
fn library_delete_does_not_remove_the_model_behind_it() {
    let mut h = shell_harness();
    h.get_by_label("Browser: Block").click();
    h.run_steps(3);
    open_in_window(&mut h, USED);
    assert_eq!(h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()), Some(USED));
    assert!(super::tool_library_editor::library_window(&h).query_all_by_label(USED).next().is_some());
    assert!(exists(&h, "Block"));
    key(&mut h, egui::Key::Delete);
    assert!(exists(&h, "Block"), "Delete in Tool library removed Block behind it");
}
