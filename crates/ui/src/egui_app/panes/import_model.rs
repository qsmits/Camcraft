//! Model import in the Browser and empty viewport, from the owner's workflow
//! and the SolidCraft kit's tree and button APIs.
use std::sync::Arc;

use egui::{Galley, Rect, Response, Ui};
use solidcraft_ui_kit::{Menu, TreeAction};
use solidcraft_theme::Tokens;

use super::{Cmd, disabled_reason, menu_rows::Rows, run_cmd, table};
use crate::egui_app::{recent_drop, theme};
use crate::state::State;

const LABEL: &str = "Import model…";
pub(in crate::egui_app) const TARGET: &str = "browser:import-model";

pub(in crate::egui_app) fn tip() -> String {
    table::key_hint(Cmd::Model).map_or_else(|| LABEL.into(), |key| format!("{LABEL} ({key})"))
}

pub(in crate::egui_app) fn action<'a>(state: &State, label: &'a str) -> TreeAction<'a> {
    TreeAction {
        icon: "plus",
        hover_only: false,
        label,
        reason: disabled_reason(Cmd::Model, state),
        target: TARGET,
    }
}

/// Read the recent list only while the context menu is open.
pub(in crate::egui_app) fn recent(ui: &Ui, state: &mut State, response: &Response) {
    if Menu::context_active(response) && super::enabled(Cmd::Model, state) {
        let mut rows = Rows::default();
        let item = recent_drop::model_item(&mut rows, state);
        let out = Menu::context_items_output(response, &[item]);
        rows.run(ui, state, &out);
    }
}

pub(in crate::egui_app) fn button(ui: &mut Ui, state: &mut State) {
    let reason = disabled_reason(Cmd::Model, state);
    let response = solidcraft_ui_kit::icon_label_button(ui, LABEL, "plus", reason.is_none(), false);
    if let Some(reason) = reason {
        response.on_disabled_hover_text(reason);
    } else if response.clicked() {
        run_cmd(Cmd::Model, state);
    } else {
        recent(ui, state, &response);
        response.on_hover_text(tip());
    }
}

pub(in crate::egui_app) fn size(note: &Galley) -> egui::Vec2 {
    let t = Tokens::get();
    note.size() + egui::vec2(0.0, t.control_height + t.space_4)
}

pub(in crate::egui_app) fn viewport(ui: &mut Ui, state: &mut State, rect: Rect, note: &Arc<Galley>) {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("viewport_import")
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Center)),
    );
    child.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    button(&mut child, state);
    let at = egui::pos2(rect.left(), rect.bottom() - note.size().y);
    ui.painter().galley_with_override_text_color(at, note.clone(), theme::current().empty_hint);
}
