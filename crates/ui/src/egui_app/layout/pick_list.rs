//! Shared pick-list controls from the interface plate walk and Drill's hole list.
use super::{grammar, list_row, small_button, visible_rows::reveal};
use egui::Ui;

pub(crate) const INLINE: usize = 8;

/// Keep the controls above the list. Only the disclosure is view state.
pub(crate) fn expanded(ui: &mut Ui, name: &str, count: usize, noun: &str) -> bool {
    if count <= INLINE {
        return true;
    }
    let id = ui.scope_id().with(("show_picks", name, noun, count));
    let mut shown = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        list_row(ui, format!("{count} {noun}"));
        let action = if shown { "Fold list" } else { "Show all" };
        if reveal(grammar::fold_row_as(ui, shown, action, action)).clicked() {
            shown = !shown;
            ui.data_mut(|d| d.insert_temp(id, shown));
        }
    });
    shown
}

pub(crate) fn clear(ui: &mut Ui, count: usize, tip: &str) -> bool {
    count != 0 && reveal(small_button(ui, "Clear").on_hover_text(tip)).clicked()
}

/// Fixed-height rows in long lists are resolved only for the visible window.
/// Indices stay relative to the complete selection, including after scrolling.
pub(crate) fn rows(
    ui: &mut Ui,
    key: impl std::hash::Hash + std::fmt::Debug,
    count: usize,
    draw: impl FnOnce(&mut Ui, std::ops::Range<usize>),
) {
    if count <= INLINE {
        draw(ui, 0..count);
        return;
    }
    let height = ui.spacing().interact_size.y.max(ui.text_style_height(&egui::TextStyle::Body));
    egui::ScrollArea::vertical()
        .id_salt(("pick_rows", key))
        .max_height(6.0 * (height + ui.spacing().item_spacing.y))
        .show_rows(ui, height, count, draw);
}

/// Hole and boundary rows can span several lines. Scroll those details
/// independently so the actions stay put while inspecting a long list.
pub(crate) fn details(ui: &mut Ui, key: impl std::hash::Hash + std::fmt::Debug, count: usize, draw: impl FnOnce(&mut Ui)) {
    if count <= INLINE {
        draw(ui);
    } else {
        egui::ScrollArea::vertical()
            .id_salt(("pick_details", key))
            .max_height(8.0 * ui.spacing().interact_size.y)
            .show(ui, draw);
    }
}

/// Keep pending edits in the draft. A clean page commits in one undo step.
pub(crate) fn edit(state: &mut crate::state::State, change: impl FnOnce(&mut crate::state::State)) {
    let pending = state.has_page_edits();
    change(state);
    if pending {
        *state.status = "Selection cleared in the draft - Apply commits it".into();
    } else {
        state.apply_open_page("clear selection");
    }
}
