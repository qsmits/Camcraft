//! The page after an apply that the document's door rewrote (the probes p16
//! and p17 of the stage 3 A read), the modes that wait for the page's new
//! path, the command that waits for a typed field, and the Tool summary.
//! Gate map: covers ui::op_draft (land_page_edit, op_draft_merge::landed,
//! op_draft_runs).
//! Provenance: our own tests; no vendor material.

use camcraft_app::commands::{CreateOperation, GenerateOperation};
use camcraft_app::machining2d::PassStart;
use camcraft_app::machining3d::Entry3D;
use camcraft_app::operation::{CoolantMode, OpParams, OpStatus, OpType, SrcRef, Tilt, seed_params, status_of};
use camcraft_app::{model, project};

use super::{TOOL, depth, live, open, run, temp, two_pockets, type_depth};
use crate::op_draft::Mode;
use crate::state::{CommandKind, State};

/// The pockets of `two_pockets` and a 2D Offset "Off" beside them, its page open.
fn offset(tilt: Option<Tilt>) -> State {
    let mut state = two_pockets();
    let mut params = seed_params(OpType::Offset2D.ordinal());
    if let Some(slot) = params.tilt_slot() {
        *slot = tilt;
    }
    let world = &state.world;
    state.history.execute(world, CreateOperation::new(world, "Off", TOOL, SrcRef::Stock, params).expect("offset"));
    state.doc_version += 1;
    open(&mut state, "Off");
    state
}

fn entry_start(params: &OpParams) -> (Entry3D, PassStart) {
    match params {
        OpParams::Offset2D { entry, pass_start, .. } => (*entry, *pass_start),
        other => panic!("a 2D Offset, not {other:?}"),
    }
}

fn saved(state: &mut State, file: &str, name: &str) -> OpParams {
    let path = temp(file);
    run(state, CommandKind::SaveProjectFile(path.clone()));
    let world = camcraft_app::world::new_world();
    project::load(&world, &path).unwrap_or_else(|e| panic!("load: {e}"));
    let _ = std::fs::remove_file(&path);
    model::find_by_name(&world, name).and_then(|e| model::operation_of(&world, &e)).map(|op| op.params).unwrap_or_else(|| panic!("no {name}"))
}

fn apply(state: &mut State, name: &str) {
    state.apply_operation_params(name);
    state.drain_actions();
    state.sync_ops_ui();
}

/// p16 (#3843): "Pass starts at" off Auto with the seed Helix; the door makes
/// it Arc. The page shows Arc, has no edit left, and the file has Arc.
#[test]
fn the_page_takes_the_entry_that_the_door_wrote() {
    let mut state = offset(None);
    assert_eq!(entry_start(&state.op_ui.params), (Entry3D::Helix, PassStart::Auto), "the seed");
    if let OpParams::Offset2D { pass_start, .. } = &mut state.op_ui.params {
        *pass_start = PassStart::Inside;
    }
    let steps = state.history.done_len();
    apply(&mut state, "Off");
    assert_eq!(entry_start(&live(&state, "Off").params), (Entry3D::Arc, PassStart::Inside), "the door");
    assert_eq!(entry_start(&state.op_ui.params), (Entry3D::Arc, PassStart::Inside), "the page shows what the door wrote");
    assert!(!state.has_page_edits(), "no edit is left to apply");
    assert_eq!(entry_start(&saved(&mut state, "p16.camproj", "Off")), (Entry3D::Arc, PassStart::Inside), "file == page == document");
    assert_eq!(state.history.done_len(), steps + 1, "one undo step, no second apply");
}

/// p17 (#2599): new angles on a legacy tilt take the current frame basis.
#[test]
fn the_page_takes_the_tilt_basis_that_the_door_wrote() {
    let legacy = Tilt { basis_version: 0, a_deg: 0.0, b_deg: 90.0, origin: [0.0; 3] };
    let mut state = offset(Some(legacy));
    assert_eq!(live(&state, "Off").params.tilt().map(|t| t.basis_version), Some(0), "an old file's tilt");
    if let Some(Some(t)) = state.op_ui.params.tilt_slot() {
        t.b_deg = 180.0;
    }
    apply(&mut state, "Off");
    let doc = live(&state, "Off").params.tilt();
    assert!(doc.is_some_and(|t| t.basis_version > 0 && t.b_deg == 180.0), "the door: {doc:?}");
    assert_eq!(state.op_ui.params.tilt(), doc, "the page shows the document's tilt");
    assert!(!state.has_page_edits());
    assert_eq!(saved(&mut state, "p17.camproj", "Off").tilt(), doc, "the file keeps the new basis");
}

