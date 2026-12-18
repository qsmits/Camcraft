//! #7555: the view keys that the command table cannot say alone - the home
//! view, select all, the middle double-click and the Escape that clears the
//! selection. Provenance: our own keyboard layer over `panes::shortcuts`;
//! the key set follows the behaviour of other desktop CAD programs, no code.

use egui::{Id, Key, Modifiers, PointerButton, Ui};

use crate::state::{CommandKind, GeoPick, State};

/// The home view: isometric, then fit the document. The one action behind
/// the Home key, the middle double-click and the `view.home` menu row.
pub(crate) fn home(state: &mut State) {
    crate::actions::view_iso(state);
    crate::actions::frame_all(state);
}

/// Ctrl+A has an effect only while picking is on: a face, edge or vertex
/// mode, on a page where the view takes picks.
pub(crate) fn select_all_live(state: &State) -> bool {
    state.geo_pick != GeoPick::Model && !crate::interact::op_pick_locked(state)
}

/// Select every pickable item of the pick mode (the Geometry page button's
/// action). With picking off it does nothing and queues nothing.
pub(crate) fn select_all(state: &mut State) {
    if select_all_live(state) {
        crate::geo_pick_toggle::select_all(state);
    }
}

fn wanted_id() -> Id {
    Id::NULL.with("camcraft-escape-wanted-at-frame-start")
}

fn focused_id() -> Id {
    Id::NULL.with("camcraft-field-focused-at-frame-end")
}

/// Frame start: remember whether a menu, popup or modal owns Escape (egui
/// closes a popup without consuming the key, so the end of the frame cannot
/// tell), and take the middle double-click of the view. A focused field is
/// read at the end of the frame before: egui drops focus at the start of the
/// frame in which Escape arrives.
pub(in crate::egui_app) fn early(ui: &Ui, state: &mut State) {
    let ctx = ui.ctx();
    let wanted = state.display_menu_open
        || state.ribbon_more.is_some()
        || state.ribbon_view_open
        || state.ribbon_theme_open
        || state.ribbon_recent_open.is_some()
        || egui::Popup::is_any_open(ctx)
        || ctx.memory(|m| m.top_modal_layer().is_some());
    ctx.data_mut(|d| d.insert_temp(wanted_id(), wanted));
    let (double, pos) = ui.input(|i| {
        (i.pointer.button_double_clicked(PointerButton::Middle), i.pointer.interact_pos().or_else(|| i.pointer.hover_pos()))
    });
    if double
        && let Some(p) = pos
        && state.viewport_hot
        && crate::interact::inside_viewport(state, [p.x, p.y])
    {
        home(state);
    }
}

/// Frame end, after every dialog, drag and tool took its turn: an Escape that
/// nobody took clears the viewport selection, as a click on empty space does.
pub(in crate::egui_app) fn late(ui: &Ui, state: &mut State) {
    let ctx = ui.ctx();
    let field_had_focus = ctx.data(|d| d.get_temp::<bool>(focused_id())).unwrap_or(false);
    // Read the focus first: a lock inside `data_mut` would deadlock the context.
    let focused_now = ctx.memory(|m| m.focused().is_some());
    ctx.data_mut(|d| d.insert_temp(focused_id(), focused_now));
    let wanted = field_had_focus || ctx.data(|d| d.get_temp::<bool>(wanted_id())).unwrap_or(true);
    if wanted || !ui.input(|i| i.key_pressed(Key::Escape) && i.modifiers == Modifiers::NONE) {
        return;
    }
    // A page that swallows viewport clicks keeps its selection (#1514).
    if !state.has_selection() || crate::interact::op_pick_locked(state) {
        return;
    }
    // Not `remember_selection_for_undo`: Escape must not make the next Undo take back a selection.
    *state.status = String::from("selection cleared");
    state.pending.push_back(CommandKind::Select(None));
}
