//! Esc and the text focus of the operation page (flow slice 19, D34). What Esc
//! does is decided before the frame draws, as the footer of the last frame
//! said it: a field that gives its focus back on Esc must not make the same
//! key drop the edits too.
//! Provenance: our own page law; no vendor material.

use egui::{Context, Key, Ui};

use crate::op_draft::NextEsc;
use crate::state::State;

use super::super::fields::numeric;
use super::super::kit_window;

/// Before the panes draw: end a field that a command waits for, and read what
/// Esc is for in this frame.
pub(in crate::egui_app) fn before(ctx: &Context, state: &mut State) -> Option<NextEsc> {
    state.op_page.drawn = false;
    if std::mem::take(&mut state.op_page.end_typing) {
        // The field commits its number in this frame; the command that waits
        // runs in the next one.
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        state.op_page.typing = false;
        ctx.request_repaint();
    }
    if !super::super::panes::input_owner::document(ctx) || !ctx.input(|i| i.key_pressed(Key::Escape)) {
        return None;
    }
    let taken = state.display_menu_open
        || state.tree_menu.is_some()
        || state.ribbon_more.is_some()
        || super::super::panes::ribbon_menus::any_fixed_open(ctx)
        || egui::Popup::is_any_open(ctx)
        || solidcraft_ui_kit::Menu::any_open(ctx)
        || ctx.memory(|m| m.top_modal_layer().is_some());
    (!taken).then(|| state.next_esc())
}

/// After everything drew: Esc is the page's, when nothing took the key.
pub(in crate::egui_app) fn after(ctx: &Context, state: &mut State, esc: Option<NextEsc>) {
    if let Some(next) = esc
        && state.op_page.drawn
        && ctx.input(|i| i.key_pressed(Key::Escape))
    {
        state.page_esc(next);
        ctx.request_repaint();
    }
    // A command waits for the field that is typed in.
    if state.op_page.end_typing {
        ctx.request_repaint();
    }
}

/// The end of the page's own frame: whether one of its text fields has the
/// keys, and what stands over the page.
pub(super) fn note(ui: &Ui, state: &mut State, pane: egui::Rect) {
    let ctx = ui.ctx();
    let text = ui.memory(egui::Memory::focused).is_some_and(|id| {
        egui::TextEdit::load_state(ctx, id).is_some() && ctx.read_response(id).is_some_and(|r| pane.intersects(r.rect))
    });
    state.op_page.typing = text || numeric::editing(ui);
    state.op_page.drawn = true;
    state.op_page.esc_above = if kit_window::any_open(ctx) {
        Some("closes the open window first")
    } else if crate::measure_pick::collecting(state) {
        Some("stops measuring")
    } else if state.viewport_hot && !state.op_page.typing && crate::interact::pick_armed(state) {
        Some("stops picking")
    } else if state.viewport_hot && !state.op_page.typing && state.nav_tool.is_some() {
        Some("ends the view tool")
    } else {
        None
    };
}

/// The field that the document refused: open its group, go to its row and
/// mark it.
pub(super) fn mark(ctx: &Context, state: &mut State, page: &str) {
    if state.op_page.mark.as_ref().is_none_or(|(name, _)| name != page) {
        return;
    }
    let Some((_, mark)) = state.op_page.mark.take() else { return };
    let (Some(label), Some(section)) = (mark.label, mark.section) else { return };
    state.op_tab = section;
    state.op_groups.show_only(state.op_ui.params.kind(), section);
    super::super::layout::field_find::request_row(ctx, label, page);
    super::super::layout::field_mark::set(ctx, page, label, section, state.doc_version);
}
