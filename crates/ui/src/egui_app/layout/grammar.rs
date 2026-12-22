//! The card grammar of the Properties pages (ui/card-layout/GRAMMAR.md, owner
//! "Yes that looks much better", 22 Dec): inside a `form`, every row has the
//! same label column (R1: 112 pt from the card edge, the card's 12 pt inset
//! included), every field fills the field column (R2), a result line stands
//! under its field in the field column (G3), a typed value carries a dot
//! inside the field's left edge (R3, C4) without moving the field, and a
//! read-only value sits as plain text with a link to where it is edited at
//! the row's right (R7). The rows are the kit rows of `form.rs`; this file
//! only fixes their label column and draws the parts that the kit has no
//! component for (the result line under our own rows, the value dot).
//! Provenance: our own layout rules over the SolidCraft kit's rows and
//! tokens; no vendor material.

use std::cell::Cell;

use egui::{Rect, RichText, Ui};

/// The label column of a grammar card, from the card's inner edge: 112 pt
/// from the card edge less the card's 12 pt inset (R1).
pub const LABEL_W: f32 = 100.0;

thread_local! {
    /// Whether the rows drawn now belong to a grammar card.
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// Draw `add` as a grammar card: every row inside has the label column
/// [`LABEL_W`].
pub fn form<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let outer = ON.replace(true);
    let r = add(ui);
    ON.set(outer);
    r
}

/// The label column of a row drawn now, when it is in a grammar card.
#[must_use]
pub fn label_column() -> Option<f32> {
    ON.get().then_some(LABEL_W)
}

/// The left edge of the field column in `ui`, relative to its left side.
fn field_left() -> f32 {
    LABEL_W + super::kit_row::label_gap()
}

/// A result line (G3): one dim line in the field column, under the field
/// above it. A fact, not help.
pub fn result(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(field_left());
        let t = solidcraft_theme::Tokens::get();
        ui.add(egui::Label::new(RichText::new(format!("= {text}")).size(t.font_small).color(t.form_dim)).truncate());
    });
}

/// The value dot of a typed value (R3, C4), inside the left edge of the
/// field `field`: the field does not move. Its meaning is in `words`.
pub fn typed_dot(ui: &Ui, field: Rect, words: &str) {
    let t = solidcraft_theme::Tokens::get();
    let r = t.space_2 + 1.0;
    let at = egui::pos2(field.left() + r + 2.0, field.center().y);
    ui.painter().circle_filled(at, r, t.pref_note);
    let hit = Rect::from_center_size(at, egui::vec2(2.0 * r + 4.0, 2.0 * r + 4.0));
    ui.interact(hit, ui.scope_id().with(("typed-dot", words)), egui::Sense::hover()).on_hover_text(words);
}

/// A read-only value (R7): the label, the value as plain text in the field
/// column, and at the row's right a link to where it is edited. Returns
/// whether the link was clicked.
pub fn value_link(ui: &mut Ui, label: &str, value: &str, link: &str) -> bool {
    super::prop_row(ui, label, |ui| {
        ui.label(value);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.link(format!("{link} \u{203a}")).clicked()).inner
    })
}

/// A read-only value with no link (R7), as plain text in the field column.
pub fn value(ui: &mut Ui, label: &str, value: &str) {
    // R6: a value never truncates; a long one wraps in the field column.
    super::prop_row(ui, label, |ui| ui.add(egui::Label::new(value).wrap()));
}

/// An "Advanced" fold at the end of an item or a group (G2): a row with the
/// kit's disclosure chevron that opens and folds `add`, folded by default.
/// A fix or a search that names one of `rows` opens it. Kit gap: the kit
/// has no plain disclosure row.
pub fn fold(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, rows: &[&str], add: impl FnOnce(&mut Ui)) {
    let id = egui::Id::unique("card-grammar-fold").with(key);
    let ctx = ui.ctx().clone();
    let wanted = super::field_find::pending(&ctx).is_some_and(|l| rows.contains(&l)) || rows.iter().any(|l| super::field_mark::is(&ctx, l));
    let mut open = wanted || ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let h = ui.spacing().interact_size.y;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), h), egui::Sense::click());
    let t = solidcraft_theme::Tokens::get();
    let ink = if resp.hovered() { t.form_ink } else { t.form_dim };
    crate::egui_app::icons::ensure_kit_icons();
    let painter = ui.painter_at(rect);
    solidcraft_ui_kit::disclosure(&painter, egui::pos2(rect.left() + 8.0, rect.center().y), open, ink);
    painter.text(egui::pos2(rect.left() + 18.0, rect.center().y), egui::Align2::LEFT_CENTER, ADVANCED, egui::FontId::proportional(t.font_label), ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ADVANCED));
    ui.ctx().accesskit_node_builder(resp.id, |b| b.set_expanded(open));
    if resp.clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_temp(id, open));
    }
    if open {
        add(ui);
    }
}

/// The fold's words.
pub const ADVANCED: &str = "Advanced";
