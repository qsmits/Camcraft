//! Structural pins for the hole pages' Break-through row (#2162 review).
//! The shipping shell stages the edit, Apply writes one command, and undo
//! restores the default. No pixels or test-local widget substitutes.

use super::*;
use camcraft_app::operation::OpType;
use egui::accesskit::Role;

/// Card grammar C4 (no Default box): the row's field shows the default
/// dimmed, "Default · <figure>"; a click takes it to edit.
fn default_value<'a>(h: &'a Harness<'static, ShellUi>) -> Option<egui_kittest::Node<'a>> {
    h.query_all_by(|n| n.label().is_some_and(|l| l.starts_with("Default: "))).next()
}

fn heights(ty: OpType) -> Harness<'static, ShellUi> {
    let mut h = shell_harness();
    rack(&mut h.state_mut().state, &["DR-0400", "TM-0600-P125"]);
    crate::actions::add_operation(&mut h.state_mut().state, ty.ordinal());
    h.run_steps(2);
    assert_eq!(h.state().state.op_ui.params.kind(), ty);
    // Flow slice 15: the hole kinds are on the group page; Heights alone.
    let st = &mut h.state_mut().state;
    st.op_tab = crate::egui_app::op_tabs::SEC_HEIGHTS;
    st.op_groups.show_only(ty, st.op_tab);
    h.run_steps(2);
    h
}

fn run(params: &OpParams) -> Option<f64> {
    match params {
        OpParams::Drill { break_through, .. }
        | OpParams::Bore { break_through, .. }
        | OpParams::Thread { break_through, .. } => *break_through,
        _ => panic!("expected a hole operation"),
    }
}

fn live(h: &Harness<'static, ShellUi>) -> Option<f64> {
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, &st.op_ui.name).expect("the operation exists");
    run(&model::operation_of(&st.world, &e)
        .expect("operation parameters")
        .params)
}

fn assert_default(h: &Harness<'static, ShellUi>, text: &str) {
    let row = h.get_by_label("Break-through");
    let name = format!("Default: {text}");
    let shown = h.get_by_label(&name);
    assert!(
        !shown.accesskit_node().is_disabled(),
        "the default can be overridden"
    );
    assert!(
        (shown.rect().center().y - row.rect().center().y).abs() < 3.0,
        "the default stands on this row"
    );
    assert_eq!(run(&h.state().state.op_ui.params), None);
}

#[test]
fn drill_and_bore_break_through_rows_show_the_default_and_edit_control() {
    let _g = snapshot_guard();
    for ty in [OpType::Drill, OpType::Bore] {
        let mut h = heights(ty);
        assert_default(&h, "1.000 mm");
        default_value(&h).expect("the default on the row").scroll_to_me();
        h.run();
        default_value(&h).expect("the default on the row").click();
        h.run_steps(2);
        assert_eq!(run(&h.state().state.op_ui.params), Some(1.0));
        let y = h.get_by_label("Break-through").rect().center().y;
        assert!(h.query_all_by_role(Role::SpinButton).any(|n|
            (n.rect().center().y - y).abs() < 3.0 && !n.accesskit_node().is_disabled()
        ), "{ty:?} exposes an editable length on the Break-through row");
    }
}

#[test]
fn thread_break_through_is_one_pitch_for_internal_and_absent_for_external() {
    let _g = snapshot_guard();
    let mut h = heights(OpType::Thread);
    assert_default(&h, "one pitch");
    default_value(&h).expect("the default on the row").scroll_to_me();
    h.run();
    default_value(&h).expect("the default on the row").click();
    h.run_steps(2);
    let y = h.get_by_label("Break-through").rect().center().y;
    assert!(
        h.query_all_by_role(Role::SpinButton)
            .any(|n| (n.rect().center().y - y).abs() < 3.0 && !n.accesskit_node().is_disabled()),
        "an internal thread exposes an editable Break-through length"
    );
    if let OpParams::Thread { external, .. } = &mut h.state_mut().state.op_ui.params {
        *external = true;
    }
    h.run_steps(2);
    assert!(
        h.query_by_label("Break-through").is_none(),
        "an external thread has no through-hole exit"
    );
    assert!(
        default_value(&h)
            .is_none()
    );
}

#[test]
fn break_through_edits_apply_through_command_history_and_undo() {
    let _g = snapshot_guard();
    for ty in [OpType::Drill, OpType::Bore, OpType::Thread] {
        let mut h = heights(ty);
        assert_eq!(live(&h), None);
        default_value(&h).expect("the default on the row").scroll_to_me();
        h.run();
        default_value(&h).expect("the default on the row").click();
        h.run_steps(2);
        assert_eq!(run(&h.state().state.op_ui.params), Some(1.0));
        let row_y = h.get_by_label("Break-through").rect().center().y;
        h.query_all_by_role(Role::SpinButton)
            .find(|n| (n.rect().center().y - row_y).abs() < 3.0)
            .expect("the Break-through length control")
            .click();
        h.run();
        h.query_all_by_role(Role::SpinButton)
            .find(|n| (n.rect().center().y - row_y).abs() < 3.0)
            .expect("the focused Break-through length control")
            .type_text("2.5");
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert_eq!(run(&h.state().state.op_ui.params), Some(2.5));
        assert_eq!(live(&h), None, "a staged edit must not write the document");
        h.get_by_label("Apply").scroll_to_me();
        h.run();
        h.get_by_label("Apply").click();
        h.run_steps(2);
        assert_eq!(live(&h), Some(2.5), "Apply writes the Break-through value");
        let st = &mut h.state_mut().state;
        assert!(
            st.history.undo(&st.world),
            "Apply must add an undoable command"
        );
        assert_eq!(live(&h), None, "one undo restores the default");
    }
}
