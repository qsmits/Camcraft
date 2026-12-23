//! "This edit goes to: A copy for one" holds for each road that writes the
//! tool, not only for Apply (found by the reader of slice 49b): Swap and
//! Detach of the component stack, the window "Edit tool shape" (cutter,
//! profile, body), and a number on a machine. The shared tool and the other
//! operation keep each record, and one undo takes the whole edit back.
//! Gate map: covers ui::egui_app::tool_library_dialog, ui::state_tool_use.
//! Provenance: our own tests over our own records; no HSMWorks material
//! involved.

use camcraft_app::{model, tool_assembly, tool_body, tool_cutter, tool_numbers, tool_numbers_on};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

use super::super::tool_library_components as parts;
use super::super::tool_library_editor::{H, click_window_button, draft, library_window};
use super::*;
use crate::egui_app::tool_library_dialog::{frame, stack, tool_card, tool_editor};
use crate::state::CommandKind;

const PLAIN: &str = "EM-0600-4FL";

/// Two operations on `tool`, the editor open on it, "A copy for one" chosen.
/// Gives the operation of the copy and the other one.
fn chosen(tool: &str, stacks: bool) -> (H, String, String) {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    parts::shop(&mut h, stacks);
    while tool_card::users(&h.state().state, tool).len() < 2 {
        let had = tool_card::users(&h.state().state, tool).len();
        crate::actions::add_operation_with(&mut h.state_mut().state, 1, tool);
        h.run_steps(4);
        assert!(tool_card::users(&h.state().state, tool).len() > had, "{}", h.state().state.status);
    }
    h.state_mut().state.open_tool_in_library(tool);
    h.run_steps(4);
    library_window(&h).query_all_by_label(tool_editor::COPY).next().expect("the choice").click();
    h.run_steps(4);
    let goes = h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).and_then(|e| e.copy_for.clone()).expect("an operation");
    let other = tool_card::users(&h.state().state, tool).into_iter().find(|n| *n != goes).expect("the second one");
    (h, goes, other)
}

/// Each record of a tool that an operation can notice.
fn records(h: &H, name: &str) -> String {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, name).unwrap_or_else(|| panic!("the document has {name}"));
    format!(
        "{:?} {:?} {:?} {:?} {:?} {:?}",
        model::tool_of(w, &e),
        tool_body::body_of(w, &e).map(|b| (b.source.clone(), b.profile().map(|p| (p.bottom(), p.top())))),
        tool_cutter::cutter_of(w, &e).map(|c| c.points().to_vec()),
        tool_assembly::assembly_of(w, &e),
        model::tool_number_of(w, &e),
        tool_numbers_on::stated(w, &e)
    )
}

fn op(h: &H, name: &str) -> camcraft_app::schema::Operation {
    let w = &h.state().state.world;
    model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("the operation")
}

/// Do `edit`: only `goes` gets another tool, in one undo step.
fn only_the_copy_changes(tool: &str, stacks: bool, what: &str, edit: impl FnOnce(&mut H)) {
    let (mut h, goes, other) = chosen(tool, stacks);
    let (was, others) = (records(&h, tool), op(&h, &other));
    let (names, done) = (h.state().state.tool_names(), h.state().state.history.done_len());
    edit(&mut h);
    h.run_steps(6);
    let status = h.state().state.status.to_string();
    assert_eq!(records(&h, tool), was, "{what}: the shared tool is as it was: {status}");
    assert_eq!(op(&h, &other), others, "{what}: so is the other operation");
    let copy = op(&h, &goes).tool;
    assert!(copy != tool && !names.contains(&copy), "{what}: {goes} uses a copy: {status}");
    assert_ne!(records(&h, &copy), was, "{what}: the copy has the edit");
    assert_eq!(h.state().state.history.done_len(), done + 1, "{what}: one undo step");
    crate::actions::undo(&mut h.state_mut().state);
    h.run_steps(3);
    assert_eq!((records(&h, tool), op(&h, &goes).tool, h.state().state.tool_names()), (was, tool.to_owned(), names), "{what}: one undo takes it back");
}

fn press(h: &mut H, label: &str) {
    h.get_by_role_and_label(Role::Button, label).scroll_to_me();
    h.run_steps(8);
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(4);
}