/// An edit after the apply was sent stays an edit; the rest is the document's.
#[test]
fn a_later_edit_stays_on_the_page_after_the_apply() {
    let mut state = offset(None);
    if let OpParams::Offset2D { pass_start, .. } = &mut state.op_ui.params {
        *pass_start = PassStart::Inside;
    }
    state.apply_operation_params("Off");
    state.op_ui.coolant = CoolantMode::Mist;
    state.drain_actions();
    state.sync_ops_ui();
    assert_eq!(entry_start(&state.op_ui.params), (Entry3D::Arc, PassStart::Inside));
    assert_eq!(state.op_ui.coolant, CoolantMode::Mist, "typed after the apply was queued");
    assert_eq!(state.page_edits().len(), 1, "one edit left: {:?}", state.page_edits());
}

fn generated(state: &mut State) {
    for name in ["Rough", "Finish"] {
        let world = &state.world;
        state.history.execute(world, GenerateOperation::new(world, name).expect("a pocket path"));
    }
    state.doc_version += 1;
    state.sync_ops_ui();
}

fn current(state: &State, name: &str) -> bool {
    model::find_by_name(&state.world, name).is_some_and(|e| status_of(&state.world, &e) == OpStatus::Ok)
}

/// Simulate with an edit on the page: the edit is applied, the operation
/// generates, and the transport starts on the new path, never on the old.
#[test]
fn simulate_waits_for_the_new_path_of_the_page() {
    let mut state = two_pockets();
    generated(&mut state);
    type_depth(&mut state, -25.0);
    assert!(!state.page_before_mode(Mode::Simulate), "it waits");
    assert!(state.sim.is_none() && state.status.contains("starts when"), "{}", *state.status);
    state.drain_actions();
    assert_eq!(depth(&state, "Rough"), -25.0);
    assert!(current(&state, "Rough"), "the new path is in");
    assert!(state.sim.is_some(), "and the transport plays it: {}", *state.status);
    // Without edits it starts at once.
    state.sim = None;
    assert!(state.page_before_mode(Mode::Simulate));
}

/// Deviate the same: no verdict is taken from the old path.
#[test]
fn deviate_waits_for_the_new_path_of_the_page() {
    let mut state = two_pockets();
    generated(&mut state);
    type_depth(&mut state, -25.0);
    assert!(!state.page_before_mode(Mode::Deviate));
    assert!(state.program_sim.is_none(), "no verdict of the old numbers");
    state.drain_actions();
    assert_eq!(depth(&state, "Rough"), -25.0);
    assert!(state.op_page.then.is_none(), "the wait ended: {}", *state.status);
}

/// Two drains without a draw (the post timer): the command still waits for
/// the typed field (read of stage 3 A, finding 4).
#[test]
fn two_drains_without_a_draw_still_wait_for_the_typed_field() {
    let mut state = two_pockets();
    state.op_page.typing = true;
    let path = temp("two-drains.camproj");
    state.pending.push_back(CommandKind::SaveProjectFile(path.clone()));
    state.drain_actions();
    state.drain_actions();
    assert!(!path.exists(), "nothing is written while a number is in the field");
    state.op_page.typing = false;
    state.drain_actions();
    assert!(path.exists(), "{}", *state.status);
    let _ = std::fs::remove_file(path);
}

/// The read's probe n1: Apply first, then Simulate with no edit left. The
/// path is stale, so the transport waits for the new one.
#[test]
fn simulate_after_an_apply_waits_for_the_new_path() {
    let mut state = two_pockets();
    generated(&mut state);
    type_depth(&mut state, -25.0);
    apply(&mut state, "Rough");
    assert!(!state.has_page_edits() && !current(&state, "Rough"), "applied, stale");
    assert!(!state.page_before_mode(Mode::Simulate), "no old path plays");
    assert!(state.sim.is_none() && state.status.contains("out of date"), "{}", *state.status);
    state.drain_actions();
    assert!(current(&state, "Rough") && state.sim.is_some(), "{}", *state.status);
}
