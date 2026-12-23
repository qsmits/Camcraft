//! Flow slice 52d, the owner's wire words: "Hold with tabs" fills its fields
//! from the rule (no "stated" boxes), the source stands under the field, a
//! typed value says so; the side list has short words with the meaning
//! under it; the view's planes are the Planes key's (no Clearance on a wire
//! cut); the footer's words are never cut.
//! Gate map: covers ui::egui_app::wire_page (tabs, side), ui::wire_planes,
//! ui::egui_app::op_page (actions).
//! Provenance: our own UI contract over the synthetic wire fixture.

use egui_kittest::kittest::{NodeT, Queryable};

use camcraft_app::operation::OpParams;

use super::super::op_tabs::{SEC_GEO, SEC_TABS};
use super::tabs::{FROM_RULE, TAB_COUNT, TAB_WIDTH};
use super::tests::{draft, open, press, wire_page};

#[test]
fn hold_with_tabs_fills_the_fields_from_the_rule() {
    let mut h = wire_page();
    open(&mut h, SEC_TABS);
    press(&mut h, "Hold with tabs");
    for gone in ["Tab count stated", "Tab width stated"] {
        assert!(h.query_by_label(gone).is_none(), "{gone} is gone");
    }
    for field in [TAB_COUNT, TAB_WIDTH] {
        assert!(h.query_by_label(field).is_some(), "{field} stands filled in");
    }
    let tabs = draft(&h).tabs.clone().expect("tabs");
    assert_eq!(tabs.count, Some(1));
    assert!(tabs.width.is_some());
    assert_eq!(h.query_all_by_label_contains(FROM_RULE).count(), 2, "both values say they come from the rule");
    assert!(h.query_by_label_contains("thickness").is_some(), "the width's source is the plate");
    // A typed width is the user's own, and says what the rule would give.
    if let OpParams::WireContour(w) = &mut h.state_mut().op_ui.params
        && let Some(t) = w.tabs.as_mut()
    {
        t.width = Some(3.3);
    }
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains(FROM_RULE).count(), 1, "the typed width is no longer the rule's");
    assert!(h.query_by_label_contains("typed \u{b7} the rule gives").is_some());
}

#[test]
fn the_side_list_has_short_words_and_the_meaning_under_it() {
    assert_eq!(super::SIDES, ["Die", "Punch", "Left", "Right", "Centre"]);
    let mut h = wire_page();
    open(&mut h, SEC_GEO);
    assert!(h.query_by_label("the wire runs inside the outline").is_some(), "the die's meaning as a grey line");
}

#[test]
fn the_view_draws_the_wire_planes_of_the_key() {
    let h = wire_page();
    let names: Vec<&str> = crate::interact::height_planes(h.state()).iter().map(|p| p.name).collect();
    assert_eq!(names, ["Upper guide", "Part top", "Part bottom"], "no Clearance on a wire cut");
    let key: Vec<String> = super::super::heights_key::rows(h.state()).into_iter().map(|r| r.name).collect();
    assert_eq!(key, names, "the view and the key say the same planes");
}

#[test]
fn the_footer_words_are_never_cut() {
    let mut h = wire_page();
    open(&mut h, SEC_TABS);
    press(&mut h, "Hold with tabs");
    press(&mut h, "Freed piece captured");
    let line = h.query_all_by_label_contains("not applied").map(|n| n.accesskit_node().label().unwrap_or_default()).next().expect("the footer line");
    assert!(!line.ends_with('\u{2026}'), "the whole line: {line}");
}
