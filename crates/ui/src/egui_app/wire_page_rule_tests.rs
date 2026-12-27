//! The Tabs group and the side of a Wire Contour: "Hold with tabs" starts from
//! the rule, a typed number says what the rule gives, a stored cut without a
//! count keeps none until the user takes one; the side has short words with
//! their meaning under it; the view draws the planes that the key lists.
//! Gate map: covers ui::egui_app::wire_page, ui::wire_planes, ui::egui_app::heights_key.
//! Provenance: our own UI contract over the synthetic wire fixture.

use egui_kittest::kittest::Queryable;

use camcraft_app::operation::{OpParams, WireTabs};

use super::super::op_tabs::{SEC_GEO, SEC_TABS};
use super::tabs::{TAB_COUNT, TAB_WIDTH};
use super::tests::{draft, open, press, wire_page};
use crate::egui_app::test_harness::Harness;
use crate::state::State;

fn tabs_of(h: &mut Harness<'static, State>) -> &mut WireTabs {
    let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params else { panic!("a wire draft") };
    w.tabs.as_mut().expect("tabs")
}

#[test]
fn hold_with_tabs_starts_from_the_rule_and_a_typed_width_says_what_it_gives() {
    let mut h = wire_page();
    open(&mut h, SEC_TABS);
    press(&mut h, "Hold with tabs");
    for field in [TAB_COUNT, TAB_WIDTH] {
        assert!(h.query_by_label(field).is_some(), "{field}");
    }
    let ruled = draft(&h).tabs.clone().expect("tabs");
    assert_eq!(ruled.count, Some(1));
    assert_eq!(h.query_all_by_label_contains("= from the rule").count(), 2);
    tabs_of(&mut h).width = Some(3.3);
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains("= from the rule").count(), 1);
    press(&mut h, "Take the rule's width");
    assert_eq!(draft(&h).tabs.as_ref().and_then(|t| t.width), ruled.width);
}

/// Opening the group writes nothing: a stored cut without a count or a width
/// has none until the user takes the rule's.
#[test]
fn the_group_writes_no_number_by_itself() {
    let mut h = wire_page();
    let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params else { panic!("a wire draft") };
    w.tabs = Some(WireTabs::default());
    open(&mut h, SEC_TABS);
    h.run_steps(5);
    assert_eq!(draft(&h).tabs, Some(WireTabs::default()));
    press(&mut h, "Take the rule's count");
    press(&mut h, "Take the rule's width");
    let tabs = draft(&h).tabs.clone().expect("tabs");
    assert!(tabs.count == Some(1) && tabs.width.is_some(), "{tabs:?}");
}

#[test]
fn the_side_list_has_short_words_and_the_meaning_under_it() {
    assert_eq!(super::SIDES, ["Die", "Punch", "Left", "Right", "Centre"]);
    let mut h = wire_page();
    open(&mut h, SEC_GEO);
    assert!(h.query_by_label("the wire runs inside the outline").is_some());
}

#[test]
fn the_view_draws_the_wire_planes_of_the_key() {
    let h = wire_page();
    let names: Vec<&str> = crate::interact::height_planes(h.state()).iter().map(|p| p.name).collect();
    assert_eq!(names, ["Upper guide", "Part top", "Part bottom"], "no Clearance on a wire cut");
    let key: Vec<String> = super::super::heights_key::rows(h.state()).into_iter().map(|r| r.name).collect();
    assert_eq!(key, names);
}
