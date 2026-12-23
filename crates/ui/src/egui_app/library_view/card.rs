//! Flow v2 slice 31: the detail card of a library page, shared by each
//! library window: a kit card that fills the room the list leaves, the star
//! icon of the selected entry at its top right, and the entry's sections in a
//! scroll. The caller draws the content and applies the star.
//! Provenance: our own glue over the SolidCraft kit's `CardSurface` and
//! icon painter (flow v2 design 2.1); no HSMWorks material involved.

use egui::{ScrollArea, Ui, Vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::CardSurface;

use super::list::{ADD, REMOVE};

/// The detail card in the room `ui` has, with the star icon at its top right
/// (workholding slice 42c; each library since flow slice 32): the same star
/// as the list's cell, one Tab stop, named "Add to favourites" or "Remove
/// from favourites". `star`: the selected entry's mark (`None`: no icon).
/// `salt` names the scroll. Returns whether the star was clicked.
pub(crate) fn detail(ui: &mut Ui, salt: &str, star: Option<bool>, content: impl FnOnce(&mut Ui)) -> bool {
    let t = Tokens::get();
    let room = ui.available_size();
    let pad = t.space_16;
    let mut clicked = false;
    CardSurface(t).frame().inner_margin(pad).show(ui, |ui| {
        let inner = (room - Vec2::splat(2.0 * pad + 2.0)).max(Vec2::ZERO);
        ui.set_min_size(inner);
        ui.set_max_size(inner);
        if let Some(on) = star {
            let side = t.control_height;
            let at = egui::Rect::from_min_size(egui::pos2(ui.max_rect().right() - side, ui.max_rect().top()), Vec2::splat(side));
            let r = ui.interact(at, ui.scope_id().with((salt, "star")), egui::Sense::click());
            let words = if on { REMOVE } else { ADD };
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
            let ink = if on || r.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
            ui.painter().rect_stroke(at, f32::from(t.radius_md), egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
            solidcraft_ui_kit::icons::paint_ink(ui.painter(), at.shrink(5.0), if on { "star_filled" } else { "star" }, ink);
            clicked = r.on_hover_text(words).clicked();
        }
        ScrollArea::vertical().id_salt(salt).max_height(inner.y).auto_shrink([false, false]).show(ui, content);
    });
    clicked
}
