//! Flow v2 slice 40: the operation page names the cutting data row that
//! matches the stock material, says if the feed and the speed are its values,
//! and "Change ›" opens that table of the tool.
//! Gate map: covers ui::egui_app::cutting_record and ui::egui_app::feeds_page.
//! Provenance: our own tests over our own tool table; no HSMWorks material
//! involved.

use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial};
use camcraft_app::units::Unit;
use egui::accesskit::Role;

use super::*;
use crate::egui_app::cutting_record::{NO_RECORD, RECORD, record_words, value_words};
use crate::state::ToolSection;

const TOOL: &str = "EM-0600-4FL";

fn table() -> Tool {
    let mut t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).expect("shipped").1;
    t.cutting = vec![CuttingRow::plain(None, 10_000.0, 1000.0), CuttingRow::plain(Some(WorkMaterial::Brass), 8000.0, 1200.0)];
    (t.rpm, t.feed) = (10_000.0, 1000.0);
    t
}

#[test]
fn the_words_name_the_row_and_why_it_is_not_the_stocks() {
    let t = table();
    assert_eq!(record_words(&t, Some(WorkMaterial::Brass)), WorkMaterial::Brass.label());
    let other = record_words(&t, Some(WorkMaterial::MildSteel));
    assert!(other.starts_with("Unknown") && other.contains(WorkMaterial::MildSteel.label()), "{other}");
    let bare = Tool { cutting: Vec::new(), rpm: 0.0, feed: 0.0, ..table() };
    let words = record_words(&bare, None);
    assert!(words == NO_RECORD || words == "Unknown", "{words}");
}

/// A value is the record's only when it is the same number.
#[test]
fn each_value_says_if_it_is_the_records() {
    let h = shell_harness();
    let w = &h.state().state.world;
    let mut op = model::find_by_name(w, "Contour1").and_then(|e| model::operation_of(w, &e)).expect("the seeded contour");
    let t = table();
    let brass = Some(WorkMaterial::Brass);
    *camcraft_app::cutting::feed_mut(&mut op.params).expect("a contour has a feed") = 1200.0;
    op.spindle_rpm = Some(8000.0);
    let line = value_words(&op, &t, brass, Unit::Millimeters, None).expect("words");
    assert_eq!(line.matches("value from").count(), 2, "{line}");
    op.spindle_rpm = Some(10_000.0);
    let line = value_words(&op, &t, brass, Unit::Millimeters, None).expect("words");
    assert!(line.contains("Speed: 10000 rpm") && line.contains("has 8000") && line.contains("Feed: value from"), "{line}");
    // #8143: without a speed of its own the operation posts the row's.
    op.spindle_rpm = None;
    assert_eq!(camcraft_app::cutting_rows::row_in(&t, brass).map(|r| r.rpm), Some(8000.0));
    let line = value_words(&op, &t, brass, Unit::Millimeters, None).expect("words");
    assert_eq!(line.matches("value from").count(), 2, "{line}");
}

#[test]
fn change_opens_the_cutting_data_of_the_tool() {
    let mut h = shell_harness();
    crate::actions::target(&mut h.state_mut().state, UiTarget::Operation("Contour1".into()));
    h.run_steps(3);
    if h.query_all_by_label(RECORD).next().is_none() {
        h.get_by_label("Tool group").click();
        h.run_steps(3);
    }
    assert!(h.query_all_by_label(RECORD).next().is_some(), "the page names the record");
    // Shop words (coordinator, 23 Dec): "<material> (this tool)" or the
    // tool's general values; the comparison of the numbers is the hover.
    assert!(["(this tool)", NO_RECORD].iter().any(|w| h.query_all_by_label_contains(w).next().is_some()), "and where the values come from");
    let done = h.state().state.history.done_len();
    let button = h.get_by_role_and_label(Role::Link, "Change \u{203a}");
    button.scroll_to_me();
    h.run_steps(6);
    h.get_by_role_and_label(Role::Link, "Change \u{203a}").click();
    h.run_steps(3);
    let e = h.state().state.tool_library.as_ref().and_then(|v| v.editor.as_ref()).expect("the editor");
    assert!(e.draft.name == TOOL && e.face.is_open(ToolSection::Cutting));
    assert_eq!(h.state().state.history.done_len(), done, "a look is no command");
}
