//! A proposed stock follows the models; a stated one stays and says when it
//! no longer holds them. Provenance: our own tests; no vendor material.
//! Gate map: covers ui::state_stock_follow, ui::egui_app::issues_card (stock_reasons).

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::{model, setup, stock_fit, stock_proposal};

use crate::egui_app::issues_card::rows::{Fix, Level, collect};
use crate::state::{CommandKind, State};

/// A new document with Setup1 and a 40 x 40 x 20 block.
fn first_model() -> State {
    let mut state = State::new();
    state.run(CommandKind::NewDocument);
    import(&mut state, "a", 0.0);
    assert!(proposed(&state));
    state
}

fn import(state: &mut State, name: &str, x: f64) {
    let first = model::model_entities(&state.world).is_empty();
    let mesh = cube(Point3::new(x, 0.0, 0.0), Point3::new(x + 40.0, 40.0, 20.0));
    let _ = state.import_with_stock(ImportModel::from_mesh(name, mesh), first);
    state.drain_actions();
}

fn run(state: &mut State, command: CommandKind) {
    state.pending.push_back(command);
    state.drain_actions();
}

fn proposed(state: &State) -> bool {
    stock_proposal::of_setup(&state.world, Some("Setup1"))
}

/// The stock's box in X.
fn span(state: &State) -> (f64, f64) {
    let b = model::stock_world_aabb_for(&state.world, Some("Setup1")).expect("a stock");
    (b.min.x, b.max.x)
}

/// The button of the page: it states the numbers that the page shows.
fn use_this_stock(state: &mut State) {
    state.sync_setup_ui();
    let s = &state.stock_ui;
    let (shape, pos, rot) = (s.draft_shape(), [s.x, s.y, s.z], s.draft_rot().expect("a turn"));
    run(state, CommandKind::SetStockPose { shape, pos, rot });
}

fn misfit(state: &State) -> bool {
    collect(state).iter().any(|r| r.level == Level::Review && r.fix == Fix::CheckStock("Setup1".into()) && r.title().contains("not inside its stock"))
}

#[test]
fn a_proposal_follows_an_import_a_move_a_delete_and_their_undo() {
    let mut state = first_model();
    let one = span(&state);
    let room = -one.0;
    assert!(room > 0.0);
    import(&mut state, "b", 300.0);
    assert_eq!(span(&state), (-room, 340.0 + room), "around both models");
    run(&mut state, CommandKind::DeleteByName("a".into()));
    assert_eq!(span(&state), (300.0 - room, 340.0 + room), "around the one that is left");
    run(&mut state, CommandKind::Undo);
    assert_eq!(span(&state), (-room, 340.0 + room));
    run(&mut state, CommandKind::Undo);
    assert_eq!(span(&state), one, "the import is undone, and the stock is as it was");
    assert!(proposed(&state) && !misfit(&state));
    let steps = state.history.done_len();
    state.doc_version += 1;
    state.drain_actions();
    assert_eq!(state.history.done_len(), steps, "to follow is no undo step");
}

/// The last model goes and another one comes: the proposal goes to it.
#[test]
fn a_proposal_waits_for_the_next_model() {
    let mut state = first_model();
    let room = -span(&state).0;
    run(&mut state, CommandKind::DeleteByName("a".into()));
    import(&mut state, "b", 500.0);
    assert!(proposed(&state));
    assert_eq!(span(&state), (500.0 - room, 540.0 + room));
}

#[test]
fn use_this_stock_states_the_block_around_all_the_models() {
    let mut state = first_model();
    import(&mut state, "b", 300.0);
    let shown = span(&state);
    use_this_stock(&mut state);
    assert!(!proposed(&state), "{}", *state.status);
    assert_eq!(span(&state), shown);
    assert_eq!(stock_fit::holds_parts(&state.world, Some("Setup1")), Some(true));
}

/// A stated stock is the user's: it does not move, and one row says that the
/// model is not in it. The post is not held for it.
#[test]
fn a_stated_stock_stays_and_the_misfit_is_a_review_row() {
    let mut state = first_model();
    use_this_stock(&mut state);
    let stated = span(&state);
    assert!(!misfit(&state));
    import(&mut state, "b", 300.0);
    assert_eq!(span(&state), stated);
    assert!(misfit(&state));
    assert!(collect(&state).iter().filter(|r| r.title().contains("not inside its stock")).all(|r| !r.say.stops));
    run(&mut state, CommandKind::Undo);
    assert!(!misfit(&state), "undo takes the row away");
    assert_eq!(setup::names(&state.world), ["Setup1"]);
}

fn shape(state: &State) -> camcraft_app::stock::StockShape {
    let e = setup::stock_entity(&state.world, Some("Setup1")).expect("a stock");
    model::stock_def_of(&state.world, &e).expect("a shape")
}

/// Provisional, 23 Dec: a lathe works from bar. The proposal of a setup that
/// gets a lathe is a round bar about the parts along Z, with the same
/// allowance; undo of the machine makes it the block again.
#[test]
fn a_lathe_makes_the_proposal_a_round_bar_and_undo_a_block_again() {
    use camcraft_app::stock::StockShape;
    let mut state = first_model();
    let room = -span(&state).0;
    let block = shape(&state);
    assert!(matches!(block, StockShape::Box { .. }));
    run(&mut state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    state.follow_with_proposed_stock();
    let StockShape::Cylinder { diameter, height } = shape(&state) else { panic!("a bar: {:?}", shape(&state)) };
    assert!((diameter - 2.0 * (20.0_f64.hypot(20.0) + room)).abs() < 1e-3, "about the block's corners: {diameter}");
    let clamp = camcraft_app::stock_proposal::CLAMP;
    assert!((height - (20.0 + 2.0 * room + clamp)).abs() < 1e-6, "the allowance at both ends, and the length to clamp: {height}");
    assert!(proposed(&state), "nobody confirmed it yet");
    run(&mut state, CommandKind::Undo);
    state.follow_with_proposed_stock();
    assert_eq!(shape(&state), block, "a mill's block again");
}

/// A stated stock is the user's: a lathe changes nothing of it.
#[test]
fn a_lathe_leaves_a_stated_stock_as_it_is() {
    let mut state = first_model();
    use_this_stock(&mut state);
    let block = shape(&state);
    run(&mut state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    state.follow_with_proposed_stock();
    assert_eq!(shape(&state), block);
}

/// Provisional, 23 Dec: a wire EDM setup proposes a plate as thick as the part
/// with the margin at its sides only, so it stands on the lower guide.
#[test]
fn a_wire_machine_makes_the_proposal_a_plate_as_thick_as_the_part() {
    let mut state = first_model();
    let room = -span(&state).0;
    run(&mut state, CommandKind::LoadBuiltinMachine("Sodick AQ600L".into()));
    state.follow_with_proposed_stock();
    let b = model::stock_world_aabb_for(&state.world, Some("Setup1")).expect("a stock");
    assert_eq!((b.min.z, b.max.z), (0.0, 20.0), "as thick as the part: {}", *state.status);
    assert_eq!((b.min.x, b.max.x), (-room, 40.0 + room), "the margin at the sides");
    assert!(proposed(&state));
    run(&mut state, CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
    state.follow_with_proposed_stock();
    let b = model::stock_world_aabb_for(&state.world, Some("Setup1")).expect("a stock");
    assert_eq!((b.min.z, b.max.z), (-room, 20.0 + room), "a mill's block again");
}
