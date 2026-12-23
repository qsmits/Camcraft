//! Flow slice 52: the Wire Contour's page through the real shell at the
//! owner's screen size (1366 x 768): the groups of the wire set stack in
//! that order above Generate, and the Geometry group holds the side over
//! the start hole.
//! Gate map: covers ui::egui_app::op_page (plan_b, table_kinds_wire),
//! ui::egui_app::wire_page.
//! Provenance: our own layout tests over our own shell; no vendor material.

use super::super::layout::leaf_rect;
use super::*;
use crate::egui_app::op_page;

const KIND: camcraft_app::operation::OpType = camcraft_app::operation::OpType::WireContour;

/// The shell at 1366 x 768 with a wire machine, a wire and a new Wire
/// Contour open on the Properties card.
fn wire_window() -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).with_pixels_per_point(1.0).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(3);
    mount(&mut h, wire_machine());
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: "EDM-W025".into(), tool: camcraft_app::wire_tools::wire_tool(0.25) });
    h.run_steps(2);
    let kind = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Wire Contour").expect("the kind exists");
    crate::actions::add_operation(&mut h.state_mut().state, kind);
    h.run_steps(3);
    h
}

/// The rectangle of the text `label` on the Properties card.
fn rect_of(h: &Harness<'static, ShellUi>, label: &str) -> egui::Rect {
    let card = leaf_rect(&h.state().dock, &Tab::Properties).expect("Properties is laid out");
    h.query_all_by_label(label).map(|n| n.rect()).find(|r| card.contains_rect(*r)).unwrap_or_else(|| panic!("no {label:?} on the Properties card"))
}

/// #1953 page law for the wire page (refit for flow slice 52): every group
/// header of the wire set, in its order, above Generate; Geometry shows
/// the side over the start hole.
#[test]
fn layout_page_wire() {
    let mut h = wire_window();
    let tab = h.state().state.op_tab;
    h.state_mut().state.op_groups.fold_all(KIND, tab);
    h.run_steps(2);
    let ids: Vec<_> = op_page::names_of(KIND).into_iter().map(|(_, g)| g).collect();
    assert_eq!(ids, op_page::table::WIRE, "the page draws the wire set");
    let generate = rect_of(&h, "Generate");
    let mut last = f32::NEG_INFINITY;
    for group in ids {
        let r = rect_of(&h, group.name());
        assert!(r.top() > last, "{} stacks under the group before it", group.name());
        assert!(r.bottom() <= generate.top() + 0.5, "{} sits above Generate", group.name());
        last = r.top();
    }
    h.state_mut().state.op_groups.set_open(KIND, crate::egui_app::op_tabs::SEC_GEO, true);
    h.run_steps(3);
    let side = rect_of(&h, "Side");
    let start = rect_of(&h, "Start");
    assert!(start.top() > side.top(), "the start hole stands under the side: {start:?} / {side:?}");
    assert!(start.bottom() <= generate.top() + 0.5, "the start hole is above the action band");
}
