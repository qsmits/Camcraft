//! Flow v2 4.1: "New setup…" asks one thing, and the next clamping starts with
//! the stock as the setup before leaves it, the next free work offset, and an
//! open work zero. The Browser row of a setup has the icon of its machine kind
//! and its machine, and a folded one the worst state of its operations.
//! Gate map: covers ui::egui_app::machine_mode_prompt, ui::egui_app::browser_tree, ui::op_elsewhere.
//! Provenance: our own tests over our own egui shell.

use camcraft_app::machine::Kind;
use camcraft_app::{setup, setup_mount};

use super::*;
use crate::egui_app::browser_tree::{browser_rows, setup_state};
use crate::egui_app::icons::Icon;
use crate::egui_app::machine_mode_prompt::new_setup_prompt::{OTHER, SAME};
use crate::egui_app::op_page::groups::Check;
use crate::egui_app::setup_home::checklist;

type H = Harness<'static, ShellUi>;

/// The seeded job in Setup1 on a mill, and "New setup…" of its menu open.
fn asked() -> H {
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, ShellUi::seeded());
    let state = &mut h.state_mut().state;
    state.run(CommandKind::CreateSetup { name: None, datum_from: None });
    state.run(CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    crate::actions::target(state, UiTarget::SetupNode("Setup1".into(), crate::state::SetupPage::Settings));
    h.run_steps(3);
    h.get_by_label(crate::egui_app::setup_home::MENU_NAME).click();
    h.run_steps(3);
    h.get_by_label("New setup\u{2026}").click();
    h.run_steps(3);
    h
}

#[test]
fn the_next_setup_on_the_same_machine_shows_what_is_not_confirmed() {
    let mut h = asked();
    let steps = h.state().state.history.done_len();
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_eq!((h.state().state.history.done_len(), setup::names(&h.state().state.world).len()), (steps, 1), "Cancel changes nothing");

    h.state_mut().state.machines_pane.ask_new_setup = true;
    h.run_steps(3);
    h.get_by_label(SAME).click();
    h.run_steps(3);
    let state = &h.state().state;
    assert_eq!(state.history.done_len(), steps + 1, "one undo step");
    assert_eq!(setup::active(&state.world).as_deref(), Some("Setup2"));
    assert_eq!(state.ui_target, UiTarget::SetupNode("Setup2".into(), crate::state::SetupPage::Settings), "its page is open");
    let ctx = Some("Setup2");
    assert_eq!(checklist::stock(state, ctx), (Check::Set, "As Setup1 leaves it".to_owned()));
    let (zero, words) = checklist::work_zero(state, ctx);
    assert_ne!(zero, Check::Set, "nobody placed its zero");
    assert!(words.starts_with("G55") && words.contains("not placed"), "{words}");
    assert_eq!(checklist::workholding(state, ctx).0, Check::None);
    assert!(state.status.contains("Its stock is as Setup1 leaves it."), "{}", *state.status);
    let shared = crate::egui_app::issues_card::rows::collect(state).into_iter().any(|r| r.cause.contains("both post"));
    assert!(!shared, "the offset is its own");
}

#[test]
fn the_next_setup_on_another_machine_shows_that_machine_in_its_row() {
    let mut h = asked();
    h.get_by_label(OTHER).click();
    h.run_steps(3);
    let state = &mut h.state_mut().state;
    let list = state.machines_pane.list.clone().expect("the catalogue");
    state.machines_pane.selected = list.iter().position(|e| e.name == "Lathe");
    state.machines_pane.browse.show_all();
    for slot in 0..crate::egui_app::machines_window::rows::GROUPS.len() {
        state.machines_pane.browse.set_open(slot, true);
    }
    h.run_steps(3);
    h.get_by_label(crate::egui_app::machines_window::pick::CREATE).click();
    h.run_steps(3);
    let state = &h.state().state;
    assert_eq!(setup_mount::kind_of_setup(&state.world, Some("Setup2")), Kind::Lathe, "{}", *state.status);
    assert_eq!(setup_mount::kind_of_setup(&state.world, Some("Setup1")), Kind::Mill);
    let (rows, _) = browser_rows(state);
    let row = |name: &str| rows.iter().find(|r| r.label == name).expect("the setup's row");
    assert_eq!((row("Setup1").icon, row("Setup2").icon), (Some(Icon::ToolEndMill), Some(Icon::ToolTurningInsert)));
    let machine = setup_mount::machine_label(&setup_mount::machine_of(&state.world, Some("Setup2")));
    assert_eq!(row("Setup2").subtitle, machine, "the machine alone");
}

/// A refused operation never hides in a folded setup: its word is the word of
/// the row, and "Show in Issues" opens the row of that operation.
#[test]
fn a_folded_setup_has_the_worst_state_of_its_operations() {
    let mut h = asked();
    h.state_mut().state.machines_pane.ask_new_setup = false;
    let word = |state: &State| {
        let (rows, _) = browser_rows(state);
        rows.into_iter().find(|r| r.label == "Setup1").and_then(|r| r.state).map(|s| (s.word, s.hover))
    };
    let state = &mut h.state_mut().state;
    assert_eq!(word(state), None, "an open setup shows its operations");
    state.set_setup_open("Setup1", false);
    assert_eq!(word(state), Some(("Refused", "Contour1".to_owned())));
    assert_eq!(setup_state::refused_op(state, "Setup1").as_deref(), Some("Contour1"));
    h.run_steps(3);
    h.get_by_label("Show Setup1 in Issues").click();
    h.run_steps(3);
    assert_eq!(h.state().state.ui_target, UiTarget::Operation("Contour1".into()));
    // Out of the program, it asks nothing.
    let state = &mut h.state_mut().state;
    state.run(CommandKind::SuppressOperation { name: "Contour1".into(), suppressed: true });
    assert_eq!(word(state), None);
}
