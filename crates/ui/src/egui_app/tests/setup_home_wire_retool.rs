//! Flow slice 51c (Q2): the Wire row of a wire setup is a dropdown of the
//! wires that fit; a choice lists what changes before it does, Apply
//! re-tools every Wire Contour in one undo step, and a wire that a
//! contour's condition does not burn with is refused by the contour's name.
//! Gate map: covers ui::egui_app::setup_home (wire_rows), ui::setup_wire_edit,
//! app::commands::setup_wire.
//! Provenance: our own tests over a built-in wire machine; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use camcraft_app::model;
use camcraft_app::operation::OpParams;

use super::setup_home_wire::{H, add_wire_contour, ctx, has, home_again, wire_home};
use super::*;
use crate::egui_app::setup_home::wire_rows;

fn choose_wire(h: &mut H, shown: &str, wire: &str) {
    if let Some(n) = h.query_all_by_label("Tools group").next() {
        n.scroll_to_me();
    }
    h.run_steps(2);
    // On the joined line the Stock group above is taller: the dropdown
    // itself comes into view before the click.
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(shown)).scroll_to_me();
    h.run_steps(2);
    h.get_by(|n| n.role() == Role::ComboBox && n.value().as_deref() == Some(shown)).click();
    h.run_steps(2);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(wire)).click();
    h.run_steps(3);
}

fn tools_of(h: &H) -> Vec<String> {
    let w = &h.state().state.world;
    camcraft_app::setup::operation_order(w)
        .into_iter()
        .filter_map(|(_, e)| model::operation_of(w, &e))
        .filter(|o| matches!(o.params, OpParams::WireContour(_)))
        .map(|o| o.tool)
        .collect()
}

/// Q2: the Wire row is a dropdown of the wires that fit; a choice lists
/// what changes before it does, Apply re-tools every Wire Contour in one
/// undo step, and a wire that a contour's condition does not burn with is
/// refused by the contour's name.
#[test]
fn the_wire_row_retools_every_contour_in_one_undo_step() {
    let mut h = wire_home(Vec2::new(1366.0, 1400.0));
    let first = add_wire_contour(&mut h);
    let second = add_wire_contour(&mut h);
    {
        let st = &mut h.state_mut().state;
        let mut coated = camcraft_app::wire_tools::wire_tool(0.25);
        coated.material_group = "zinc coated".into();
        st.pending.push_back(CommandKind::AddTool { name: "EDM-W025Z".into(), tool: coated });
        st.pending.push_back(CommandKind::AddTool { name: "EDM-W030".into(), tool: camcraft_app::wire_tools::wire_tool(0.30) });
        st.drain_actions();
    }
    home_again(&mut h);
    assert_eq!(tools_of(&h), vec!["EDM-W025".to_owned(); 2]);
    choose_wire(&mut h, "EDM-W025", "EDM-W025Z");
    let u = h.state().state.units();
    for op in [&first, &second] {
        let c = camcraft_app::commands::setup_wire::WireChange {
            op: op.clone(),
            from: "EDM-W025".into(),
            to: "EDM-W025Z".into(),
            offset_from: Some(0.165),
            offset_to: Some(0.165),
        };
        let line = wire_rows::change_line(&c, u);
        assert!(has(&h, &line), "the confirm lists {line}");
    }
    assert_eq!(tools_of(&h), vec!["EDM-W025".to_owned(); 2], "nothing changes before Apply");
    let undo_before = h.state().state.history.done_len();
    h.get_by_label(wire_rows::APPLY_WIRE).click();
    h.run_steps(2);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    assert_eq!(tools_of(&h), vec!["EDM-W025Z".to_owned(); 2], "{}", *h.state().state.status);
    assert_eq!(h.state().state.history.done_len(), undo_before + 1, "one undo step");
    let st = &mut h.state_mut().state;
    assert!(st.history.undo(&st.world));
    h.run_steps(3);
    assert_eq!(tools_of(&h), vec!["EDM-W025".to_owned(); 2], "one undo puts both back");
    // A thicker wire than the conditions state is refused by name.
    choose_wire(&mut h, "EDM-W025", "EDM-W030");
    let why = camcraft_app::commands::setup_wire::plan(&h.state().state.world, ctx(&h).as_deref(), "EDM-W030").expect_err("refused");
    assert!(why.contains(&first) && why.contains("C0"), "{why}");
    assert!(has(&h, &format!("EDM-W030 cannot go on: {why}")), "the refusal stands in the group");
    assert!(h.query_by_label(wire_rows::APPLY_WIRE).is_none(), "no Apply for a refused wire");
    h.get_by_label(wire_rows::CANCEL_WIRE).click();
    h.run_steps(3);
    assert_eq!(tools_of(&h), vec!["EDM-W025".to_owned(); 2]);
}
