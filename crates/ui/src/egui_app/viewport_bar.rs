//! The viewport's bottom navigation bar: what each button is (`Nav`), what it
//! does (`act`) and when it is lit (`is_active`). Since #5892 the bar itself
//! (its card, buttons, More menu and context menu) is the SolidCraft kit's
//! `nav_bar`, hosted in `viewport_navbar`; its icons are masters of
//! `layout/kit_nav_icons.rs`. The Move / Rotate controls strip stays here
//! (`controls`): the kit has no slot for typed entry fields.
//!
//! Provenance: the floating button bar of interactive 3D CAD viewports,
//! written from published CAD practice - no vendor material.
//!
//! Each button keeps its effect: `Frame` is a queued command, the toggles are
//! direct view-state writes (the camera's immediate-mode exemption).

use crate::actions;
use crate::state::{DisplayMode, DragMode, State};
use crate::viewport::ProjectionMode;

/// The row under the bar that holds the hint line (#5231, revD slice 5):
/// the bar rests on top of it.
pub(crate) const HINT_ROW: f32 = 18.0;
/// The Move / Rotate controls row is wider than the bar; its card grows to
/// it (the pane's width is the limit).
const CTRL_W: f32 = 340.0;
const CTRL_H: f32 = 52.0;
const ROW_GAP: f32 = 4.0;
const PAD: f32 = 6.0;
/// The accessible name of the bar (a toolbar node over the kit's buttons).
pub(crate) const PILL_LABEL: &str = "Navigation bar";

/// Camera buttons (#1198 follow-up): the projection is a direct
/// view-state write like the display-mode toggle; the orbit / pan /
/// zoom tools latch the drag onto that mode and leave the shortcut to
/// the vertex (a tool latched is a tool any drag obeys). View state
/// like the camera - never commands, never saved.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Nav {
    /// Reframe the whole document - the F key's button twin.
    Frame,
    /// The house isometric, yaw 0.9 / pitch 0.5.
    Iso,
    /// Wireframe on and off: one press gives the hidden-line wireframe from
    /// each mode, the next gives shaded with edges (the Display menu has
    /// the four modes).
    Wire,
    /// Open or close the Display menu (#2818, `display_menu`): display
    /// mode, Look at and graphics.
    Display,
    /// Draw every cached path, not just the selected op's.
    Paths,
    /// The dimmed world origin axes. No pill button since #5497: the Display
    /// menu has its row ("Origin axes"); the kind keeps its act and label.
    #[cfg_attr(not(test), allow(dead_code))]
    Axes,
    /// Viewport picks may reach the far side of the part (#692). Off by
    /// default; when on, a click sends `through: true`.
    PickThrough,
    /// Move mode (#1198 b): the selected part wears axis handles whose
    /// balls drag it. Off by default.
    Move,
    /// Rotate mode (#2047): the selected part wears turn rings that turn
    /// it about an axis through its centre. Off by default.
    Rotate,
    /// Perspective <-> Orthographic, the View door's radios' twin. No pill
    /// button since #5497: the Display menu has the two radios.
    #[cfg_attr(not(test), allow(dead_code))]
    Projection,
    /// Latch the drag onto the orbit tool whatever the button.
    Orbit,
    /// Latch the drag onto the pan tool whatever the button.
    Pan,
    /// Latch the drag onto the zoom tool whatever the button.
    Zoom,
    /// #5892: the six standard views, looking at the model from that side
    /// (`viewport_toolbar::view_dir`): front, back, left, right, top, bottom.
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    /// #5892: job commands a person may put on the bar: each one is the
    /// ribbon's command (Generate, Simulate, Post).
    Generate,
    Simulate,
    Post,
}

/// The other toggles live in the Display menu (`display_menu`): rows of
/// its "Tools" group. World axes and projection are menu rows already.
pub(crate) const MENU_TOOLS: [Nav; 6] =
    [Nav::Move, Nav::Rotate, Nav::PickThrough, Nav::Orbit, Nav::Pan, Nav::Zoom];

/// Every button kind, with its act and glyph. `NAV_COUNT` is its length.
#[cfg(test)]
pub(crate) const NAV_COUNT: usize = 22;
#[cfg(test)]
pub(crate) const NAVS: [Nav; NAV_COUNT] = [
    Nav::Frame,
    Nav::Iso,
    Nav::Wire,
    Nav::Display,
    Nav::Paths,
    Nav::Axes,
    Nav::PickThrough,
    Nav::Move,
    Nav::Rotate,
    Nav::Projection,
    Nav::Orbit,
    Nav::Pan,
    Nav::Zoom,
    Nav::Front,
    Nav::Back,
    Nav::Left,
    Nav::Right,
    Nav::Top,
    Nav::Bottom,
    Nav::Generate,
    Nav::Simulate,
    Nav::Post,
];

/// The bar's rect on `pane` for the person's `items` (the kit's measured
/// row): resting above the hint row, centred. A pane too narrow for any
/// button, or a hidden bar, gives the empty rect where the bar would stand.
#[must_use]
pub(crate) fn bar_rect_for(pane: egui::Rect, items: Option<&[Nav]>) -> egui::Rect {
    super::viewport_navbar::bar_rect(pane, items)
}

/// `bar_rect_for` the default set.
#[cfg(test)]
#[must_use]
pub(crate) fn bar_rect(pane: egui::Rect) -> egui::Rect {
    bar_rect_for(pane, Some(&super::viewport_toolbar::DEFAULT))
}

