//! #6894: the window's selection is view state - no step, no dirty flag,
//! defined after undo, redo, delete, new and open. Provenance: CamCraft's
//! own tests over its own UI state.
//!
//! Gate map: covers ui::state_selection.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;

use crate::state::{CommandKind, State};

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn import(state: &mut State, name: &str) {
    let mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 20.0, 10.0));
    state.history.execute(&state.world, ImportModel::from_mesh(name, mesh));
    state.doc_version += 1;
}

fn stock(state: &mut State) {
    let shape = camcraft_app::stock::StockShape::Box { dx: 40.0, dy: 20.0, dz: 10.0 };
    let cmd = camcraft_app::commands::SetStock::new(&state.world, shape, Default::default()).expect("stock");
    state.history.execute(&state.world, cmd);
    state.doc_version += 1;
}

fn select(state: &mut State, name: &str) {
    run(state, CommandKind::Select(Some(name.into())));
}

fn is_selected(state: &State, name: &str) -> bool {
    model::find_by_name(&state.world, name).is_some_and(|e| state.selection.is_selected(&state.world, &e))
}

#[test]
fn a_select_makes_no_step_and_no_dirty_flag_but_bumps_the_view() {
    let mut state = State::new();
    import(&mut state, "part");
    let (top, dirty, view) = (state.history.top_id(), state.history.is_dirty(), state.selection_version);
    select(&mut state, "part");
    assert!(is_selected(&state, "part") && state.has_selection());
    assert_eq!((state.history.top_id(), state.history.is_dirty()), (top, dirty));
    assert_ne!(state.selection_version, view, "the highlight is re-sent");
    run(&mut state, CommandKind::Select(None));
    assert!(!state.has_selection());
}

#[test]
fn undo_of_the_selected_import_drops_the_pick_and_redo_does_not_restore_it() {
    let mut state = State::new();
    import(&mut state, "part");
    select(&mut state, "part");
    run(&mut state, CommandKind::Undo);
    assert!(model::find_by_name(&state.world, "part").is_none());
    assert!(state.selected_names().is_empty() && !state.has_selection());
    run(&mut state, CommandKind::Redo);
    assert!(model::find_by_name(&state.world, "part").is_some());
    assert!(!is_selected(&state, "part"), "redo restores the model, not the pick");
}

#[test]
fn delete_selected_then_undo_leaves_nothing_selected_and_a_second_delete_is_a_no_op() {
    let mut state = State::new();
    import(&mut state, "part");
    import(&mut state, "keep");
    select(&mut state, "part");
    run(&mut state, CommandKind::DeleteSelected);
    assert!(model::find_by_name(&state.world, "part").is_none());
    assert!(!state.has_selection());
    run(&mut state, CommandKind::DeleteSelected);
    assert!(model::find_by_name(&state.world, "keep").is_some(), "a stale pick never deletes another model");
    run(&mut state, CommandKind::Undo);
    assert!(model::find_by_name(&state.world, "part").is_some());
    assert!(!is_selected(&state, "part"));
}

#[test]
fn a_new_document_clears_the_selection_even_for_a_model_of_the_same_name() {
    let mut state = State::new();
    import(&mut state, "part");
    select(&mut state, "part");
    state.history.mark_clean(); // no unsaved-work prompt holds the new document
    run(&mut state, CommandKind::NewDocument);
    assert!(model::find_by_name(&state.world, "part").is_none(), "{}", *state.status);
    assert!(!state.has_selection());
    import(&mut state, "part");
    assert!(!is_selected(&state, "part"), "an id of the old world never selects in the new one");
}

#[test]
fn open_clears_the_selection_and_the_saved_file_holds_none() {
    let path = std::env::temp_dir().join(format!("camcraft-6894-open-{}.camproj", std::process::id()));
    let mut state = State::new();
    import(&mut state, "part");
    select(&mut state, "part");
    camcraft_app::project::save(&state.world, &path).expect("save");
    let text = std::fs::read_to_string(&path).expect("read");
    assert!(!text.contains("Selected"), "the file carries no selection");
    run(&mut state, CommandKind::OpenProjectFile(path.clone()));
    let _ = std::fs::remove_file(&path);
    assert!(model::find_by_name(&state.world, "part").is_some(), "{}", *state.status);
    assert!(!state.has_selection() && !is_selected(&state, "part"));
    assert!(state.selection_undo.is_none());
}

/// Walk of the join: undo to the start and redo again left the operation's
/// page open and its row marked, and the view drew no path: nothing was
/// selected any more.
#[test]
fn a_redo_selects_the_operation_whose_page_is_open() {
    let mut state = State::new();
    import(&mut state, "part");
    stock(&mut state);
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("catalog tool");
    state.history.execute(&state.world, camcraft_app::commands::AddTool::new(&state.world, "EM", tool).expect("tool"));
    let params = camcraft_app::operation::seed_params(camcraft_app::operation::OpType::Face.ordinal());
    let op = camcraft_app::commands::CreateOperation::new(&state.world, "Face1", "EM", camcraft_app::operation::SrcRef::Stock, params).expect("op");
    state.history.execute(&state.world, op);
    select(&mut state, "Face1");
    state.ui_target = crate::state::UiTarget::Operation("Face1".into());
    state.apply_undo();
    assert!(model::find_by_name(&state.world, "Face1").is_none() && !state.has_selection());
    state.ui_target = crate::state::UiTarget::Operation("Face1".into());
    state.apply_redo();
    assert!(is_selected(&state, "Face1"), "{}", *state.status);
}

/// Walk of the join: "Frame all" in Setup2 framed the vise of Setup1, which
/// is not displayed, and the part was a dot.
#[test]
fn frame_all_leaves_out_the_workholding_of_a_setup_that_is_not_displayed() {
    use camcraft_app::commands::CreateSetup;
    let mut state = State::new();
    state.history.execute(&state.world, CreateSetup::new(&state.world, None, None).expect("Setup1"));
    import(&mut state, "part");
    stock(&mut state);
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    state.drain_actions();
    let Some(crate::state::FixtureLibDialog::Vise(d)) = &state.fixture_lib else { panic!("the vise dialog") };
    let place = crate::egui_app::fixture_vise_dialog::place_command(d);
    run(&mut state, place);
    assert_eq!(camcraft_app::fixture::tagged(&state.world, Some("Setup1")).len(), 1, "{}", *state.status);
    run(&mut state, CommandKind::FrameAll);
    let with_vise = state.cam.dist;
    state.history.execute(&state.world, CreateSetup::new(&state.world, None, None).expect("Setup2"));
    run(&mut state, CommandKind::ActivateSetup(Some("Setup2".into())));
    run(&mut state, CommandKind::FrameAll);
    assert!(state.cam.dist < 0.6 * with_vise, "the part alone: {} of {with_vise}", state.cam.dist);
}
