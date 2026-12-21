//! The state glyph and word of an operation row in the Browser (flow design
//! 2.3). The kit's row has marks for a warning and an error only, so
//! CamCraft paints its own glyph for the other states in the row's count
//! column (a kit gap, #6159).
//! Provenance: our own drawing over SolidCraft's public kit row (MIT OR
//! Apache-2.0 at the pinned rev; decision 655); no HSMWorks material.

use egui::{Rect, Ui, pos2, vec2};

use super::icons::{Icon, IconSet};
use super::tree_rows::Row;
use super::tree_state::{RowState, Tone};

/// The room that the kit gives a glyph of CamCraft's own at the right of a
/// row: one em space as the row's count text.
pub(super) const GLYPH_ROOM: &str = "\u{2003}";

/// The word beside the glyph of an operation row, by the width there is
/// (flow design 2.3): a quiet state is its glyph alone; a state that needs
/// the user adds its word, and the word gives way, whole, before the name
/// is cut. The word stays the row's accessible value and its tooltip.
pub(super) fn word_that_fits<'a>(ui: &Ui, row: &Row, state: &'a RowState, room: f32) -> &'a str {
    if matches!(state.tone, Tone::Quiet | Tone::Refused) {
        return "";
    }
    let t = solidcraft_theme::Tokens::get();
    let wide = |text: &str, font: egui::FontId| ui.painter().layout_no_wrap(text.to_owned(), font, t.text).size().x;
    let name = if row.selected { solidcraft_ui_kit::type_face::semibold(t.font_label) } else { egui::FontId::proportional(t.font_label) };
    let word = wide(state.word, egui::FontId::proportional(t.font_small));
    // The kit gives a trailing text at most 45 percent of the room.
    if word <= room * 0.45 && wide(&row.label, name) + word + t.space_6 <= room { state.word } else { "" }
}

/// Where the last frame kept the text room of the operation rows.
fn room_key() -> egui::Id {
    egui::Id::unique("camcraft.browser.op_text_room")
}

/// The text room of the operation rows in the last frame, 0 before one.
pub(super) fn room(ui: &Ui) -> f32 {
    ui.data(|d| d.get_temp::<f32>(room_key())).unwrap_or(0.0)
}

/// Keep the room of this frame, and draw once more when it changed.
pub(super) fn keep_room(ui: &Ui, last: f32, now: f32) {
    if now.is_finite() && (now - last).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(room_key(), now));
        ui.ctx().request_repaint();
    }
}

/// Paint the state glyph of an operation row in the room that
/// [`GLYPH_ROOM`] left, at the left of the row's eye.
pub(super) fn paint_state(ui: &Ui, icons: &IconSet, state: &RowState, eye: Rect, rect: Rect) {
    let Some(tex) = state.glyph.and_then(|g| icons.texture(g)) else { return };
    let t = solidcraft_theme::Tokens::get();
    let ink = match (state.tone, state.glyph) {
        (Tone::Warn, _) => t.warning,
        (Tone::Quiet, Some(Icon::BadgeOk)) => t.form_success,
        _ => t.text_dim,
    };
    let at = Rect::from_center_size(pos2(eye.left() - t.space_4 - 6.0, rect.center().y), vec2(14.0, 14.0));
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().with_clip_rect(ui.clip_rect().intersect(rect)).image(tex.id(), at, uv, ink);
}

/// The ink of a row glyph: the kit row's own label ink (the selection's
/// accent ink, dim for a hidden row, else the body text).
pub(crate) fn glyph_ink(ctx: &egui::Context, selected: bool, dim: bool) -> egui::Color32 {
    let t = solidcraft_theme::Tokens::get();
    if selected {
        solidcraft_theme::TabAccent::current(ctx).ink
    } else if dim {
        t.text_dim
    } else {
        t.text
    }
}
