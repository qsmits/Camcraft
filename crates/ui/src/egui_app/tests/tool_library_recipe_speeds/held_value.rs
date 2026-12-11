//! #6137: the Recipes tab says which of the feed and the chip load an
//! rpm edit keeps. Hold feed (the default) keeps the stored feed; Hold
//! chip load keeps fz and moves the feed; the choice never changes by
//! itself. The pure examples (120, 60 mm/min, 0.015 mm/tooth) are pinned
//! in `recipes_held`.
//! Gate map: covers ui::egui_app::tool_library_dialog.
//! Provenance: our own structural tests over the AccessKit tree; no
//! HSMWorks material involved.

use super::super::tool_library_editor::{H, draft, library_window};
use super::super::*;
use super::{brass, open};
use egui::accesskit::Role;

/// Drag a spindle rpm field 40 px right; the Brass row's is the one
/// whose drag changes the Brass row. Returns the Brass row after it.
fn drag_rpm(h: &mut H) -> camcraft_app::tool_cutting_rows::CuttingRow {
    let before = brass(h);
    let n = library_window(h).get_all_by_role_and_label(Role::SpinButton, "Spindle rpm").count();
    for i in 0..n {
        let at = library_window(h).get_all_by_role_and_label(Role::SpinButton, "Spindle rpm").nth(i).map(|n| n.rect().center());
        let Some(at) = at else { continue };
        h.drag_at(at);
        h.run_steps(1);
        h.hover_at(at + egui::Vec2::new(40.0, 0.0));
        h.run_steps(1);
        h.drop_at(at + egui::Vec2::new(40.0, 0.0));
        h.run_steps(3);
        if brass(h).rpm != before.rpm {
            break;
        }
    }
    brass(h)
}

fn has_text(h: &H, needle: &str) -> bool {
    library_window(h).query_all_by_label_contains(needle).next().is_some()
}

#[test]
fn an_rpm_edit_keeps_the_held_value_and_the_page_says_which() {
    let mut h = shell_harness();
    open(&mut h);
    assert!(has_text(&h, "keeps the feed"), "the rule reads before any edit");
    let row0 = brass(&mut h);
    let row1 = drag_rpm(&mut h);
    assert!(row1.rpm != row0.rpm, "the drag changes the rpm");
    assert_eq!(row1.feed, row0.feed, "Hold feed keeps the feed");
    assert!(has_text(&h, "held; chip load derived"), "the line names the held feed");

    library_window(&h).get_by_role_and_label(Role::Button, "Hold chip load").click();
    h.run_steps(2);
    let (r, z) = (row1.rpm, f64::from(draft(&mut h).flutes.unwrap_or(1)));
    let fz = row1.feed / (r * z);
    let row2 = drag_rpm(&mut h);
    assert!(row2.rpm != row1.rpm, "the second drag changes the rpm");
    assert!((row2.feed - fz * z * row2.rpm).abs() < 1e-6, "Hold chip load keeps fz: {} for fz {fz}", row2.feed);
    assert!(has_text(&h, "Chip load held; feed derived"), "the line names the held chip load");
}
