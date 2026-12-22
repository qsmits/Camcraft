//! Flow v2 4.5: with more than one setup a row says which one it is about, the
//! rows of one rank stand in the order of the setups, and a click on a row
//! selects its operation and so makes its setup active.
//! Gate map: covers ui::egui_app::issues_card (of_setup, rows).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use super::*;

fn run(state: &mut State, k: CommandKind) {
    state.run(k);
}

/// Contour1 in Setup1, a copy of it in Setup2 on a lathe: both are refused.
fn two(h: &mut H) {
    let state = &mut h.state_mut().state;
    run(state, CommandKind::CreateSetup { name: None, datum_from: None });
    crate::actions::copy_operation(state, "Contour1");
    run(state, CommandKind::CreateSetup { name: None, datum_from: Some("Setup1".into()) });
    state.paste_operation_into(Some("Setup2"));
    state.drain_actions();
    run(state, CommandKind::ActivateSetup(Some("Setup2".into())));
    run(state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    state.settle();
    h.run_steps(3);
}

#[test]
fn a_row_names_its_setup_when_there_are_two() {
    let mut h = seeded();
    let alone = rows_of(&h);
    assert!(alone.iter().all(|r| r.say.setup.is_none()), "one setup needs no name");
    two(&mut h);
    let rows = rows_of(&h);
    for r in rows.iter().filter(|r| r.operation().is_some()) {
        let op = model::find_by_name(&h.state().state.world, r.operation().unwrap_or_default()).expect("the operation");
        let own = camcraft_app::program_entry::effective_setup(&h.state().state.world, &op).expect("its setup");
        assert!(r.subtitle().starts_with(&format!("{own} \u{b7} ")), "{} | {}", r.title(), r.subtitle());
    }
    // A title that starts with the setup says it once.
    for r in rows.iter().filter(|r| r.title().starts_with("Setup")) {
        assert!(!r.subtitle().starts_with("Setup"), "{} | {}", r.title(), r.subtitle());
    }
    // The rows of one rank keep the order of the setups.
    let stops: Vec<String> = rows.iter().filter(|r| r.say.stops).filter_map(|r| r.say.setup.clone()).collect();
    let mut sorted = stops.clone();
    sorted.sort();
    assert!(stops.len() >= 2, "{rows:?}");
    assert_eq!(stops, sorted);
}

#[test]
fn a_click_on_a_row_makes_its_setup_active() {
    let mut h = seeded();
    two(&mut h);
    run(&mut h.state_mut().state, CommandKind::ActivateSetup(Some("Setup2".into())));
    let steps = h.state().state.history.done_len();
    open_card(&mut h);
    let title = rows_of(&h).into_iter().find(|r| r.operation() == Some("Contour1")).map(|r| r.title().to_owned()).expect("its row");
    h.get_by_label(&title).click();
    h.run_steps(4);
    let state = &h.state().state;
    assert_eq!(camcraft_app::setup::active(&state.world).as_deref(), Some("Setup1"));
    assert_eq!(state.ui_target, UiTarget::Operation("Contour1".into()));
    assert_eq!(state.history.done_len(), steps, "a view, no undo step");
}
