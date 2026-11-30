//! Pending numeric placement edits commit before the profile action.
//! Provenance: our own UI command and undo tests.

use super::*;

#[test]
fn place_profile_commits_pending_numeric_text_on_direct_click() {
    let mut h = stock_only();
    h.state_mut().state.ui_target = UiTarget::Stock;
    place(&mut h, bytes("plate.dxf", Some(4)), None);
    h.run();
    let bounds = h
        .get_by_role_and_label(egui::accesskit::Role::Label, "Profile X")
        .rect();
    let x_field = h
        .query_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|n| (n.rect().center().y - bounds.center().y).abs() < 3.0)
        .expect("Profile X numeric field");
    x_field.click();
    h.run();
    let bounds = h
        .get_by_role_and_label(egui::accesskit::Role::Label, "Profile X")
        .rect();
    h.query_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|n| (n.rect().center().y - bounds.center().y).abs() < 3.0)
        .expect("Profile X numeric field")
        .type_text("1.5");
    h.run_steps(2);
    let at = |h: &Harness<'static, ShellUi>| {
        let w = &h.state().state.world;
        sketch::find(w, "plate")
            .and_then(|(e, _)| model::transform_of(w, &e))
            .and_then(sketch::face_placement)
    };
    assert_eq!(at(&h), Some((0.0, 0.0, 0.0)), "typing waits for numeric commit");
    h.get_by_label("Place profile").click();
    h.run();
    assert_eq!(at(&h), Some((1.5, 0.0, 0.0)), "Place profile uses the pending text");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert_eq!(at(&h), Some((0.0, 0.0, 0.0)), "one undo restores the placement");
}
