//! Provenance: our own UI over the hole list model; no vendor material or text.

use super::super::fields::{Ui, Unit, small_button, units};
use super::super::layout::{list_row_truncated, visible_rows};

/// Keep the mouth Z available on hover and to screen readers while
/// showing one line for a hole. The x has a unique accessible name.
pub(super) fn rows(
    ui: &mut Ui,
    u: Unit,
    holes: &[camcraft_app::drilling::Hole],
    cross: &[camcraft_app::drilling::CrossHole],
    external: bool,
) -> Option<usize> {
    let mut removed = None;
    let span = crate::frame_cost::span("op/axial");
    visible_rows::draw(ui, holes.len(), 1, |ui, i| {
        let Some(h) = holes.get(i) else { return };
        let _row = crate::frame_cost::span("op/hole_row");
        let floor = if external {
            format!("shoulder {}", units::len(h.floor_z, u, 3))
        } else if h.through {
            "through".to_owned()
        } else {
            format!("floor {}", units::len(h.floor_z, u, 3))
        };
        let n = i + 1;
        let place = format!(
            "{n}  X {}  Y {}  Ø{}",
            units::len(h.xy.x, u, 3),
            units::len(h.xy.y, u, 3),
            units::len(2.0 * h.radius, u, 3)
        );
        let z = if external { "top" } else { "entry" };
        let whole = format!("{place}  {z} {}  {floor}", units::len(h.entry_z, u, 3));
        if row(ui, n, format!("{place}  {floor}"), whole) {
            removed = Some(i);
        }
    });
    drop(span);
    // The radial half of the list (M5.2 F2): a cross hole
    // states its mouth in world XYZ, its plunge by the
    // station's axis, and its floor as a travel INWARD
    // from the mouth - the mouth is the surface it opens
    // on, not a Z plane.
    for (i, h) in cross.iter().enumerate() {
        let station = if h.dir.x != 0.0 { "X" } else { "Y" };
        let floor = if h.through {
            "through".to_owned()
        } else {
            format!("depth {}", units::len(-h.floor_d, u, 3))
        };
        let index = holes.len() + i;
        let n = index + 1;
        let whole = format!(
            "R{n}  ({}, {}, {})  Ø{}  plunge {station}  {floor}",
            units::len(h.origin.x, u, 3),
            units::len(h.origin.y, u, 3),
            units::len(h.origin.z, u, 3),
            units::len(2.0 * h.radius, u, 3),
        );
        if row(ui, n, whole.clone(), whole) {
            removed = Some(index);
        }
    }
    removed
}

/// Reserve the action before laying out long coordinates in a narrow pane.
fn row(ui: &mut Ui, n: usize, text: String, whole: String) -> bool {
    ui.horizontal(|ui| {
        let label = format!("Remove {n}");
        let remove = small_button(ui, "×").on_hover_text(&label);
        remove.ctx.accesskit_node_builder(remove.id, |b| b.set_label(label));
        let text = egui::RichText::new(text).size(solidcraft_theme::Tokens::get().font_small);
        let r = list_row_truncated(ui, text).on_hover_text(&whole);
        r.ctx.accesskit_node_builder(r.id, |b| {
            b.set_label(whole.clone());
            b.set_value(whole);
        });
        visible_rows::reveal(remove).clicked()
    })
    .inner
}

#[cfg(test)]
#[path = "axial_tests.rs"]
mod tests;
