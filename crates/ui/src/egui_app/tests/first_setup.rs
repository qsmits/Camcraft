//! #322's frame test: a new document has its first setup (flow slice 5),
//! reaches the Setups page from the browser and from the ribbon, and
//! "New setup" makes a second one that undo takes away again.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use super::*;

mod default_machine;

/// The window on a new document.
fn fresh_harness() -> Harness<'static, ShellUi> {
    Harness::builder()
        .with_size(Vec2::new(1280.0, 720.0))
        .build_ui_state(frame, ShellUi::fresh())
}

/// A window on a document that names no setup.
fn unnamed_harness() -> Harness<'static, ShellUi> {
    Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank())
}

#[test]
fn a_fresh_document_has_a_setup_and_reaches_the_setups_page() {
    let mut harness = fresh_harness();
    harness.run();
    let names = |h: &Harness<'static, ShellUi>| camcraft_app::setup::names(&h.state().state.world);
    assert_eq!(names(&harness), ["Setup1"], "a new document starts with a setup");
    assert!(!harness.state().state.history.can_undo(), "and with nothing to undo");

    let (rows, leaves) = panes::browser_rows(&harness.state().state);
    let row = leaves
        .iter()
        .position(|leaf| matches!(leaf, panes::Leaf::Setups))
        .expect("the browser shows Setups in a fresh document");
    assert_eq!(rows[row].label, "Setups");

    // The ribbon: a real click on the Setups cell opens the page.
    harness.get_by_role_and_label(egui::accesskit::Role::Button, "Setups").click();
    harness.run_steps(2);
    assert!(
        matches!(harness.state().state.ui_target, UiTarget::Setups),
        "the ribbon's Setups cell opens the Setups page (target {:?})",
        harness.state().state.ui_target
    );
    assert!(harness.query_by_label("Create first setup").is_none());

    // The page's button makes one more setup through the queue.
    harness.get_by_label("New setup").click();
    harness.run_steps(2);
    assert_eq!(names(&harness), ["Setup1", "Setup2"]);
    crate::actions::undo(&mut harness.state_mut().state);
    harness.run_steps(2);
    assert_eq!(names(&harness), ["Setup1"], "undo takes the second setup and keeps the first");
}
