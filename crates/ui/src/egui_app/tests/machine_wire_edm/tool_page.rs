//! Flow slice 52g: the tool page of an EDM wire asks only what a wire has
//! (its name, its diameter, its material): no flute length, no centre
//! cutting, no shank and no holder with its clamping range.
//! Gate map: covers ui::egui_app::tool_library_dialog (tool_tab, tool_editor).
//! Provenance: our own tests; no vendor material.

use egui_kittest::kittest::Queryable;

use super::super::tool_library_editor::{library_window, open_in_window, show_section};
use super::*;

#[test]
fn a_wire_tool_page_asks_only_what_a_wire_has() {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 2400.0)).build_ui_state(frame, ShellUi::seeded());
    h.run_steps(2);
    h.state_mut().state.pending.push_back(CommandKind::AddTool { name: "EDM-W025".into(), tool: camcraft_app::wire_tools::wire_tool(0.25) });
    h.run_steps(2);
    open_in_window(&mut h, "EDM-W025");
    show_section(&mut h, crate::state::ToolSection::Geometry);
    let win = library_window(&h);
    assert!(win.query_by_label("Wire diameter").is_some(), "a wire has its diameter");
    for gone in ["Flute length", "Centre cutting", "Shank diameter", "Shank outside the holder"] {
        assert!(win.query_by_label(gone).is_none(), "{gone} has no meaning for a wire");
    }
    assert!(win.query_by_label_contains("clamping range").is_none(), "no holder check for a wire");
}
