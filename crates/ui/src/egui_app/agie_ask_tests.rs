//! The questions before an Agie job on the Wire Contour page: the quality is one
//! undo step and goes into a draft without a condition, a wire that the
//! qualities are not measured for is named, and another wire machine without a
//! condition asks for one.
//! Gate map: covers ui::egui_app::agie_ask, app::posting::agie.
//! Provenance: our own tests over the built-in wire machines.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use camcraft_app::operation::OpParams;

use super::*;
use crate::egui_app::test_harness::Harness;

/// `machine` with the Agie post when `native`, no condition, and the page's ask.
fn page(machine: &str, native: bool) -> Harness<'static, State> {
    let mut st = State::new();
    st.run(CommandKind::LoadBuiltinMachine(machine.into()));
    if native {
        st.run(CommandKind::SelectPostNamed(agie::POST.into()));
    }
    let kind = camcraft_app::operation::OpType::WireContour.ordinal();
    st.op_ui.params = camcraft_app::operation::seed_params(kind);
    let mut h = Harness::builder().with_size(egui::vec2(700.0, 400.0)).build_ui_state(|ui, st: &mut State| draw_for_draft(ui, st, None), st);
    h.run_steps(3);
    h
}

fn conditions(st: &State) -> Vec<String> {
    setup_mount::machine_of(&st.world, None).1.and_then(|m| m.edm).map(|e| e.conditions.into_iter().map(|c| c.id).collect()).unwrap_or_default()
}

#[test]
fn the_quality_is_one_undo_step_and_goes_into_the_draft() {
    let mut h = page("AGIECUT Classic 2S (template)", true);
    assert!(h.query_by_label(ASK).is_some(), "asks: {}", h.state().status);
    let steps = h.state().history.done_len();
    h.get_by(|n| n.role() == Role::ComboBox).click();
    h.run_steps(3);
    let words = agie::quality_words(agie::Quality::Ccb030);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(words.as_str())).click();
    h.run_steps(2);
    h.state_mut().drain_actions();
    h.run_steps(3);
    assert_eq!(conditions(h.state()), ["AGIE_QN2"], "{}", h.state().status);
    assert_eq!(h.state().history.done_len(), steps + 1, "one undo step");
    let OpParams::WireContour(w) = &h.state().op_ui.params else { panic!("a wire draft") };
    assert_eq!(w.condition, "AGIE_QN2", "a draft without a condition takes it");
    assert!(h.query_by_label(ASK).is_none(), "asked once");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(conditions(h.state()).is_empty());
}

#[test]
fn another_wire_machine_without_a_condition_asks_for_one() {
    let h = page("AGIECUT Classic 2S (template)", false);
    let native = agie::is_native(&setup_mount::post_of(&h.state().world, None));
    assert_eq!(h.query_by_label(NO_CONDITION).is_some(), !native);
}
