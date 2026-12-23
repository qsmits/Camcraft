//! #6571: post selection and setup are in the Post process window, not in
//! Properties. Pins: the Browser's Post node opens the window for its
//! setup; the window holds the post picker and the post options;
//! Properties holds no post control; a close queues nothing.
//! Provenance: our own window law.

use super::*;
use crate::egui_app::post_process_window::TITLE;
use crate::state::SetupPage;

type H = Harness<'static, ShellUi>;

fn with_setup() -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::seeded());
    h.state_mut().state.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    h.run_steps(2);
    h
}

#[test]
fn the_window_is_closed_on_a_fresh_state() {
    let mut h = with_setup();
    h.run_steps(2);
    assert!(h.state().state.post_window.is_none());
    assert!(h.query_by_label("Skip pauses and homes").is_none());
}

#[test]
fn the_setup_post_node_opens_the_window_and_keeps_the_properties_subject() {
    let mut h = with_setup();
    let before = h.state().state.ui_target.clone();
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.run_steps(3);
    assert_eq!(h.state().state.post_window.as_deref(), Some("Setup1"));
    assert_eq!(h.state().state.ui_target, before, "Properties keeps its subject");
    assert!(h.query_by_label("A post for this setup only").is_some(), "the setup's post choice is in the window");
    assert!(h.query_all_by_label(crate::egui_app::pages::REFRESH_POSTS).count() >= 1, "the post picker is in the window");
    assert!(h.query_by_label("Skip pauses and homes").is_some());
}

#[test]
fn properties_shows_no_post_control_for_the_post_page() {
    let mut h = with_setup();
    h.state_mut().state.ui_target = UiTarget::SetupNode("Setup1".into(), SetupPage::Post);
    h.run_steps(3);
    assert!(h.query_by_label("Change Post").is_some(), "the Machine group names the post and opens the window");
    for control in ["Skip pauses and homes", "Load post (.cps)", "A post for this setup only", crate::egui_app::pages::REFRESH_POSTS] {
        assert!(h.query_by_label(control).is_none(), "{control:?} is not in Properties");
    }
}

#[test]
fn the_view_menu_door_opens_the_window_for_the_active_setup() {
    let mut h = with_setup();
    let setup = camcraft_app::setup::active(&h.state().state.world).unwrap_or_default();
    h.state_mut().state.open_post_window(&setup);
    h.run_steps(3);
    assert_eq!(h.state().state.post_window.as_deref(), Some(setup.as_str()));
}

#[test]
fn the_window_close_drops_it_and_queues_nothing() {
    let mut h = with_setup();
    h.state_mut().state.open_post_window("Setup1");
    h.run_steps(3);
    let queued = h.state().state.pending.len();
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().state.post_window.is_none());
    assert_eq!(h.state().state.pending.len(), queued);
    let _ = TITLE;
}

#[test]
fn a_pick_in_the_window_is_the_command_the_page_queued_before() {
    let mut h = with_setup();
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.run_steps(3);
    h.get_by_label("Skip pauses and homes").scroll_to_me();
    h.run_steps(10);
    h.get_by_label("Skip pauses and homes").click();
    h.run_steps(3);
    assert!(camcraft_app::posting::post_options(&h.state().state.world).skip_stops, "the switch reached the world");
}

/// The window law's layout check (#6571, was `layout_page_setup_post`): the
/// setup's post controls are in the window, none of them leaves the screen,
/// and the actions pass the #6191 fit rule.
#[test]
fn layout_window_post_setup() {
    let _g = snapshot_guard();
    let mut h = with_setup();
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.run_steps(3);
    let room = h.ctx.content_rect();
    for a in ["A post for this setup only", "Load post (.cps)", crate::egui_app::post_pick::SHOW_ALL_LABEL, "Skip pauses and homes", crate::egui_app::setup_post_page::OWN_OPTIONS] {
        assert!(h.query_all_by_label(a).next().is_some(), "Post process window: no widget labelled {a:?}");
    }
    // #3996: the Agie inspection section is Agie-only; this setup mounts no Agie machine.
    assert!(h.query_by_label_contains("Agie nominal inspection").is_none(), "no Agie section on a non-Agie setup");
    super::fit_rule::assert_reachable(
        &mut h,
        "Post process window",
        room,
        &["Load post (.cps)", crate::egui_app::post_pick::SHOW_ALL_LABEL, "Skip pauses and homes"],
    );
}

