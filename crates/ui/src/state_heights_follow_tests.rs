//! The status line says that a fixed height keeps its place in the part when
//! the work zero moves. Provenance: our own tests; no vendor material.
//! Gate map: covers ui::state_heights_follow.

use camcraft_app::commands::{AddTool, CreateOperation, SetStock};
use camcraft_app::operation::{Height, HeightReference, OpParams, OpType, SrcRef, seed_params};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0600-4FL";

/// A pocket with `fixed` of its heights typed as values.
fn pocketed(fixed: bool) -> State {
    let mut state = State::new();
    let world = &state.world;
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog tool");
    state.history.execute(world, AddTool::new(world, TOOL, tool).expect("tool"));
    let shape = StockShape::Box { dx: 60.0, dy: 60.0, dz: 60.0 };
    state.history.execute(world, SetStock::new(world, shape, Location::default()).expect("stock"));
    let mut params = seed_params(OpType::Pocket.ordinal());
    if let OpParams::Pocket { top_z, bottom_z, .. } = &mut params {
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *bottom_z = if fixed { Height::fixed(20.0) } else { Height::of(HeightReference::TopOfStock, -40.0) };
    }
    state.history.execute(world, CreateOperation::new(world, "Pocket1", TOOL, SrcRef::Stock, params).expect("pocket"));
    state.doc_version += 1;
    zero(&mut state, 60.0);
    state
}

fn run(state: &mut State, command: CommandKind) {
    state.pending.push_back(command);
    state.drain_actions();
}

fn zero(state: &mut State, z: f64) {
    run(state, CommandKind::SetWcs { pos: [0.0, 0.0, z], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
}

#[test]
fn a_moved_zero_says_which_number_changed() {
    let mut state = pocketed(true);
    zero(&mut state, 80.0);
    let want = "1 fixed height keeps its place in the part: Z -40.000 is now Z -60.000";
    assert!(state.status.ends_with(want), "{}", *state.status);
    // Undo moves the zero back: the number changes again, and it is said.
    run(&mut state, CommandKind::Undo);
    assert!(state.status.ends_with("Z -60.000 is now Z -40.000"), "{}", *state.status);
}

#[test]
fn nothing_is_said_without_a_change_of_a_typed_number() {
    let mut state = pocketed(false);
    zero(&mut state, 80.0);
    assert!(!state.status.contains("in the part"), "no fixed height: {}", *state.status);
    let mut state = pocketed(true);
    run(&mut state, CommandKind::SetWcs { pos: [5.0, 0.0, 60.0], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
    assert!(!state.status.contains("in the part"), "X moved, Z did not: {}", *state.status);
    // Another document is no moved zero.
    zero(&mut state, 80.0);
    state.history.mark_clean();
    run(&mut state, CommandKind::NewDocument);
    assert!(!state.status.contains("in the part"), "{}", *state.status);
}
