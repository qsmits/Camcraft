//! A value with an automatic default in a grammar card (C4, coordinator
//! 22 Dec, the Auto boxes): no check box in front of the field. While the
//! value is automatic the field column shows it dimmed - "Auto · by pitch" -
//! and a click on it makes the value the user's (seeded, typed from there).
//! A typed value carries the value dot, and the small "Auto" at the field's
//! right end gives the automatic value back. The stored sentinel (0 is
//! Auto) and the seeds are the same as the check box's.
//! Provenance: our own layout rules over the SolidCraft kit; no vendor
//! material.

use egui::{RichText, Ui};

/// The words of the "back to automatic" link inside a typed field.
pub const AUTO_LINK: &str = "Auto";

/// [`super::auto_value`] in a grammar card. Gives whether `v` changed.
pub(super) fn auto_value(ui: &mut Ui, label: &str, toggle: &str, v: &mut f64, derived: &str, seed: f64, edit: impl FnOnce(&mut Ui, &mut f64)) -> bool {
    let before = *v;
    // The model's 0 is the Auto sentinel, and the keys "0", "0." and "0.5"
    // read as 0 on the way to a value (#2178): while the field is being
    // typed in, a 0 stays the user's until the field loses focus.
    let hold = ui.make_persistent_id(("camcraft.auto_value_hold", label));
    let held: bool = ui.data(|d| d.get_temp(hold)).unwrap_or(false);
    let auto = *v == 0.0 && !held;
    let t = solidcraft_theme::Tokens::get();
    let mut take = false;
    // The field this row draws (a field noted before it is another row's).
    let prior = super::grammar::last_field();
    // A field that notes no rect of its own: the rect of the row's controls.
    let mut drawn: Option<egui::Rect> = None;
    super::prop_row(ui, label, |ui| {
        if auto {
            // The automatic value, dimmed in a field's box; a click takes it.
            let w = super::field_width(ui, super::CTRL_W);
            let words = RichText::new(format!("{toggle} \u{b7} {derived}")).color(t.form_dim);
            let r = ui.add_sized([w, ui.spacing().interact_size.y], egui::Button::new(words).frame(true).truncate());
            let r = r.on_hover_text("automatic - click to type your own value");
            r.ctx.accesskit_node_builder(r.id, |b| b.set_label(format!("{toggle}: {derived}")));
            take = r.clicked();
        } else {
            edit(ui, v);
            drawn = Some(ui.min_rect());
        }
    });
    if take {
        *v = seed;
        ui.data_mut(|d| d.remove_temp::<bool>(hold));
        return *v != before;
    }
    if !auto {
        let field = super::grammar::last_field().filter(|f| Some(*f) != prior).or(drawn);
        let editing = ui.ctx().memory(|m| m.focused()).is_some_and(|f| ui.ctx().read_response(f).is_some_and(|r| field.is_some_and(|fr| fr == r.rect)));
        if editing {
            ui.data_mut(|d| d.insert_temp(hold, true));
        } else {
            ui.data_mut(|d| d.remove_temp::<bool>(hold));
        }
        if let Some(rect) = field {
            super::grammar::typed_dot(ui, rect, "typed - the small Auto at the field's end gives the automatic value back");
            // The way back: a small link inside the field's right end.
            let room = egui::Rect::from_min_max(egui::pos2(rect.right() - 40.0, rect.top()), egui::pos2(rect.right() - 4.0, rect.bottom()));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::right_to_left(egui::Align::Center)));
            let back = child.add(egui::Button::new(RichText::new(AUTO_LINK).size(t.font_small).color(t.form_dim).underline()).frame(false).small());
            let back = back.on_hover_text(format!("back to automatic: {derived}"));
            back.ctx.accesskit_node_builder(back.id, |b| b.set_label(format!("{toggle} {label}")));
            if back.clicked() {
                *v = 0.0;
                ui.data_mut(|d| d.remove_temp::<bool>(hold));
            }
        }
    }
    *v != before
}

/// [`super::auto_opt`] in a grammar card: `None` is automatic.
pub(super) fn auto_opt(ui: &mut Ui, label: &str, toggle: &str, v: &mut Option<f64>, derived: &str, seed: f64, edit: impl FnOnce(&mut Ui, &mut f64)) -> bool {
    let before = *v;
    let t = solidcraft_theme::Tokens::get();
    let mut take = false;
    let prior = super::grammar::last_field();
    let mut drawn: Option<egui::Rect> = None;
    super::prop_row(ui, label, |ui| match v {
        None => {
            let w = super::field_width(ui, super::CTRL_W);
            let words = RichText::new(format!("{toggle} \u{b7} {derived}")).color(t.form_dim);
            let r = ui.add_sized([w, ui.spacing().interact_size.y], egui::Button::new(words).frame(true).truncate());
            // #6443: on Auto the value is the row's only control.
            super::field_ring::claim_focus(ui, r.id);
            let r = r.on_hover_text("automatic - click to type your own value");
            r.ctx.accesskit_node_builder(r.id, |b| b.set_label(format!("{toggle}: {derived}")));
            take = r.clicked();
        }
        Some(x) => {
            edit(ui, x);
            drawn = Some(ui.min_rect());
        }
    });
    if take {
        *v = Some(seed);
    } else if v.is_some()
        && let Some(rect) = super::grammar::last_field().filter(|f| Some(*f) != prior).or(drawn)
    {
        super::grammar::typed_dot(ui, rect, "typed - the small Auto at the field's end gives the automatic value back");
        let room = egui::Rect::from_min_max(egui::pos2(rect.right() - 40.0, rect.top()), egui::pos2(rect.right() - 4.0, rect.bottom()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(egui::Layout::right_to_left(egui::Align::Center)));
        let back = child.add(egui::Button::new(RichText::new(AUTO_LINK).size(t.font_small).color(t.form_dim).underline()).frame(false).small());
        let back = back.on_hover_text(format!("back to automatic: {derived}"));
        back.ctx.accesskit_node_builder(back.id, |b| b.set_label(format!("{toggle} {label}")));
        if back.clicked() {
            *v = None;
        }
    }
    *v != before
}
