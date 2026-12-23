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

/// The row height of the Compact density (D2, owner request of 22 Dec
/// evening): 22 pt where the kit's rows are 28.
pub const COMPACT_ROW_H: f32 = 22.0;

thread_local! {
    /// Whether the rows drawn now belong to a grammar card.
    static ON: Cell<bool> = const { Cell::new(false) };
    /// The density this frame: Compact (the default) or Comfortable (the
    /// preference "Comfortable rows").
    static COMPACT: Cell<bool> = const { Cell::new(true) };
    /// The last value field of a grammar row: its rect, and whether it is a
    /// number field (a derived value can stand inside it, D1).
    static LAST: Cell<Option<(Rect, bool)>> = const { Cell::new(None) };
}

/// The density of the grammar cards drawn from now on (the "Comfortable
/// rows" preference, read once a frame before the Properties pane).
pub fn set_compact(compact: bool) {
    COMPACT.set(compact);
}

/// Whether the Compact density is on (outside a card too: the band).
#[must_use]
pub fn compact_density() -> bool {
    COMPACT.get()
}

/// Whether the rows drawn now belong to a grammar card, in either density.
#[must_use]
pub fn in_card() -> bool {
    ON.get()
}

/// Whether the rows drawn now belong to a Compact grammar card.
#[must_use]
pub fn compact() -> bool {
    ON.get() && COMPACT.get()
}

/// Draw `add` as a grammar card: every row inside has the label column
/// [`LABEL_W`]. Compact: 22 pt rows, a 2 pt gap between them (D2).
pub fn form<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let outer = ON.replace(true);
    LAST.set(None);
    let r = if COMPACT.get() {
        // The kit's controls take the row's height too: a field's text sits
        // in the middle of its 22 pt box, on the derived value's line.
        let mut t = solidcraft_theme::Tokens::get();
        t.control_height = COMPACT_ROW_H;
        let _tokens = solidcraft_theme::scoped_tokens(t);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.spacing_mut().interact_size.y = COMPACT_ROW_H;
            add(ui)
        })
        .inner
    } else {
        add(ui)
    };
    ON.set(outer);
    r
}

/// The row height of a grammar row drawn now, when it differs from the kit's.
#[must_use]
pub fn row_height() -> Option<f32> {
    compact().then_some(COMPACT_ROW_H)
}

/// The gap after a group of a card: smaller in Compact (D2).
#[must_use]
pub fn group_gap(comfortable: f32) -> f32 {
    if COMPACT.get() { 1.0 } else { comfortable }
}

/// The last value field a grammar row drew this frame (its rect).
#[must_use]
pub fn last_field() -> Option<Rect> {
    LAST.get().map(|(r, _)| r)
}

/// Note the value field a grammar row just drew (`number`: a number field),
/// for the derived value after it (D1).
pub fn note_field(rect: Rect, number: bool) {
    if ON.get() {
        LAST.set(Some((rect, number)));
    }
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
    result_as(ui, text, text);
}

/// [`result`] with the short form a Compact row shows in its field
/// (`short`: the fact alone, "Vc 259"); the whole line goes in the row's
/// hover. Comfortable shows `text`.
pub fn result_as(ui: &mut Ui, text: &str, short: &str) {
    if compact() && same_row(ui, short) {
        if short != text {
            super::hint(ui, text);
        }
        return;
    }
    ui.horizontal(|ui| {
        ui.add_space(field_left());
        let t = solidcraft_theme::Tokens::get();
        ui.add(egui::Label::new(RichText::new(format!("= {text}")).size(t.font_small).color(t.form_dim)).truncate());
    });
}

/// D1 (Compact): the derived value on the row of its field - dim and
/// right-aligned inside a number field (cut short with the whole text in
/// its hover when it is long), in the row's hover after any other field.
/// False when the row above has no field: the line stands under it.
fn same_row(ui: &mut Ui, text: &str) -> bool {
    let Some((field, number)) = LAST.take() else { return false };
    // Only the row just above: a field further up is another row's.
    if ui.cursor().top() - field.bottom() > 8.0 {
        return false;
    }
    // After a dropdown the line stays under it (a dropdown has no room).
    if !number {
        return false;
    }
    let editing = ui.ctx().memory(|m| m.focused()).is_some_and(|f| ui.ctx().read_response(f).is_some_and(|r| r.rect == field));
    if editing {
        super::hint(ui, text);
        return true;
    }
    let t = solidcraft_theme::Tokens::get();
    let room = Rect::from_min_max(egui::pos2(field.center().x - 6.0, field.top()), egui::pos2(field.right() - 6.0, field.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::right_to_left(egui::Align::Center)));
    // Hover only: a click on the field's right half still reaches the field.
    child.add(egui::Label::new(RichText::new(text).size(t.font_small).color(t.form_dim)).truncate().selectable(false).sense(egui::Sense::hover()));
    true
}

