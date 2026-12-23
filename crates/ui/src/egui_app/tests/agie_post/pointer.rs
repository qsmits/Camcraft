//! Flow slice 52f: the Agie road with real pointer clicks at the owner's
//! screen size (1366 x 768): "Switch post" on the Setup home and the CCB030
//! entry of the quality dropdown. A pointer click hits only what is on top
//! at that point, so a covered widget fails here (an accesskit click would
//! not). Before each click the test names the layer at the click point.
//! Gate map: covers ui::egui_app::agie_ask and ui::egui_app::pages_post.
//! Provenance: our own test over the built-in wire machine; no vendor material.

use egui::accesskit::Role;

use super::super::{CommandKind, Harness, Queryable, ShellUi, UiTarget, Vec2, frame};
use crate::egui_app::agie_ask::NOT_CHOSEN;
use crate::state::SetupPage;
use camcraft_app::posting::{self, agie};
use camcraft_app::schema::PostRef;

type H = Harness<'static, ShellUi>;

/// The quality dropdown before a choice.
fn combo(n: &egui_kittest::kittest::AccessKitNode<'_>) -> bool {
    n.role() == Role::ComboBox && n.value().as_deref() == Some(NOT_CHOSEN)
}

/// The layer on top at the centre of `rect`, and the layer that the
/// Properties page is drawn on (the first node's), for the failure text.
fn on_top(h: &H, rect: egui::Rect) -> String {
    format!("{:?} at {:?}", h.ctx.layer_id_at(rect.center()), rect.center())
}

#[test]
fn switch_post_and_the_quality_entry_take_a_pointer_click_at_1366_by_768() {
    let mut sh = ShellUi::blank();
    sh.state.session_prefs.library.default_machine = Some(posting::builtin_path("AGIECUT Classic 2S (template)"));
    let mut h: H = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    h.run_steps(3);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::NewDocument);
    st.run(CommandKind::ClearMachine);
    st.run(CommandKind::SelectPostNamed("Fanuc".into()));
    st.run(CommandKind::LoadBuiltinMachine("AGIECUT Classic 2S (template)".into()));
    st.setup_groups.all = true;
    let name = camcraft_app::setup::active(&st.world).unwrap_or_default();
    crate::actions::target(st, UiTarget::SetupNode(name, SetupPage::Settings));
    h.run_steps(4);

    h.get_by_label("Switch post").scroll_to_me();
    // Click only when the scrolled page stands still.
    h.run_steps(12);
    let at = on_top(&h, h.get_by_label("Switch post").rect());
    h.get_by_label("Switch post").click();
    h.run_steps(4);
    let post = camcraft_app::setup_mount::post_of(&h.state().state.world, camcraft_app::setup::active(&h.state().state.world).as_deref());
    assert_eq!(post, PostRef::Named(agie::POST.into()), "the pointer click on Switch post: {at}");

    h.get_by(combo).scroll_to_me();
    h.run_steps(12);
    let at = on_top(&h, h.get_by(combo).rect());
    h.get_by(combo).click();
    h.run_steps(4);
    let words = agie::quality_words(agie::Quality::Ccb030);
    let entry = h.query_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(words.as_str())).map(|n| n.rect());
    let entry = entry.unwrap_or_else(|| panic!("the list did not open on a pointer click at the dropdown: {at}"));
    let at = on_top(&h, entry);
    h.get_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(words.as_str())).click();
    h.run_steps(3);
    h.state_mut().state.drain_actions();
    h.run_steps(3);
    let m = camcraft_app::setup_mount::machine_of(&h.state().state.world, camcraft_app::setup::active(&h.state().state.world).as_deref()).1;
    let rows = m.and_then(|m| m.edm).map(|e| e.conditions).unwrap_or_default();
    assert_eq!(rows, [agie::condition_for(agie::Quality::Ccb030)], "the pointer click on the CCB030 entry: {at}");
}

