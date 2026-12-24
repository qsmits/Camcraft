//! Esc closes the simulation (flow v1 2.9), as the ribbon's Simulate toggle
//! does. It takes the key last, so it never steals Esc from what stands
//! over the view: a menu, a popup or a modal (the operation page's own
//! check, `op_page::keys::before`), a kit window (it closes first), a text
//! field that had the keys (Esc gives the focus back first), a body drag or
//! turn, an alignment draft or a measure (each drops on its Esc). The
//! decision is read before the frame draws, as the last frame left the
//! focus and the windows; the close runs after everything drew, only if
//! nothing took the key. View state, no command.
//! Provenance: our own key law; no vendor material.

use egui::{Context, Id, Key};

use crate::op_draft::NextEsc;
use crate::state::State;

use super::super::kit_window;
use super::super::op_page::keys;

/// What the frame's Esc is for: the operation page's answer, and whether
/// the simulation may close on it.
pub(in crate::egui_app) struct Esc {
    page: Option<NextEsc>,
    sim: bool,
}

/// Whether a widget had the keyboard at the end of the last frame (egui
/// drops the focus on Esc before the frame's widgets see it).
fn focus_id() -> Id {
    Id::unique("sim_card_esc_focus")
}

/// Before the panes draw: the operation page's Esc, and the simulation's.
pub(in crate::egui_app) fn before(ctx: &Context, state: &mut State, press: &mut Option<[f32; 2]>) -> Esc {
    let page = keys::before(ctx, state);
    let focused = ctx.data(|d| d.get_temp::<bool>(focus_id())).unwrap_or(false);
    let free = page.is_some()
        && !focused
        && !kit_window::any_open(ctx)
        && state.body_drag.is_none()
        && state.body_turn.is_none()
        && crate::model_align_pick::live(state).is_none()
        && !crate::measure_pick::collecting(state);
    // A pick stops before a camera tool, and both precede page
    // dismissal. A field, menu or window keeps its own Escape.
    if free && page != Some(NextEsc::Field) {
        let over_view = state.viewport_hot || press.is_some() || state.drag.is_some();
        let picking = over_view || crate::pick_collectors::current(state).is_some()
            || state.look_at_armed || state.look_at_plane_armed;
        if (picking && crate::interact::cancel_armed_pick(state))
            || (over_view && super::super::viewport_bar::stop_tool(state))
        {
            super::super::nav_input::cancel(state, press);
            ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
            ctx.request_repaint();
            return Esc { page: None, sim: false };
        }
    }
    Esc { page, sim: free && state.sim.is_some() }
}

/// After everything drew: the operation page's Esc, then the simulation's
/// when the key is still there.
pub(in crate::egui_app) fn after(ctx: &Context, state: &mut State, esc: Esc) {
    keys::after(ctx, state, esc.page);
    if esc.sim && state.sim.is_some() && ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.sim = None;
        ctx.request_repaint();
    }
    let focused = ctx.memory(|m| m.focused().is_some());
    ctx.data_mut(|d| d.insert_temp(focus_id(), focused));
}
