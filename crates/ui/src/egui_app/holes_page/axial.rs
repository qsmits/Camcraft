//! Provenance: our own UI over the hole list model; no vendor material or text.

use super::super::fields::{Ui, Unit, list_row, small_button, units};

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
    super::super::layout::visible_rows::draw(ui, holes.len(), 1, |ui, i| {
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
        ui.horizontal(|ui| {
            let text = egui::RichText::new(format!("{place}  {floor}")).size(solidcraft_theme::Tokens::get().font_small);
            let r = list_row(ui, text).on_hover_text(&whole);
            r.ctx.accesskit_node_builder(r.id, |b| {
                b.set_label(whole.clone());
                b.set_value(whole);
            });
            let label = format!("Remove {n}");
            let remove = small_button(ui, "×").on_hover_text(&label);
            remove.ctx.accesskit_node_builder(remove.id, |b| b.set_label(label));
            if remove.clicked() {
                removed = Some(i);
            }
        });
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
        list_row(
            ui,
            format!(
                "R{}  ({}, {}, {})  Ø{}  plunge {station}  {floor}",
                holes.len() + i + 1,
                units::len(h.origin.x, u, 3),
                units::len(h.origin.y, u, 3),
                units::len(h.origin.z, u, 3),
                units::len(2.0 * h.radius, u, 3),
            ),
        );
    }
    removed
}