/// Owner, 21 Dec: the close button at the right end of the footer closes
/// the window, as in the Machines and Tool library windows. Flow slice 27b:
/// the page is in the Post window, whose footer ends with Cancel, Apply and
/// Post; Cancel closes it and the page forgets its setup.
#[test]
fn the_footer_close_closes_the_window() {
    let mut h = with_setup();
    h.state_mut().state.open_post_window("Setup1");
    h.run_steps(3);
    use egui_kittest::kittest::NodeT;
    let win = h.query_all_by_role(egui::accesskit::Role::Window).find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("Post"))).map(|n| n.rect()).expect("the window");
    let close = h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Cancel").find(|n| win.contains_rect(n.rect())).expect("Cancel in the footer");
    close.click();
    h.run_steps(3);
    assert!(h.state().state.post_dialog.is_none(), "the window closed");
    assert!(h.state().state.post_window.is_none(), "the page forgot its setup");
}

/// The walk of 22 Dec: the window of the post's settings also posts. Flow
/// slice 27b: it is the Post process page of the Post window, so its footer
/// "Post..." is the Post window's own, and the other pages are one click away.
#[test]
fn the_footer_post_opens_the_post_dialog() {
    let mut h = with_setup();
    h.state_mut().state.open_post_window("Setup1");
    h.run_steps(3);
    use egui_kittest::kittest::NodeT;
    let dlg = h.state().state.post_dialog.as_ref().map(|d| d.tab);
    assert_eq!(dlg, Some(crate::egui_app::post_dialog::PostDialogTab::Process), "the Post window opens at the page");
    let win = h.query_all_by_role(egui::accesskit::Role::Window).find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("Post"))).map(|n| n.rect()).expect("the window");
    assert!(h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Post\u{2026}").any(|n| win.contains_rect(n.rect())), "Post... in the footer");
    assert!(h.query_all_by_label("Settings").next().is_some() && h.query_all_by_label(TITLE).next().is_some(), "the page row");
}

/// Flow slice 27b: a pick on the page is applied at once, and the window's
/// draft follows it, so Apply on the Settings page does not undo the pick.
#[test]
fn a_pick_on_the_page_survives_apply_on_the_settings_page() {
    let mut h = with_setup();
    crate::actions::target(&mut h.state_mut().state, UiTarget::SetupNode("Setup1".into(), SetupPage::Post));
    h.run_steps(3);
    h.get_by_label("Skip pauses and homes").scroll_to_me();
    h.run_steps(10);
    h.get_by_label("Skip pauses and homes").click();
    h.run_steps(4);
    let skip = |h: &H| camcraft_app::setup_post_options::of(&h.state().state.world, Some("Setup1")).skip_stops
        || camcraft_app::posting::post_options(&h.state().state.world).skip_stops;
    assert!(skip(&h), "the pick reached the document");
    if let Some(d) = h.state_mut().state.post_dialog.as_mut() {
        d.tab = crate::egui_app::post_dialog::PostDialogTab::Settings;
    }
    h.run_steps(3);
    use egui_kittest::kittest::NodeT;
    let win = h.query_all_by_role(egui::accesskit::Role::Window).find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("Post"))).map(|n| n.rect()).expect("the window");
    let Some(apply) = h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Apply").find(|n| win.contains_rect(n.rect())) else { panic!("Apply in the footer") };
    apply.click();
    h.run_steps(4);
    assert!(skip(&h), "Apply keeps the pick");
}

/// The merge rule: a field that the user did not change takes the new
/// value of the document; a field that the user changed keeps it.
#[test]
fn the_draft_takes_a_pick_and_keeps_a_typed_value() {
    use crate::egui_app::post_dialog::PostDialogState;
    use crate::egui_app::post_dialog_tabs::process::merge;
    let h = with_setup();
    let base = PostDialogState::open(&h.state().state);
    let mut fresh = base.clone();
    fresh.options.skip_stops = !base.options.skip_stops;
    fresh.program_number = "77".into();
    let mut untouched = base.clone();
    merge(&mut untouched, &base, fresh.clone());
    assert_eq!(untouched.options, fresh.options, "an untouched draft follows the document");
    assert_eq!(untouched.program_number, "77", "the number typed on the Post process page reaches the draft");
    let mut typed = base.clone();
    typed.options.smoothing = !base.options.smoothing;
    typed.program_number = "12".into();
    let kept = typed.options;
    merge(&mut typed, &base, fresh);
    assert_eq!(typed.options, kept, "a value that the user changed in the window stays");
    assert_eq!(typed.program_number, "12", "a number typed on the Settings page stays");
}

/// Post of the ribbon names no setup: the Post process page is about the
/// active one, and never says that the document has no setups.
#[test]
fn the_ribbon_post_shows_the_post_of_the_active_setup() {
    let mut h = with_setup();
    crate::actions::post_program(&mut h.state_mut().state);
    h.run_steps(3);
    if let Some(d) = h.state_mut().state.post_dialog.as_mut() {
        d.tab = crate::egui_app::post_dialog::PostDialogTab::Process;
    }
    h.run_steps(3);
    assert!(h.query_by_label("A post for this setup only").is_some(), "the active setup's choice");
    assert!(h.query_by_label_contains("document without setups").is_none());
}
