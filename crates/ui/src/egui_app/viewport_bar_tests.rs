//! The bottom bar's laws (#1198): the camera buttons, the ribbon size and
//! the combined Move and Rotate handles (#2624).
//! Provenance: our own tests over our own bar.
//! Gate map: covers ui::egui_app::viewport_bar.

use super::*;

#[test]
fn camera_buttons_flip_the_viewer_and_latch_a_tool() {
    // Projection: flips perspective <-> orthographic, the View
    // door's radios' true twin.
    let mut state = State::new();
    let p0 = state.cam.projection;
    act(&mut state, Nav::Projection);
    assert_ne!(state.cam.projection, p0, "the projection must flip");
    assert!(state.status.contains("orthographic"), "{:?}", state.status);
    act(&mut state, Nav::Projection);
    assert_eq!(state.cam.projection, p0, "one more press flips back");
    // The tool buttons latch once on and once off, and say so.
    for (nav, tool, word) in [
        (Nav::Orbit, DragMode::Orbit, "orbit"),
        (Nav::Pan, DragMode::Pan, "pan"),
        (Nav::Zoom, DragMode::Zoom, "zoom"),
    ] {
        let mut state = State::new();
        act(&mut state, nav);
        assert_eq!(state.nav_tool, Some(tool));
        assert!(state.status.contains(word), "{:?}", state.status);
        // Latching a different tool replaces the first.
        act(&mut state, if matches!(nav, Nav::Zoom) { Nav::Orbit } else { Nav::Zoom });
        assert_ne!(state.nav_tool, Some(tool));
        // The second press on the same tool latches off.
        act(&mut state, nav);
        assert_eq!(state.nav_tool, Some(tool));
        act(&mut state, nav);
        assert_eq!(state.nav_tool, None);
        assert_eq!(state.status, NAV_TOOL_CLEAR);
    }
}

/// #2818: the Display button opens and closes the menu and sits next to
/// the wireframe switch. The switch still gives wireframe in one press from
/// each of the four modes, and one more press gives the default mode.
#[test]
fn display_button_toggles_the_menu_and_wire_works_from_each_mode() {
    let mut state = State::new();
    act(&mut state, Nav::Display);
    assert!(state.display_menu_open);
    act(&mut state, Nav::Display);
    assert!(!state.display_menu_open);
    let at = |k: Nav| NAVS.iter().position(|n| *n == k);
    assert_eq!(at(Nav::Display), at(Nav::Wire).map(|i| i + 1));
    for mode in [DisplayMode::ShadedEdges, DisplayMode::Shaded, DisplayMode::ShadedHiddenEdges] {
        state.display = mode;
        act(&mut state, Nav::Wire);
        assert_eq!(state.display, DisplayMode::Wireframe, "from {mode:?}");
        act(&mut state, Nav::Wire);
        assert_eq!(state.display, DisplayMode::ShadedEdges);
    }
    // #2636: the see-through wireframe is a wireframe: one press leaves it.
    state.display = DisplayMode::WireframeSeeThrough;
    act(&mut state, Nav::Wire);
    assert_eq!(state.display, DisplayMode::ShadedEdges);
    assert!(state.pending.is_empty(), "view state, never a command");
}


/// #5497: every toggle that left the pill is a row of the Display menu and
/// keeps its effect (the row calls the button's own `act`).
#[test]
fn every_old_toggle_is_still_in_the_display_menu() {
    for kind in MENU_TOOLS {
        assert!(!label(kind).is_empty() && !tooltip(kind, &State::new()).is_empty());
        let mut state = State::new();
        assert!(!is_active(&state, kind));
        act(&mut state, kind);
        assert!(is_active(&state, kind), "{kind:?} turns on");
    }
}

#[test]
fn move_gizmo_shows_arrows_and_rings_together() {
    let mut state = State::new();
    act(&mut state, Nav::Rotate);
    assert!(state.rotate_handles && !state.move_handles);
    assert_eq!(state.status, rotate_label(true));
    act(&mut state, Nav::Move);
    assert!(state.move_handles && state.rotate_handles, "Move shows arrows and rings together");
    act(&mut state, Nav::Rotate);
    assert!(state.move_handles && state.rotate_handles, "Rotate keeps both handle sets while Move is on");
    assert!(state.handle_bar.turn_value, "Rotate selects the angle editor while Move is on");
    act(&mut state, Nav::Move);
    assert!(!state.move_handles && !state.rotate_handles, "Move off clears both handle sets");
    act(&mut state, Nav::Rotate);
    assert!(state.rotate_handles && !state.move_handles, "Rotate on puts Move off");
    act(&mut state, Nav::Rotate);
    assert!(!state.rotate_handles && !state.move_handles);
    assert_eq!(state.status, rotate_label(false));
    assert!(state.pending.is_empty(), "a mode is view state, never a command");
    // Rotate sits right after Move in the bar.
    let at = |k: Nav| NAVS.iter().position(|n| *n == k);
    assert_eq!(at(Nav::Rotate), at(Nav::Move).map(|i| i + 1));
}