/// A note that says what "Auto" chose ("Auto -> Waterline: the outline is
/// round …") right under its dropdown: in a grammar card the choice stands
/// dim at the dropdown's right ("· Waterline"), the whole note in the row's
/// hover. False when it does not apply: the caller draws its line.
pub fn auto_word(ui: &mut Ui, note: &str) -> bool {
    let Some(rest) = note.strip_prefix("Auto -> ") else { return false };
    if label_column().is_none() {
        return false;
    }
    let Some((field, false)) = LAST.get() else { return false };
    if ui.cursor().top() - field.bottom() > 8.0 {
        return false;
    }
    let word = rest.split([':', '.']).next().unwrap_or(rest);
    let word = word.split(" for ").next().unwrap_or(word).trim();
    let t = solidcraft_theme::Tokens::get();
    // Clear of the dropdown's chevron.
    let room = Rect::from_min_max(egui::pos2(field.center().x, field.top()), egui::pos2(field.right() - 24.0, field.bottom()));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::right_to_left(egui::Align::Center)));
    child.add(egui::Label::new(RichText::new(format!("\u{b7} {word}")).size(t.font_small).color(t.form_dim)).selectable(false).sense(egui::Sense::hover()));
    super::hint(ui, note);
    true
}

/// A dim fact line in the field column that belongs to no one field
/// ("= 64.000 x 53.720 x 29.000 mm" under the stock's sizes).
pub fn line(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(field_left());
        let t = solidcraft_theme::Tokens::get();
        ui.add(egui::Label::new(RichText::new(text).size(t.font_small).color(t.form_dim)).wrap());
    });
}

/// A refusal of the field above, in the field column in warning ink: one
/// short line, the reason at length stays in Issues (G5).
pub fn warning(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(field_left());
        let t = solidcraft_theme::Tokens::get();
        ui.add(egui::Label::new(RichText::new(text).size(t.font_small).color(t.warning)).wrap());
    });
}

/// Why a greyed row does not apply now (G8): in a grammar card in the
/// row's hover, not a paragraph under it; elsewhere the line under it.
pub fn reason(ui: &mut Ui, text: &str) {
    if label_column().is_some() {
        super::hint(ui, text);
    } else {
        super::consequence(ui, text);
    }
}

/// A row whose controls keep their own names (segmented choices): the
/// label in the label column, the controls in the field column, no kit
/// row naming them by the label.
pub fn plain_row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(row_height().unwrap_or_else(solidcraft_ui_kit::row_height));
        let left = ui.cursor().left();
        ui.add(egui::Label::new(label).truncate());
        ui.add_space((left + field_left() - ui.cursor().left()).max(0.0));
        add(ui)
    })
    .inner
}

/// A fact the page must show (a pick's room, a circle from the picks): in a
/// grammar card a dim line in the field column; elsewhere a hint.
pub fn fact(ui: &mut Ui, text: &str) {
    if label_column().is_some() {
        line(ui, text);
    } else {
        super::hint(ui, text);
    }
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
        // The link takes its place first (the walk of 23 Dec: a long value
        // ran into "Change ›"); the value wraps in the room that is left.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let clicked = ui.link(format!("{link} \u{203a}")).clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| ui.add(egui::Label::new(value).wrap()));
            clicked
        })
        .inner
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
    fold_as(ui, key, ADVANCED, rows, add);
}

/// [`fold`] with its own words ("Import detail", "Mesh repair").
pub fn fold_as(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, words: &str, rows: &[&str], add: impl FnOnce(&mut Ui)) {
    let id = egui::Id::unique("card-grammar-fold").with(key);
    let ctx = ui.ctx().clone();
    let wanted = super::field_find::pending(&ctx).is_some_and(|l| rows.contains(&l)) || rows.iter().any(|l| super::field_mark::is(&ctx, l));
    let mut open = wanted || ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if fold_row_as(ui, open, words, words).clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_temp(id, open));
    }
    if open {
        add(ui);
    }
}

