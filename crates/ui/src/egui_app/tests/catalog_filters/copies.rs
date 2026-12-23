//! Flow v2 slice 39: a tool of the document is a copy of the library's: the
//! row says when it differs, "Update from library…" shows the values and is
//! one undo step, and an edit of a tool that several operations share can go
//! to a copy for one of them.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state_tool_use and
//! app::commands::tool_clamp.
//! Provenance: our own tests over our own records; no HSMWorks material
//! involved.

use camcraft_app::units::Unit;
use camcraft_app::{model, my_tools as store, tool_numbers};
use egui::accesskit::Role;

use super::super::tool_library_editor::{H, click_window_button, draft, library_window, tool};
use super::*;
use crate::egui_app::tool_library_dialog::item_actions::MORE;
use crate::egui_app::tool_library_dialog::{frame, library_diff, tool_editor};
use crate::state::{CommandKind, ToolSource};

const TOOL: &str = "EM-0600-4FL";

fn state_word(h: &mut H, name: &str) -> (String, String) {
    let st = &mut h.state_mut().state;
    st.open_tool_library();
    st.close_tool_in_library();
    if let Some(v) = st.tool_library.as_mut() {
        v.source = ToolSource::Document;
    }
    h.run_steps(3);
    let view = h.state().state.tool_list.shelf.view();
    let row = view.row(name).map(|(_, r)| r.cells[crate::egui_app::tool_library_dialog::shelf_rows::STATE].clone());
    (row.unwrap_or_default(), view.count.clone())
}

fn change(h: &mut H, f: impl FnOnce(&mut camcraft_app::tools::Tool)) {
    let mut t = tool(h, TOOL);
    f(&mut t);
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name: TOOL.into(), tool: t });
    h.run_steps(3);
}

fn update(h: &mut H) {
    if let Some(v) = h.state_mut().state.tool_library.as_mut() {
        v.shelf.document.selected = Some(TOOL.to_owned());
    }
    h.run_steps(2);
    library_window(h).get_by_role_and_label(Role::ComboBox, MORE).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, library_diff::UPDATE).click();
    h.run_steps(3);
}

/// The document's tool as the shipped library has it.
fn as_shipped(h: &mut H) {
    let (_, t) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).expect("shipped");
    h.state_mut().state.pending.push_back(CommandKind::ChangeTool { name: TOOL.into(), tool: t });
    h.run_steps(3);
}

#[test]
fn a_changed_copy_differs_and_update_shows_the_values_and_is_one_undo_step() {
    let mut h = shell_harness();
    as_shipped(&mut h);
    let shipped = tool(&h, TOOL);
    let (word, count) = state_word(&mut h, TOOL);
    assert!(word != library_diff::DIFFERS && !count.contains("differ"), "{word} / {count}");
    change(&mut h, |t| t.diameter = 5.9);
    let changed = tool(&h, TOOL);
    let (word, count) = state_word(&mut h, TOOL);
    assert_eq!(word, library_diff::DIFFERS);
    assert!(count.contains("1 differs from the library"), "{count}");
    let (done, number) = (h.state().state.history.done_len(), tool_numbers::number_of(&h.state().state.world, TOOL));
    update(&mut h);
    for text in ["Diameter", "5.900 mm", "6.000 mm", "Shipped"] {
        assert!(h.query_all_by_label(text).next().is_some(), "the question shows {text:?}");
    }
    assert!(h.query_all_by_label_contains("will need a new toolpath: Contour1").next().is_some());
    h.get_all_by_label("Cancel").last().expect("Cancel").click();
    h.run_steps(3);
    assert_eq!(tool(&h, TOOL), changed, "nothing changes without the confirm");
    update(&mut h);
    h.get_by_label(&format!("Update {TOOL}")).click();
    h.run_steps(3);
    assert_eq!(tool(&h, TOOL), shipped);
    assert_eq!(h.state().state.history.done_len(), done + 1, "one undo step");
    assert_eq!(tool_numbers::number_of(&h.state().state.world, TOOL), number, "the number stays");
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
    assert_eq!(tool(&h, TOOL), changed);
}

