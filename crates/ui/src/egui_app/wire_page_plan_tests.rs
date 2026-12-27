//! The wire passes as one plan table - the rows in cut
//! order, "Add skim" with its proposed condition, each skim's menu,
//! the result line, the stop row only with tabs, and "Add skim" off on an
//! Agie post with the reason. Each edit waits for Apply, which is one undo
//! step.
//! Gate map: covers ui::egui_app::wire_page (plan).
//! Provenance: our own UI contract over the synthetic wire fixture.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::operation::{WireContourOp, WireSkim, WireTabs};
use camcraft_app::units::Unit;

use crate::egui_app::test_harness::Harness;
use crate::state::State;

use super::plan::{self, ADD, AGIE_OFF, Cond, Cut, ROW_MENU};
use super::tests::{agie_post, draft, live, open, press, wire_page};
use super::super::op_tabs::SEC_TABS;

/// The fixture's conditions: a 0.25 mm wire, gaps 0.04, 0.02 and 0.01.
fn conds() -> Vec<Cond> {
    let c = |id: &str, gap: f64, role: &str| Cond { id: id.into(), gap: Some(gap), wire: Some(0.25), role: role.into() };
    vec![c("C110", 0.04, "rough"), c("S21", 0.02, "skim"), c("S31", 0.01, "finish"), Cond { wire: Some(0.2), ..c("W20", 0.02, "skim") }]
}

fn op(skims: &[(&str, bool)], tabs: bool) -> WireContourOp {
    let camcraft_app::operation::OpParams::WireContour(mut w) = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::WireContour.ordinal()) else {
        panic!("the seed of a Wire Contour is one");
    };
    w.condition = "C110".into();
    w.skims = skims.iter().map(|(c, r)| WireSkim { condition: (*c).into(), reverse: *r }).collect();
    w.tabs = tabs.then(|| WireTabs { cutoff_condition: "C110".into(), ..WireTabs::default() });
    w
}

/// Click `item` of the row menu `menu` (the item stands over the button).
fn menu(h: &mut Harness<'static, State>, menu: &str, item: &str) {
    h.get_by_label(menu).scroll_to_me();
    h.run_steps(2);
    h.get_by_label(menu).click();
    h.run_steps(2);
    h.query_all_by_label(item).max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap_or_else(|| panic!("no {item:?}")).click();
    h.run_steps(3);
}

fn top(h: &Harness<'static, State>, label: &str) -> f32 {
    h.get_by_label(label).rect().top()
}

#[test]
fn pass_plan_rows_main_stop_skims_in_cut_order() {
    let w = op(&[("S21", true), ("S31", false)], true);
    assert_eq!(plan::cuts(&w), [Cut::Main, Cut::Stop, Cut::Skim(0), Cut::Skim(1)]);
    let names: Vec<String> = plan::cuts(&w).into_iter().map(|c| plan::cut_name(&w, c)).collect();
    assert_eq!(names, ["Main cut", "Stop \u{b7} cut off tab", "Skim 1 \u{b7} reverse", "Skim 2"]);
    // On the page: the rows stand in that order.
    let mut h = wire_page();
    press(&mut h, ADD);
    press(&mut h, ADD);
    menu(&mut h, &format!("Skim 1 {ROW_MENU}"), "Reverse");
    let mut last = f32::NEG_INFINITY;
    for row in ["Main cut", "Skim 1 \u{b7} reverse", "Skim 2"] {
        let y = top(&h, row);
        assert!(y > last, "{row} stands under the row before it");
        last = y;
    }
    for head in ["Cut", "Condition", "Offset"] {
        assert!(h.query_by_label(head).is_some(), "the table has the {head} column");
    }
}

#[test]
fn add_skim_proposes_a_condition_and_apply_undoes() {
    // The next skim or finish condition whose offset is not larger.
    let (c, wire) = (conds(), Some(0.25));
    assert_eq!(plan::propose(&c, wire, &op(&[], false)), "S21");
    assert_eq!(plan::propose(&c, wire, &op(&[("S21", false)], false)), "S31");
    assert_eq!(plan::propose(&c, wire, &op(&[("S21", false), ("S31", false)], false)), "", "none fits after the finish");
    assert_eq!(plan::propose(&c, None, &op(&[("missing", false)], false)), "", "an unknown last condition proposes none");
    let mut h = wire_page();
    press(&mut h, ADD);
    press(&mut h, ADD);
    let ids: Vec<&str> = draft(&h).skims.iter().map(|s| s.condition.as_str()).collect();
    assert_eq!(ids, ["S21", "S31"]);
    assert!(live(&h).skims.is_empty(), "edits wait for Apply");
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    assert_eq!(live(&h).skims, draft(&h).skims, "{}", h.state().status);
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(live(&h).skims.is_empty(), "one undo restores the plan");
}