/// The card of the Move / Rotate controls row, above the bar when `expanded`
/// (else the bar itself), as wide as the row and never past the pane.
#[must_use]
pub(crate) fn panel_rect_for(pane: egui::Rect, expanded: bool, items: Option<&[Nav]>) -> egui::Rect {
    let base = bar_rect_for(pane, items);
    if !expanded {
        return base;
    }
    let w = CTRL_W.min(pane.width() - 2.0 * PAD).max(base.width());
    let (x0, x1) = (base.center().x - w * 0.5, base.center().x + w * 0.5);
    egui::Rect::from_min_max(egui::pos2(x0, base.min.y - CTRL_H - ROW_GAP), egui::pos2(x1, base.max.y))
}

/// `panel_rect_for` the default set.
#[must_use]
pub(crate) fn panel_rect(pane: egui::Rect, expanded: bool) -> egui::Rect {
    panel_rect_for(pane, expanded, Some(&super::viewport_toolbar::DEFAULT))
}

/// The card behind the controls row: the top of the expanded `panel`.
#[must_use]
pub(crate) fn controls_card(panel: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_size(panel.min, egui::vec2(panel.width(), CTRL_H + 2.0 * PAD))
}

/// The inner strip inside an expanded panel that holds the axis, typed value
/// and snap step controls.
#[must_use]
pub(crate) fn controls_rect(panel: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(panel.min.x + PAD, panel.min.y + PAD),
        egui::vec2((panel.width() - 2.0 * PAD).max(1.0), CTRL_H),
    )
}

/// The buttons' effects, once each. `FrameAll` is a queued command like the
/// F key's; the toggles are direct view-state writes exactly as panes.rs
/// flips them (never commands - the camera's exemption).
pub(crate) fn act(state: &mut State, kind: Nav) {
    match kind {
        Nav::Frame => actions::frame_all(state),
        Nav::Iso => actions::view_iso(state),
        Nav::Wire => {
            state.display = match state.display {
                m if m.is_wireframe() => DisplayMode::ShadedEdges,
                _ => DisplayMode::Wireframe,
            };
            state.persist_view();
        }
        Nav::Display => state.display_menu_open = !state.display_menu_open,
        Nav::Paths => state.toggle_all_toolpaths(),
        Nav::Axes => state.show_world_axes = !state.show_world_axes,
        Nav::PickThrough => {
            state.pick_through = !state.pick_through;
            state.status = pick_through_label(state.pick_through).to_string();
        }
        Nav::Move => {
            state.move_handles = !state.move_handles;
            // Leaving Move mode drops a drag in flight - nothing queued.
            // One gizmo shows both kinds of handle (#2624).
            crate::move_drag::cancel(state);
            crate::turn_drag::cancel(state);
            state.rotate_handles = state.move_handles;
            state.status = move_label(state.move_handles).to_string();
        }
        Nav::Rotate => {
            if state.move_handles {
                // The legacy shortcut chooses a value, never hides a ring.
                state.handle_bar.turn_value = true;
                return;
            }
            state.rotate_handles = !state.rotate_handles;
            crate::move_drag::cancel(state);
            crate::turn_drag::cancel(state);
            state.move_handles &= !state.rotate_handles;
            state.status = rotate_label(state.rotate_handles).to_string();
        }
        Nav::Projection => {
            state.cam.projection = match state.cam.projection {
                ProjectionMode::Perspective => ProjectionMode::Orthographic,
                ProjectionMode::Orthographic => ProjectionMode::Perspective,
            };
            state.status = projection_label(state.cam.projection).to_string();
        }
        Nav::Front | Nav::Back | Nav::Left | Nav::Right | Nav::Top | Nav::Bottom => {
            if let Some(d) = super::viewport_toolbar::view_dir(kind) {
                actions::orient_view(state, d);
            }
        }
        // The ribbon's own command (`viewport_toolbar::press` is the door).
        Nav::Generate | Nav::Simulate | Nav::Post => super::viewport_toolbar::press(state, kind),
        Nav::Orbit | Nav::Pan | Nav::Zoom => {
            let wanted = match kind {
                Nav::Orbit => DragMode::Orbit,
                Nav::Pan => DragMode::Pan,
                _ => DragMode::Zoom,
            };
            state.nav_tool = if state.nav_tool == Some(wanted) {
                None
            } else {
                Some(wanted)
            };
            state.status = state
                .nav_tool
                .map_or_else(|| NAV_TOOL_CLEAR.to_string(), |t| nav_tool_label(t).to_string());
        }
    }
}

/// True when the button's switch is on: the pill paints it lit, and the
/// Display menu's row of the same kind shows it checked.
#[must_use]
pub(crate) fn is_active(state: &State, kind: Nav) -> bool {
    match kind {
        Nav::Frame | Nav::Iso | Nav::Generate | Nav::Post => false,
        Nav::Front | Nav::Back | Nav::Left | Nav::Right | Nav::Top | Nav::Bottom => false,
        Nav::Simulate => state.sim.is_some(),
        Nav::Wire => state.display.is_wireframe(),
        Nav::Display => state.display_menu_open,
        Nav::Paths => state.show_all_paths,
        Nav::Axes => state.show_world_axes,
        Nav::PickThrough => state.pick_through,
        Nav::Move => state.move_handles,
        Nav::Rotate => state.rotate_handles,
        Nav::Projection => state.cam.projection == ProjectionMode::Orthographic,
        Nav::Orbit => state.nav_tool == Some(DragMode::Orbit),
        Nav::Pan => state.nav_tool == Some(DragMode::Pan),
        Nav::Zoom => state.nav_tool == Some(DragMode::Zoom),
    }
}

#[cfg(test)]
#[path = "viewport_bar_tests.rs"]
mod tests;

#[path = "viewport_bar_controls.rs"]
pub(crate) mod controls;

pub(crate) use controls::HandleBarState;

#[path = "viewport_bar_text.rs"]
pub(crate) mod text;

pub(crate) use text::*;