#[test]
fn a_tool_of_the_user_is_the_source_before_the_shipped_one() {
    let dir = std::env::temp_dir().join(format!("camcraft-ui-copies-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = shell_harness();
    h.state_mut().state.tool_list.mine.dir = Some(Some(dir.clone()));
    let mut own = tool(&h, TOOL);
    own.flute_len += 2.0;
    std::fs::create_dir_all(&dir).expect("folder");
    store::add_tool(TOOL, own.clone(), &store::library_path(&dir)).expect("saved");
    h.state_mut().state.reload_my_tools();
    let number = tool_numbers::number_of(&h.state().state.world, TOOL);
    assert_eq!(state_word(&mut h, TOOL).0, library_diff::DIFFERS);
    let done = h.state().state.history.done_len();
    update(&mut h);
    assert!(h.query_all_by_label("My tools").next().is_some(), "the question names the library");
    h.get_by_label(&format!("Update {TOOL}")).click();
    h.run_steps(3);
    assert!((tool(&h, TOOL).flute_len - own.flute_len).abs() < 1e-9, "{}", h.state().state.status);
    assert_eq!((h.state().state.history.done_len(), tool_numbers::number_of(&h.state().state.world, TOOL)), (done + 1, number));
    assert_ne!(state_word(&mut h, TOOL).0, library_diff::DIFFERS);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two tools that are not the same always give at least one row.
#[test]
fn a_difference_is_never_silent() {
    let base = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).expect("shipped").1;
    assert!(library_diff::changes(&base, &base, Unit::Millimeters).is_empty());
    let mut edits = vec![base.clone(), base.clone(), base.clone()];
    edits[0].diameter += 1e-7;
    edits[1].center_cutting = !base.center_cutting;
    edits[2].holder_len += 1.0;
    for t in &edits {
        assert_eq!(library_diff::changes(t, &base, Unit::Millimeters).len(), 1, "{t:?}");
    }
}

/// The seeded document with a second operation on the same tool.
fn shared() -> (H, String) {
    let mut h = shell_harness();
    h.run_steps(2);
    crate::actions::add_operation(&mut h.state_mut().state, 1);
    h.run_steps(4);
    let users = crate::egui_app::tool_library_dialog::tool_card::users(&h.state().state, TOOL);
    assert_eq!(users.len(), 2, "{users:?} {}", h.state().state.status);
    let other = users.iter().find(|n| n.as_str() != "Contour1").cloned().expect("the second one");
    h.state_mut().state.open_tool_in_library(TOOL);
    h.run_steps(4);
    (h, other)
}

fn op(h: &H, name: &str) -> camcraft_app::schema::Operation {
    let w = &h.state().state.world;
    model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("the operation")
}

/// The second read of 23 Dec: the copy of a four-flute mill gets two flutes.
/// The operation keeps its surface speed and its feed per tooth (S3000 F120
/// is S3000 F60), and at 5 mm instead of 6 mm S3600 F144 on four flutes.
#[test]
fn a_copy_for_one_keeps_the_surface_speed_and_the_feed_per_tooth() {
    for (share, flutes, want) in [(1.0, 2, (3000.0, 60.0)), (5.0 / 6.0, 4, (3600.0, 144.0))] {
        let (mut h, other) = shared();
        let name = other;
        {
            let st = &mut h.state_mut().state;
            let bare = camcraft_app::tools::Tool { flutes: Some(4), tool_material: None, ..model::find_by_name(&st.world, TOOL).and_then(|e| model::tool_of(&st.world, &e)).expect("tool") };
            st.pending.push_back(CommandKind::ChangeTool { name: TOOL.to_owned(), tool: bare });
            st.drain_actions();
            let mut p = model::find_by_name(&st.world, &name).and_then(|e| model::operation_of(&st.world, &e)).expect("op").params;
            *camcraft_app::cutting::feed_mut(&mut p).expect("a milling feed") = 120.0;
            let edit = camcraft_app::commands::EditOperationParams::with_params_and_spindle_rpm(&st.world, &name, p, Some(3000.0), false).expect("typed");
            st.history.execute(&st.world, edit);
            st.doc_version += 1;
            let mut t = model::find_by_name(&st.world, TOOL).and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
            t.diameter *= share;
            t.flutes = Some(flutes);
            st.run_copy_tool_for(TOOL, &name, vec![CommandKind::ChangeTool { name: TOOL.to_owned(), tool: t }]);
        }
        let now = op(&h, &name);
        assert_ne!(now.tool, TOOL, "{}", h.state().state.status);
        assert_eq!((now.spindle_rpm, camcraft_app::cutting::feed_of(&now.params)), (Some(want.0), Some(want.1)), "{}", h.state().state.status);
    }
}

#[test]
fn a_shared_tool_asks_where_the_edit_goes_and_a_copy_changes_one_operation() {
    let (mut h, other) = shared();
    assert!(library_window(&h).query_all_by_label_contains("Used by 2 operations").next().is_some());
    let (before, a, b) = (tool(&h, TOOL), op(&h, "Contour1"), op(&h, &other));
    library_window(&h).query_all_by_label(tool_editor::COPY).next().expect("the choice").click();
    h.run_steps(3);
    let chosen = h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).and_then(|e| e.copy_for.clone()).expect("an operation");
    draft(&mut h).diameter = 5.0;
    let done = h.state().state.history.done_len();
    h.run_steps(2);
    click_window_button(&mut h, frame::APPLY);
    h.run_steps(3);
    let st = &h.state().state;
    let copy = op(&h, &chosen).tool;
    assert_ne!(copy, TOOL, "{}", st.status);
    assert!((tool(&h, &copy).diameter - 5.0).abs() < 1e-9 && tool(&h, TOOL) == before, "only the copy has the edit");
    let (kept, was) = if chosen == "Contour1" { (op(&h, &other), &b) } else { (op(&h, "Contour1"), &a) };
    assert_eq!(kept.tool, was.tool, "the other operation keeps the tool");
    let mine = if chosen == "Contour1" { &a } else { &b };
    let _ = mine;
    assert_ne!(tool_numbers::number_of(&st.world, &copy), tool_numbers::number_of(&st.world, TOOL), "a number of its own");
    assert_eq!(st.history.done_len(), done + 1, "one undo step");
    assert_eq!(st.tool_library.as_ref().and_then(|v| v.open_tool()), Some(copy.as_str()), "the editor shows the copy");
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
    assert_eq!(op(&h, &chosen).tool, TOOL);
    assert!(!h.state().state.tool_names().contains(&copy), "undo takes the copy away");
}

#[test]
fn a_refused_edit_of_the_copy_leaves_nothing_behind() {
    let (mut h, _) = shared();
    library_window(&h).query_all_by_label(tool_editor::COPY).next().expect("the choice").click();
    h.run_steps(3);
    draft(&mut h).diameter = -1.0;
    let (done, names) = (h.state().state.history.done_len(), h.state().state.tool_names());
    h.run_steps(2);
    click_window_button(&mut h, frame::APPLY);
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!((st.history.done_len(), st.tool_names()), (done, names), "{}", st.status);
    assert!(st.error_for(crate::state::ErrorScope::Tool).is_some());
    assert!((draft(&mut h).diameter + 1.0).abs() < 1e-9, "the typed value stays");
}

/// D17: a number on a machine that is typed for a copy lands on the copy. The
/// shared tool keeps its own ones.
#[test]
fn a_number_on_a_machine_goes_to_the_copy() {
    let (mut h, other) = shared();
    let stated = |h: &H, name: &str| {
        let w = &h.state().state.world;
        model::find_by_name(w, name).map(|e| camcraft_app::tool_numbers_on::stated(w, &e)).expect("a tool")
    };
    let was = stated(&h, TOOL);
    let steps = vec![CommandKind::SetToolNumbers { name: TOOL.into(), own: None, on: vec![(String::new(), Some(777))] }];
    h.state_mut().state.pending.push_back(CommandKind::CopyToolFor { tool: TOOL.into(), op: other.clone(), steps });
    h.run_steps(3);
    let copy = op(&h, &other).tool;
    assert_ne!(copy, TOOL, "{}", h.state().state.status);
    assert_eq!(stated(&h, &copy), [(String::new(), 777)]);
    assert_eq!(stated(&h, TOOL), was, "the shared tool keeps its numbers");
}

#[test]
fn review_s10_tool_users_are_shared_between_unchanged_reads() {
    use crate::egui_app::tool_library_dialog::tool_card::users;
    let (mut h, other) = shared();
    let first = users(&h.state().state, TOOL);
    let second = users(&h.state().state, TOOL);
    assert_eq!(first.as_ptr(), second.as_ptr(), "unchanged reads share the usage list");
    h.state_mut().state.run(crate::state::CommandKind::DeleteOperation(other.clone()));
    let deleted = users(&h.state().state, TOOL);
    assert_eq!(deleted.len(), 1);
    h.state_mut().state.run(crate::state::CommandKind::Undo);
    let undone = users(&h.state().state, TOOL);
    assert_eq!(undone.len(), 2);
    assert!(undone.contains(&other));
}

#[test]
fn libs_red_s9_update_says_the_fitted_holder_stays() {
    let dir = std::env::temp_dir().join(format!("camcraft-ui-update-holder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut h = shell_harness();
    h.run_steps(2);
    h.state_mut().state.tool_list.mine.dir = Some(Some(dir.clone()));
    let mut own = tool(&h, TOOL);
    own.rpm *= 0.5;
    store::add_tool(TOOL, own.clone(), &store::library_path(&dir)).expect("saved without a holder");
    h.state_mut().state.reload_my_tools();
    h.state_mut().state.pending.push_back(CommandKind::SetToolHolder { name: TOOL.into(), entry: "BT30 ER20".into(), gauge: None, projection: None });
    h.run_steps(3);
    let holder = |h: &H| {
        let w = &h.state().state.world;
        model::find_by_name(w, TOOL).and_then(|e| camcraft_app::tool_body::body_of(w, &e)).and_then(|b| b.library).map(|r| r.entry)
    };
    assert_eq!(holder(&h).as_deref(), Some("BT30 ER20"));
    assert_eq!(state_word(&mut h, TOOL).0, library_diff::DIFFERS);
    update(&mut h);
    let stated = h.query_all_by_label_contains("Holder stays").next().is_some();
    let says_none = h.query_all_by_label("none").next().is_some();
    h.get_by_label(&format!("Update {TOOL}")).click();
    h.run_steps(3);
    assert_eq!(tool(&h, TOOL).rpm, own.rpm);
    assert_eq!(holder(&h).as_deref(), Some("BT30 ER20"));
    assert!(stated && !says_none, "the preview must say the holder stays, but it says none = {says_none}");
    // The fitted holder is now the only difference. Do not offer a
    // fictitious update that cannot remove it or stale any operation.
    let done = h.state().state.history.done_len();
    update(&mut h);
    assert!(h.query_all_by_label_contains("Holder stays").next().is_some());
    assert!(h.query_all_by_label_contains("There are no values to update").next().is_some());
    assert!(h.query_all_by_label(&format!("Update {TOOL}")).next().is_none());
    assert_eq!(h.state().state.history.done_len(), done);
    let _ = std::fs::remove_dir_all(&dir);
}