#[test]
fn a_swap_in_the_stack_goes_to_the_copy() {
    only_the_copy_changes(parts::A, true, "swap", |h| {
        press(h, &stack::swap_label("fly-25"));
        h.get_by_role_and_label(Role::Button, "fly-32 in BT40 CYL 20 CSW").click();
    });
}

#[test]
fn a_detached_stack_is_the_copys() {
    only_the_copy_changes(parts::A, true, "detach", |h| press(h, stack::DETACH));
}

/// The number that waits in the editor goes along: nothing typed is lost.
#[test]
fn a_swap_takes_the_other_drafts_along() {
    only_the_copy_changes(parts::A, true, "swap with a draft", |h| {
        draft(h).vendor = "Acme".to_owned();
        h.run_steps(2);
        press(h, &stack::swap_label("fly-25"));
        h.get_by_role_and_label(Role::Button, "fly-32 in BT40 CYL 20 CSW").click();
        h.run_steps(6);
        let copy = h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned).expect("the editor shows the copy");
        let w = &h.state().state.world;
        let vendor = model::find_by_name(w, &copy).and_then(|e| model::tool_of(w, &e)).and_then(|t| t.catalog.vendor);
        assert_eq!(vendor.as_deref(), Some("Acme"));
    });
}

/// "Edit tool shape" of the open tool.
fn shape(h: &mut H) {
    click_window_button(h, "Edit tool shape");
    h.run_steps(4);
    assert!(h.state().state.tool_shape_editor.is_some());
}

fn draw_cutter(h: &mut H) {
    let st = &mut h.state_mut().state;
    st.tool_profile_ui.column = crate::state::ToolColumn::Profile;
    st.tool_cutter_ui.shown = true;
    h.run_steps(3);
    h.state_mut().state.tool_cutter_ui.custom = true;
    h.run_steps(2);
}

#[test]
fn a_drawn_cutter_goes_to_the_copy_and_the_window_follows_it() {
    only_the_copy_changes(PLAIN, false, "cutter", |h| {
        shape(h);
        draw_cutter(h);
        press(h, "Apply cutter");
        let copy = h.state().state.tool_library.as_ref().and_then(|v| v.open_tool()).map(str::to_owned);
        assert_eq!(h.state().state.tool_shape_editor, copy, "the window edits the copy from now on");
    });
}

#[test]
fn a_drawn_holder_goes_to_the_copy() {
    only_the_copy_changes(PLAIN, false, "profile", |h| {
        shape(h);
        h.state_mut().state.tool_profile_ui.column = crate::state::ToolColumn::Profile;
        h.run_steps(3);
        h.state_mut().state.tool_profile_ui.custom = true;
        h.run_steps(2);
        press(h, "Apply profile");
    });
}

#[test]
fn a_cleared_body_is_the_copys() {
    only_the_copy_changes(parts::A, true, "clear body", |h| {
        shape(h);
        h.state_mut().state.tool_profile_ui.column = crate::state::ToolColumn::Body;
        h.run_steps(3);
        press(h, "Clear body");
    });
}

/// The library closes and the shape window stays: the choice stays with it.
#[test]
fn the_choice_holds_when_the_library_is_closed() {
    only_the_copy_changes(PLAIN, false, "cutter, library closed", |h| {
        shape(h);
        draw_cutter(h);
        h.state_mut().state.close_tool_library();
        h.run_steps(3);
        assert!(h.query_all_by_label_contains("a copy for").next().is_some(), "the window says where the edit goes");
        press(h, "Apply cutter");
        assert!(h.state().state.tool_library.is_none(), "it stays closed");
    });
}

/// A choice of before never comes back: the shape window that Properties opens
/// says that it changes both operations, and does.
#[test]
fn a_choice_of_before_is_gone() {
    let (mut h, ..) = chosen(PLAIN, false);
    h.state_mut().state.close_tool_library();
    h.run_steps(3);
    let names = h.state().state.tool_names();
    crate::actions::open_tool_shape_editor(&mut h.state_mut().state, PLAIN);
    h.run_steps(3);
    assert!(h.query_all_by_label_contains("changes 2 operations").next().is_some(), "the window says it");
    draw_cutter(&mut h);
    press(&mut h, "Apply cutter");
    assert_eq!(h.state().state.tool_names(), names, "no copy");
}

