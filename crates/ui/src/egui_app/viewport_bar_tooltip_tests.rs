//! Gate map: covers ui::egui_app::viewport_bar.
//! Viewport bar label and tooltip tests (#2914); the kit bar shows the tooltips (#5892).
//! Provenance: our own tests over our own bar.

use super::*;
use crate::state::{DisplayMode, DragMode, State};
use crate::viewport::ProjectionMode;

#[test]
fn nav_buttons_have_distinct_labels_and_descriptive_tooltips() {
    let mut state = State::new();
    assert_eq!(NAVS.len(), NAV_COUNT);
    let mut seen = std::collections::HashSet::new();
    for &kind in &NAVS {
        let lab = label(kind);
        assert!(!lab.is_empty(), "label for {:?} must not be empty", kind);
        assert!(seen.insert(lab), "label {lab:?} of {kind:?} is used by two buttons");
        // The names of other controls in the window: a bar button must not
        // take one of them, or a query by name finds two nodes (#2914).
        for taken in ["Show all toolpaths", "Projection", "Wireframe", crate::egui_app::display_menu::GROUP_MODE] {
            assert_ne!(lab, taken, "the {kind:?} button takes the name of another control");
        }
        let tip = tooltip(kind, &state);
        assert!(!tip.is_empty(), "tooltip for {:?} must not be empty", kind);
    }

    // Toggle states reflect in tooltips:
    // Wireframe toggle
    state.display = DisplayMode::ShadedEdges;
    assert!(tooltip(Nav::Wire, &state).contains("shaded with edges"));
    state.display = DisplayMode::Wireframe;
    assert!(tooltip(Nav::Wire, &state).contains("wireframe"));

    // Display menu toggle
    state.display_menu_open = false;
    assert!(tooltip(Nav::Display, &state).contains("closed"));
    state.display_menu_open = true;
    assert!(tooltip(Nav::Display, &state).contains("open"));

    // Toolpaths toggle
    state.show_all_paths = false;
    assert!(tooltip(Nav::Paths, &state).contains("off"));
    state.show_all_paths = true;
    assert!(tooltip(Nav::Paths, &state).contains("on"));

    // World axes toggle
    state.show_world_axes = false;
    assert!(tooltip(Nav::Axes, &state).contains("off"));
    state.show_world_axes = true;
    assert!(tooltip(Nav::Axes, &state).contains("on"));

    // Pick through toggle
    state.pick_through = false;
    assert!(tooltip(Nav::PickThrough, &state).contains("off"));
    state.pick_through = true;
    assert!(tooltip(Nav::PickThrough, &state).contains("on"));

    // Move handles toggle
    state.move_handles = false;
    assert!(tooltip(Nav::Move, &state).contains("off"));
    state.move_handles = true;
    assert!(tooltip(Nav::Move, &state).contains("on"));

    // Rotate handles toggle
    state.rotate_handles = false;
    assert!(tooltip(Nav::Rotate, &state).contains("off"));
    state.rotate_handles = true;
    assert!(tooltip(Nav::Rotate, &state).contains("on"));

    // Projection toggle
    state.cam.projection = ProjectionMode::Perspective;
    assert!(tooltip(Nav::Projection, &state).contains("perspective"));
    state.cam.projection = ProjectionMode::Orthographic;
    assert!(tooltip(Nav::Projection, &state).contains("orthographic"));

    // Nav tools
    state.nav_tool = None;
    assert!(tooltip(Nav::Orbit, &state).contains("click to latch"));
    assert!(tooltip(Nav::Pan, &state).contains("click to latch"));
    assert!(tooltip(Nav::Zoom, &state).contains("click to latch"));
    state.nav_tool = Some(DragMode::Orbit);
    assert!(tooltip(Nav::Orbit, &state).contains("active"));
    state.nav_tool = Some(DragMode::Pan);
    assert!(tooltip(Nav::Pan, &state).contains("active"));
    state.nav_tool = Some(DragMode::Zoom);
    assert!(tooltip(Nav::Zoom, &state).contains("active"));
}

/// #5892: each kind explains its action in its tooltip, which the kit bar
/// shows on hover, as the old pill did.
#[test]
fn every_kind_explains_its_action_in_its_tooltip() {
    let expected = [
        (Nav::Frame, "Fit the whole document in the view."),
        (Nav::Iso, "Look at the model from an isometric angle."),
        (Nav::Wire, "Switch between shaded edges and wireframe."),
        (Nav::Display, "Open or close the menu of display modes and graphics."),
        (Nav::Paths, "Show or hide all cached toolpaths."),
        (Nav::Orbit, "Drag to turn the camera around the model."),
        (Nav::Pan, "Drag to move the view sideways."),
        (Nav::Zoom, "Drag to move the camera closer or farther."),
        (Nav::Front, "Look at the model from the front."),
        (Nav::Back, "Look at the model from the back."),
        (Nav::Left, "Look at the model from the left."),
        (Nav::Right, "Look at the model from the right."),
        (Nav::Top, "Look down at the model from above."),
        (Nav::Bottom, "Look up at the model from below."),
        (Nav::Generate, "Generate the selected operation's toolpath"),
        (Nav::Simulate, "Simulate the tool moves"),
        (Nav::Post, "Post the NC program"),
    ];
    for (kind, action) in expected {
        assert!(tooltip(kind, &State::new()).contains(action), "{kind:?}");
    }
}