#[test]
fn row_menu_reverse_move_remove_apply_undo() {
    let mut skims = op(&[("S21", false), ("S31", false), ("S31", false)], false).skims;
    plan::apply(&mut skims, plan::Act::Up(0));
    plan::apply(&mut skims, plan::Act::Down(2));
    plan::apply(&mut skims, plan::Act::Remove(9));
    assert_eq!(skims.len(), 3, "an action past the ends changes nothing");
    let mut h = wire_page();
    press(&mut h, ADD);
    press(&mut h, ADD);
    menu(&mut h, &format!("Skim 1 {ROW_MENU}"), "Reverse");
    assert!(draft(&h).skims[0].reverse);
    menu(&mut h, &format!("Skim 2 {ROW_MENU}"), "Move up");
    assert_eq!(draft(&h).skims[0].condition, "S31");
    menu(&mut h, &format!("Skim 1 {ROW_MENU}"), "Move down");
    assert_eq!(draft(&h).skims[0].condition, "S21");
    menu(&mut h, &format!("Skim 2 {ROW_MENU}"), "Remove");
    assert_eq!(draft(&h).skims.len(), 1);
    assert!(h.query_by_label(&format!("Main cut {ROW_MENU}")).is_none(), "the main cut has no menu");
    press(&mut h, "Apply");
    h.state_mut().drain_actions();
    assert_eq!(live(&h).skims, [WireSkim { condition: "S21".into(), reverse: true }], "{}", h.state().status);
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    assert!(live(&h).skims.is_empty(), "one undo restores the plan");
}

#[test]
fn result_line_names_the_last_offset() {
    let (c, wire, u) = (conds(), Some(0.25), Unit::Millimeters);
    assert_eq!(plan::result_line(&c, wire, &op(&[("S21", true), ("S31", false)], true), u), "= 4 cuts \u{b7} last offset = wire radius 0.125 + gap 0.010");
    assert_eq!(plan::result_line(&c, wire, &op(&[], false), u), "= 1 cut \u{b7} last offset = wire radius 0.125 + gap 0.040");
    assert_eq!(plan::result_line(&c, wire, &op(&[("nope", false)], false), u), "= 2 cuts \u{b7} last offset not stated");
    let mut h = wire_page();
    press(&mut h, ADD);
    assert!(h.query_by_label("= 2 cuts \u{b7} last offset = wire radius 0.125 + gap 0.020").is_some(), "the page shows the result line");
    assert!(h.query_by_label("0.145").is_some(), "the skim's offset: wire radius + gap");
}

#[test]
fn stop_row_shows_only_with_tabs() {
    let stop = "Stop \u{b7} cut off tab";
    let mut h = wire_page();
    assert!(h.query_by_label(stop).is_none(), "no tabs: no stop");
    open(&mut h, SEC_TABS);
    press(&mut h, "Hold with tabs");
    assert!(h.query_by_label(stop).is_some(), "tabs: the stop row cuts them off");
    assert!(h.query_by_role_and_label(Role::ComboBox, "Tab cut-off condition").is_some(), "the stop row states the cut-off condition");
    assert!(h.query_by_label(&format!("{stop} {ROW_MENU}")).is_none(), "the stop has no menu");
    // A die takes both; another side takes tabs or skims.
    assert!(!h.get_by_label(ADD).accesskit_node().is_disabled(), "a die is skimmed after its tab cut-off");
    let camcraft_app::operation::OpParams::WireContour(w) = &mut h.state_mut().op_ui.params else { panic!("a wire draft") };
    w.side = camcraft_app::operation::WireSide::Punch;
    h.run_steps(3);
    assert!(h.get_by_label(ADD).accesskit_node().is_disabled(), "no skim on a tabbed punch");
}

#[test]
fn agie_post_turns_add_skim_off_with_the_reason() {
    let mut h = wire_page();
    assert!(!h.get_by_label(ADD).accesskit_node().is_disabled(), "another wire post adds skims");
    agie_post(&mut h);
    assert!(h.get_by_label(ADD).accesskit_node().is_disabled(), "the Agie control runs its own trims");
    assert!(h.query_by_label_contains(AGIE_OFF).is_some(), "the page says why");
}
