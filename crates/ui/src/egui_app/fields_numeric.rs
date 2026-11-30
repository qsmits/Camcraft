//! Provenance: our own numeric commit policy over egui's documented DragValue API.

use std::cell::Cell;

use egui::{DragValue, Id, Response, Ui, Vec2};

/// A focused numeric buffer can contain a change that is not in the draft yet.
pub(in crate::egui_app) fn editing(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<Id>(Id::unique("active_numeric_edit")))
        .is_some_and(|id| ui.memory(|m| m.has_focus(id)))
}

/// Keep text in egui's edit buffer until Enter or focus loss. Invalid text
/// never enters the draft; the operation's existing Apply command owns storage.
pub(in crate::egui_app) fn add(ui: &mut Ui, value: DragValue<'_>, size: Option<Vec2>) -> Response {
    // Commit on the outside press before later controls read the draft.
    // Earlier toolbar actions defer their draft read until action dispatch.
    let edit_key = ui.next_auto_id().with("numeric_edit");
    if let Some(id) = ui.data(|d| d.get_temp::<Id>(edit_key))
        && ui.memory(|m| m.has_focus(id))
        && let Some(previous) = ui.ctx().read_response(id)
        && ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !previous.rect.contains(p)))
    {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    let parsed = Cell::new(None);
    let value = value.update_while_editing(false).custom_parser(|text| {
        // Match egui's whitespace and Unicode minus handling, and refuse
        // non-finite values before they can reach an operation draft.
        let text: String = text.chars().filter(|c| !c.is_whitespace())
            .map(|c| if c == '−' { '-' } else { c }).collect();
        let number = text.parse::<f64>().ok().filter(|n| n.is_finite());
        parsed.set(Some(number.is_some()));
        number
    });
    let response = match size {
        Some(size) => ui.add_sized(size, value),
        None => ui.add(value),
    };
    ui.data_mut(|d| d.insert_temp(edit_key, response.id));
    if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(Id::unique("active_numeric_edit"), response.id));
    }
    let key = response.id.with("numeric_refusal");
    if let Some(valid) = parsed.get() {
        ui.data_mut(|d| d.insert_temp(key, !valid));
    }
    if ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(false) {
        ui.colored_label(ui.visuals().error_fg_color, "Enter a finite number; previous value kept.");
    }
    response
}
