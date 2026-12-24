//! Axial hole list rows shared by Drill and Bore Geometry tabs, split out of
//! `holes_page.rs` to keep both modules under 400 lines. Each row pairs the
//! hole's coordinates with a `"Remove N"` button (#6099: keyboard and
//! AccessKit equal path to modifier-click removal, matching `thread_page.rs`).
//!
//! Provenance: our own UI over the hole list model; no vendor material or text.

use super::super::layout::visible_rows;
use super::super::fields::{Ui, Unit, list_row, small_button, units};

/// Draw one row per axial hole with a `"Remove N"` button; writes the 0-based
/// index into `remove_hole` when clicked.
pub(super) fn axial_hole_rows(
    ui: &mut Ui,
    u: Unit,
    holes: &[camcraft_app::drilling::Hole],
    remove_hole: &mut Option<usize>,
) {
    let _span = crate::frame_cost::span("op/axial");
    let grammar = super::super::layout::grammar::label_column().is_some();
    let row = |ui: &mut Ui, i: usize| {
        let Some(h) = holes.get(i) else { return };
        let _row = crate::frame_cost::span("op/hole_row");
        let floor = if h.through {
            "through".to_owned()
        } else {
            format!("floor {}", units::len(h.floor_z, u, 3))
        };
        let whole = format!(
            "{}  X {}  Y {}  Ø{}  entry {}  {floor}",
            i + 1,
            units::len(h.xy.x, u, 3),
            units::len(h.xy.y, u, 3),
            units::len(2.0 * h.radius, u, 3),
            units::len(h.entry_z, u, 3),
        );
        // Card grammar R6 (coordinator, 23 Dec): never cut at the card's
        // edge - the place on one line, its depths dim on the next.
        ui.horizontal(|ui| {
            let r = if grammar {
                let place = format!("{}  X {}  Y {}  Ø{}", i + 1, units::len(h.xy.x, u, 3), units::len(h.xy.y, u, 3), units::len(2.0 * h.radius, u, 3));
                let r = list_row(ui, place);
                r.ctx.accesskit_node_builder(r.id, |b| {
                    b.set_label(whole.clone());
                    b.set_value(whole.clone());
                });
                r
            } else {
                list_row(ui, whole.clone())
            };
            let _ = r;
            if visible_rows::reveal(small_button(ui, format!("Remove {}", i + 1))).clicked() {
                *remove_hole = Some(i);
            }
        });
        if grammar {
            super::super::layout::grammar::line(ui, &format!("entry {} \u{b7} {floor}", units::len(h.entry_z, u, 3)));
        }
    };
    if grammar {
        let depths = holes.iter().map(|h| (h.entry_z.to_bits(), (!h.through).then_some(h.floor_z.to_bits())));
        visible_rows::wrapped(ui, depths, row);
    } else {
        visible_rows::draw(ui, holes.len(), 1, row);
    }
}

#[cfg(test)]
#[path = "axial_tests.rs"]
mod tests;