#[test]
fn expanded_bar_contains_controls_without_touching_buttons() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 600.0));
    let base = bar_rect(pane);
    assert_eq!(panel_rect(pane, false), base);
    let panel = panel_rect(pane, true);
    assert!(panel.contains(base.min) && panel.contains(base.max));
    assert!(panel.min.y < base.min.y, "expanded bar grows upward");
    let ctrl = controls_rect(panel);
    assert!(panel.contains(ctrl.min) && panel.contains(ctrl.max));
    let hud = crate::egui_app::viewcube::Hud::new(pane).expect("room");
    for kind in super::super::viewport_toolbar::default_bar() {
        let btn = hud.nav_rect(kind);
        assert!(!ctrl.intersects(btn), "controls {ctrl:?} must not intersect nav button {btn:?}");
    }
    let ctx = egui::Context::default();
    let mut state = State::new();
    state.move_handles = true;
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        controls::draw(ui, &mut state, ctrl);
    });
    out.textures_delta.clear();
}

#[test]
fn typed_move_and_turn_respect_units_and_refuse_bad_input() {
    let mut state = State::new();
    let mesh = camcraft_app::geometry::cube(
        camcraft_app::geometry::Point3::new(0.0, 0.0, 0.0),
        camcraft_app::geometry::Point3::new(20.0, 20.0, 20.0),
    );
    state.history.execute(&state.world, camcraft_app::commands::ImportModel::from_mesh("part", mesh));
    state.pending.push_back(crate::state::CommandKind::Select(Some("part".into())));
    state.drain_actions();
    state.pending.push_back(crate::state::CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    state.drain_actions();
    state.history.mark_clean();
    // Typing 0.5 in inch mode moves 12.7 mm exactly along Z.
    state.handle_bar.axis = 2;
    state.handle_bar.move_draft = "0.5".into();
    controls::apply_move_text(&mut state);
    state.drain_actions();
    let e = camcraft_app::model::find_by_name(&state.world, "part").expect("part");
    let pos = camcraft_app::model::transform_of(&state.world, &e).unwrap_or_default().pos;
    assert!((pos.z - 12.7).abs() < 1e-12, "0.5 in = 12.7 mm, got {}", pos.z);
    assert!(state.history.is_dirty());
    // Zero and non-finite inputs queue nothing.
    state.history.mark_clean();
    state.handle_bar.move_draft = "0".into();
    controls::apply_move_text(&mut state);
    state.handle_bar.rotate_draft = "NaN".into();
    controls::apply_turn_text(&mut state);
    state.drain_actions();
    assert!(!state.history.is_dirty());
    assert!(state.status.contains("part not turned"), "{}", state.status);
}

#[path = "viewport_bar_tooltip_tests.rs"]
mod tooltip_tests;


/// #5892: the default bar is the kit's measured row: the default buttons then
/// Display, in order, centred, inside the pane and resting above the hint row.
#[test]
fn the_default_bar_is_the_kit_row_above_the_hint_row() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 600.0));
    let bar = bar_rect(pane);
    assert!((bar.center().x - pane.center().x).abs() < 1e-3, "the bar is centred");
    assert!(bar.max.y <= pane.max.y - HINT_ROW, "the bar leaves the hint line its row");
    let hud = crate::egui_app::viewcube::Hud::new(pane).expect("room");
    let mut want = super::super::viewport_toolbar::DEFAULT.to_vec();
    want.push(Nav::Display);
    let mut last = f32::MIN;
    for kind in want {
        let r = hud.nav_rect(kind);
        assert!(bar.contains_rect(r), "{kind:?} stands inside the bar");
        assert!(r.min.x > last, "{kind:?} follows the one before it");
        last = r.min.x;
    }
}

/// #5892: on a pane too narrow for the row the kit folds the last buttons into
/// More; Display stays reachable through it, and the bar never goes away.
#[test]
fn a_narrow_pane_folds_buttons_into_more_and_display_stays_reachable() {
    let pane = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(260.0, 640.0));
    let hud = crate::egui_app::viewcube::Hud::new(pane).expect("a 260 px pane has its bar");
    let layout = crate::egui_app::viewport_navbar::layout(pane, Some(&super::super::viewport_toolbar::DEFAULT));
    assert!(!layout.overflow.is_empty() && layout.more.is_positive(), "the last buttons fold into More");
    assert!(layout.rect.is_positive() && hud.bar.contains_rect(layout.more));
    let d = hud.nav_rect(Nav::Display);
    assert!(d != egui::Rect::ZERO, "Display is reached through More");
}