/// A part of the stack is one record for every tool that has it: no copy of
/// the tool keeps its edit apart.
#[test]
fn a_shared_part_is_not_edited_while_a_copy_is_chosen() {
    let (h, ..) = chosen(parts::A, true);
    let edit = h.query_all_by_role_and_label(Role::Button, "Edit fly-25").next().expect("the row's button");
    assert!(edit.accesskit_node().is_disabled());
}

/// F2: 0 clears the number on a machine. The copy has none there, so there is
/// nothing to clear, and the copy is made.
#[test]
fn a_cleared_machine_number_makes_the_copy() {
    let (mut h, goes, _) = chosen(PLAIN, false);
    let on = |n: Option<u32>| vec![(String::new(), n)];
    h.state_mut().state.pending.push_back(CommandKind::SetToolNumbers { name: PLAIN.into(), own: None, on: on(Some(777)) });
    h.run_steps(4);
    let stated = |h: &H, name: &str| {
        let w = &h.state().state.world;
        model::find_by_name(w, name).map(|e| tool_numbers_on::stated(w, &e)).expect("a tool")
    };
    assert_eq!(stated(&h, PLAIN), [(String::new(), 777)], "{}", h.state().state.status);
    for steps in [
        vec![CommandKind::SetToolNumbers { name: PLAIN.into(), own: None, on: on(None) }],
        // The number that the copy gets anyway is no reason to refuse it.
        vec![CommandKind::SetToolNumber { name: PLAIN.into(), number: Some(tool_numbers::next_free_for(&h.state().state.world, "any", camcraft_app::tools::ToolKind::EndMill).expect("a free number")) }],
    ] {
        h.state_mut().state.pending.push_back(CommandKind::CopyToolFor { tool: PLAIN.into(), op: goes.clone(), steps });
        h.run_steps(4);
        let copy = op(&h, &goes).tool;
        assert_ne!(copy, PLAIN, "{}", h.state().state.status);
        assert!(stated(&h, &copy).is_empty());
        assert_eq!(stated(&h, PLAIN), [(String::new(), 777)], "the shared tool keeps its number");
        crate::actions::undo(&mut h.state_mut().state);
        h.run_steps(3);
    }
}

/// F3: a row of the operation page that edits the tool says how many
/// operations it changes, in the page and not only on hover.
#[test]
fn a_shared_tool_row_says_how_many_operations_it_changes() {
    let page = |h: &mut H| {
        crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
        h.run_steps(4);
        for group in ["Tool group", "Cutting data"] {
            if h.query_all_by_label("Flutes").next().is_none() {
                let folded = h.query_all_by_label(group).next().map(|g| g.click()).is_some();
                h.run_steps(if folded { 4 } else { 1 });
            }
        }
        assert!(h.query_all_by_label("Flutes").next().is_some(), "the row is there");
        h.query_all_by_label_contains("changes 2 operations").count()
    };
    let mut h = shell_harness();
    h.run_steps(2);
    assert_eq!(page(&mut h), 0, "one operation: nothing to say");
    crate::actions::add_operation_with(&mut h.state_mut().state, 1, PLAIN);
    h.run_steps(4);
    assert!(page(&mut h) >= 2, "Tool material and Flutes each say it");
}

#[test]
fn apply_still_goes_to_the_copy() {
    only_the_copy_changes(PLAIN, false, "apply", |h| {
        draft(h).vendor = "Acme".to_owned();
        h.run_steps(2);
        click_window_button(h, frame::APPLY);
    });
}

/// Two operations of one kind differ in their number only: the choice shows
/// each name whole.
#[test]
fn the_operation_of_the_copy_is_named_in_full() {
    let (h, goes, _) = chosen(parts::A, false);
    let cut: Vec<_> = super::super::tool_shape_size::texts(&h).into_iter().filter(|(t, .., elided)| *t == goes && *elided).collect();
    let field = library_window(&h).get_by_role_and_label(Role::ComboBox, tool_editor::COPY_FOR).rect();
    let words = super::super::tool_shape_size::texts(&h).into_iter().find(|(t, r, ..)| *t == goes && field.expand(2.0).contains(r.center())).expect("its name in the field");
    assert!(cut.is_empty() && field.contains_rect(words.1), "{goes} is whole: {:?} in {field:?}", words.1);
}
