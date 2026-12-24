//! The roads of the hostile read of 24 Dec: an old cut in the simulation, a
//! draft whose operation is gone, and the acts that read the page's Source.
//! Gate map: covers ui::op_draft (op_draft_runs, op_draft_delete), ui::state_sync.
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::{CreateOperation, DeleteEntity, GenerateOperation};
use camcraft_app::operation::{OpStatus, SrcRef, status_of};

use super::*;
use crate::op_draft::Mode;

/// Both pockets generated, and Rough typed 25 mm deep, not applied.
fn typed() -> State {
    let mut state = two_pockets();
    for name in ["Rough", "Finish"] {
        let world = &state.world;
        state.history.execute(world, GenerateOperation::new(world, name).expect("a pocket path"));
    }
    state.doc_version += 1;
    state.sync_ops_ui();
    type_depth(&mut state, -25.0);
    state
}

fn status(state: &State, name: &str) -> OpStatus {
    model::find_by_name(&state.world, name).map(|e| status_of(&state.world, &e)).unwrap_or_else(|| panic!("no {name}"))
}

/// Another operation's page is open, or none: the edited pocket still
/// generates before the simulation or the deviation starts.
#[test]
fn no_mode_plays_the_old_path_of_an_operation_whose_page_was_left() {
    for mode in [Mode::Simulate, Mode::Deviate] {
        for close in [false, true] {
            let mut state = typed();
            if close {
                state.close_property_editor();
                state.drain_actions();
                state.sync_ops_ui();
            } else {
                open(&mut state, "Finish");
            }
            assert_eq!((depth(&state, "Rough"), status(&state, "Rough")), (-25.0, OpStatus::Stale), "applied, not generated");
            assert!(!state.page_before_mode(mode), "{mode:?}, closed {close}: the old path would play");
            assert!(state.sim.is_none() && state.program_sim.is_none() && state.status.contains("out of date"), "{}", *state.status);
            state.drain_actions();
            assert_eq!(status(&state, "Rough"), OpStatus::Ok);
            assert!(state.sim.is_some() || state.program_sim.is_some(), "{mode:?}: {}", *state.status);
        }
    }
}

/// A path that cannot be made new is left out and named, and the rest plays;
/// Deviate refuses the program by the name of the operation.
#[test]
fn an_operation_whose_path_cannot_be_made_is_left_out_and_named() {
    use crate::egui_app::shell::sim_script;
    let mut state = typed();
    open(&mut state, "Finish");
    // The clearance under the cut: the generator refuses it.
    let mut params = live(&state, "Rough").params;
    if let OpParams::Pocket { clearance_z, .. } = &mut params {
        clearance_z.offset = -20.0;
    }
    run(&mut state, CommandKind::EditOperationParams { name: "Rough".into(), params });
    assert_eq!(sim_script(&state).ops, ["Finish"], "an old path is on no timeline");
    assert!(!state.page_before_mode(Mode::Simulate), "it tries the generation first");
    state.drain_actions();
    assert_eq!(status(&state, "Rough"), OpStatus::Failed, "the generator refuses it");
    assert!(state.sim.is_some(), "the rest plays: {}", *state.status);
    let sc = sim_script(&state);
    assert_eq!(sc.ops, ["Finish"]);
    let note = crate::play_precalc::skipped_note(&state, &sc).expect("the window names it");
    assert!(note.contains("Simulating Finish; not in the run, no current toolpath: Rough ("), "{note}");
    // No check passes over it.
    let rows = crate::egui_app::issues_card::checks::collect(&state);
    assert!(rows.iter().all(|r| r.verdict != crate::egui_app::issues_card::checks::Verdict::Passed), "{rows:?}");
    // The removal of the stock ends before it.
    let seed = camcraft_app::stock_play::PlaySeed::gather(&state.world, false, 1e4).expect("the picture");
    assert_eq!(seed.index().stop(), Some("Rough"));
    state.sim = None;
    if !state.page_before_mode(Mode::Deviate) {
        state.drain_actions();
    } else {
        crate::actions::toggle_deviate(&mut state);
    }
    assert!(state.program_sim.is_none() && state.status.contains("Rough"), "{}", *state.status);
}

/// A suppressed operation is not generated and does not play.
#[test]
fn a_suppressed_operation_is_not_generated_for_the_simulation() {
    let mut state = typed();
    open(&mut state, "Finish");
    run(&mut state, CommandKind::SuppressOperation { name: "Rough".into(), suppressed: true });
    assert!(state.page_before_mode(Mode::Simulate), "nothing to wait for: {}", *state.status);
    state.drain_actions();
    assert_eq!(status(&state, "Rough"), OpStatus::Stale);
    assert_eq!(crate::egui_app::shell::sim_script(&state).ops, ["Finish"]);
}

/// An agent deletes the operation of the page and makes another one with its
/// name: the old edits do not land on it.
#[test]
fn the_edits_of_a_deleted_operation_do_not_land_on_another_of_its_name() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    let params = live(&state, "Finish").params;
    let gone = DeleteEntity::new(&state.world, "Rough").expect("deleted");
    state.history.execute(&state.world, gone);
    state.doc_version += 1;
    crate::actions::target(&mut state, UiTarget::Stock);
    state.pending.push_back(CommandKind::Select(None));
    state.drain_actions();
    state.sync_ops_ui();
    let new = CreateOperation::new(&state.world, "Rough", TOOL, SrcRef::Stock, params).expect("another Rough");
    state.history.execute(&state.world, new);
    state.doc_version += 1;
    state.sync_ops_ui();
    state.drain_actions();
    assert!(!state.has_page_edits());
    open(&mut state, "Finish");
    assert_eq!(depth(&state, "Rough"), -5.0, "the number of the new operation");
}

/// The holes are looked for with the edits of the page in the document; edits
/// that it refuses stop the search and stay on the page.
#[test]
fn detect_holes_stops_on_refused_edits_and_keeps_them() {
    let mut state = two_pockets();
    type_depth(&mut state, 5.0); // above its top
    let before = live(&state, "Rough");
    state.detect_holes("Rough");
    state.drain_actions();
    assert_eq!(live(&state, "Rough"), before, "nothing was stored");
    assert!(state.has_page_edits() && state.status.contains("holes not detected"), "{}", *state.status);
}

/// A pick is a later word than the edits on the page, so they go in first.
#[test]
fn a_pick_waits_for_the_edits_of_the_page() {
    let mut state = two_pockets();
    type_depth(&mut state, -25.0);
    run(&mut state, CommandKind::SetOperationGeometry { name: "Rough".into(), items: Vec::new() });
    assert_eq!(depth(&state, "Rough"), -25.0, "{}", *state.status);
}