/// A titled part of a group in a card ("Clearance Z", "Levels"):
/// one tight sentence-case heading with the kit's chevron that folds it,
/// open by default; the fold is kept under `id` as the kit section keeps
/// it, so both densities fold the same part.
pub fn sub_group<R>(ui: &mut Ui, id: egui::Id, title: &str, default_open: bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let mut open = ui.ctx().data_mut(|d| *d.get_persisted_mut_or(id, default_open));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), COMPACT_ROW_H - 4.0), egui::Sense::click());
    let t = solidcraft_theme::Tokens::get();
    let ink = if resp.hovered() { t.form_ink } else { t.form_dim };
    crate::egui_app::icons::ensure_kit_icons();
    let painter = ui.painter_at(rect);
    solidcraft_ui_kit::disclosure(&painter, egui::pos2(rect.left() + 6.0, rect.center().y), open, ink);
    let face = egui::FontId::new(t.font_label, egui::FontFamily::Name(solidcraft_ui_kit::type_face::SEMIBOLD_FAMILY.into()));
    let face = if ui.ctx().fonts(|f| f.definitions().families.contains_key(&face.family)) { face } else { egui::FontId::proportional(t.font_label) };
    painter.text(egui::pos2(rect.left() + 16.0, rect.center().y), egui::Align2::LEFT_CENTER, title, face, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    ui.ctx().accesskit_node_builder(resp.id, |b| b.set_expanded(open));
    if resp.clicked() {
        open = !open;
        ui.ctx().data_mut(|d| d.insert_persisted(id, open));
    }
    open.then(|| add(ui))
}

/// A check box in a grammar card (R2): at the left of the field column,
/// its words after it, named by them.
pub fn check(ui: &mut Ui, label: &str, value: &mut bool) -> egui::Response {
    // The words stand in the label column where they fit (coordinator, 22
    // Dec: an empty label column reads as a hole): the plain check row.
    let ink = solidcraft_theme::Tokens::get().form_ink;
    let words = ui.painter().layout_no_wrap(label.to_owned(), egui::TextStyle::Body.resolve(ui.style()), ink).size().x;
    if words <= LABEL_W {
        return super::form::check_row_with(ui, label, value, |ui, v| solidcraft_ui_kit::checkbox(ui, "", v));
    }
    // Longer words: the box at the field column's left, the words after it.
    ui.horizontal(|ui| {
        ui.set_min_height(row_height().unwrap_or_else(solidcraft_ui_kit::row_height));
        ui.add_space(field_left());
        let mut r = solidcraft_ui_kit::checkbox(ui, "", value);
        r.ctx.accesskit_node_builder(r.id, |b| b.set_label(label));
        // The words toggle the box, as a check box's caption does; the box
        // carries the name, so the words are paint and a click area.
        let t = solidcraft_theme::Tokens::get();
        // What the card shows of this row: the clip, not a wider page.
        let room = (ui.clip_rect().right() - ui.cursor().left() - 4.0).clamp(40.0, ui.available_width().max(40.0));
        let galley = ui.painter().layout(label.to_owned(), egui::FontId::proportional(t.font_label), t.form_ink, room);
        let (rect, hit) = ui.allocate_exact_size(galley.size(), egui::Sense::click());
        ui.painter().galley(rect.left_top(), galley, t.form_ink);
        if hit.clicked() {
            *value = !*value;
            r.mark_changed();
        }
        r
    })
    .inner
}

thread_local! {
    /// Inside a row of several controls (a height's reference and offset):
    /// a dropdown keeps its own width there.
    static SHARED: Cell<bool> = const { Cell::new(false) };
}

/// Draw `add` as a row of several controls: its dropdowns keep their width.
pub fn shared_row<R>(add: impl FnOnce() -> R) -> R {
    let outer = SHARED.replace(true);
    let r = add();
    SHARED.set(outer);
    r
}

/// Whether a dropdown drawn now fills the field column (R2).
#[must_use]
pub fn fills() -> bool {
    label_column().is_some() && !SHARED.get()
}

/// The "Advanced" row of a fold (G2): the kit's disclosure chevron and the
/// word, named `name` for a screen reader ("Advanced: Stock").
pub fn fold_row(ui: &mut Ui, open: bool, name: &str) -> egui::Response {
    fold_row_as(ui, open, ADVANCED, name)
}

/// [`fold_row`] with its own words.
pub fn fold_row_as(ui: &mut Ui, open: bool, words: &str, name: &str) -> egui::Response {
    let h = ui.spacing().interact_size.y;
    let t = solidcraft_theme::Tokens::get();
    // As wide as the chevron and its words: never under the scroll bar.
    let w = ui.painter().layout_no_wrap(words.to_owned(), egui::FontId::proportional(t.font_label), t.form_dim).size().x + 26.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w.min(ui.available_width()), h), egui::Sense::click());
    let ink = if resp.hovered() { t.form_ink } else { t.form_dim };
    crate::egui_app::icons::ensure_kit_icons();
    let painter = ui.painter_at(rect);
    solidcraft_ui_kit::disclosure(&painter, egui::pos2(rect.left() + 8.0, rect.center().y), open, ink);
    painter.text(egui::pos2(rect.left() + 18.0, rect.center().y), egui::Align2::LEFT_CENTER, words, egui::FontId::proportional(t.font_label), ink);
    let name = name.to_owned();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    ui.ctx().accesskit_node_builder(resp.id, |b| b.set_expanded(open));
    resp
}

/// The fold's words.
pub const ADVANCED: &str = "Advanced";
