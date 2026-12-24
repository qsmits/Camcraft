//! #5860 in our line: both GUI deletes ask first when an operation or a
//! from-model stock still uses the model, and say what is lost with it; main
//! refuses. The MCP `delete_model` still refuses. A model that nothing uses
//! goes at once, and its undo restores it.
//! Provenance: CamCraft's own tests over its own UI state.
//!
//! Gate map: covers ui::state_delete, app::commands::delete_entity.

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, OpType, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use crate::state::{CommandKind, State};

const TOOL: &str = "EM-0400-2FL";

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

/// A document with the models "part" and "spare", a box stock and a tool.
fn document() -> State {
    let mut state = State::new();
    for name in ["part", "spare"] {
        let mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(40.0, 20.0, 10.0));
        state.history.execute(&state.world, ImportModel::from_mesh(name, mesh));
    }
    state.doc_version += 1;
    run(&mut state, CommandKind::SetStock { shape: StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, pos: [0.0; 3], yaw_deg: 0.0 });
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).expect("catalog tool").1;
    run(&mut state, CommandKind::AddTool { name: TOOL.into(), tool });
    state
}

/// The Face operation "Face1" with `src`.
fn face(state: &mut State, src: SrcRef) {
    let params = operation::seed_params(OpType::Face.ordinal());
    run(state, CommandKind::CreateOperation { name: "Face1".into(), tool: TOOL.into(), src, params });
    assert!(has(state, "Face1"), "{}", *state.status);
}

fn top_of(state: &State, body: &str) -> GeoSel {
    let ent = model::find_by_name(&state.world, body).expect("body");
    let feats = model::features_of(&state.world, &ent).expect("features");
    let top = feats.faces.iter().find(|f| f.normal[2] > 0.99).expect("top face");
    GeoSel { entity: body.into(), feature: FeatureSel::Face(top.id) }
}

fn has(state: &State, name: &str) -> bool {
    model::find_by_name(&state.world, name).is_some()
}

/// Both GUI deletes of `name` ask: nothing moves before the answer, Cancel
/// keeps the model, and Delete is one step that one undo takes back. Gives
/// (the operations, the stocks, the last part) of the question.
fn both_deletes_ask(state: &mut State, name: &str) -> (Vec<String>, Vec<String>, bool) {
    let top = state.history.top_id();
    let mut said = Vec::new();
    for selected in [false, true] {
        for delete in [false, true] {
            let version = state.doc_version;
            if selected {
                run(state, CommandKind::Select(Some(name.into())));
                run(state, CommandKind::DeleteSelected);
            } else {
                run(state, CommandKind::DeleteByName(name.into()));
            }
            let q = state.deletion.ask.as_ref().unwrap_or_else(|| panic!("no question: {}", *state.status));
            said.push((q.users.clone(), q.stocks.clone(), q.last_part));
            let revision = q.revision;
            assert!(has(state, name), "it stays until the answer");
            assert_eq!((state.history.top_id(), state.doc_version), (top, version), "a question makes no step");
            run(state, CommandKind::AnswerDelete { revision, delete });
            assert_eq!(has(state, name), !delete);
            if delete {
                run(state, CommandKind::Undo);
                assert!(has(state, name), "one undo restores it");
            }
        }
        assert_eq!(state.history.top_id(), top);
    }
    assert!(said.windows(2).all(|w| w[0] == w[1]), "both deletes say the same: {said:?}");
    said.remove(0)
}

#[test]
fn a_model_that_is_an_operation_source_asks_and_names_it() {
    let mut state = document();
    face(&mut state, SrcRef::Entity("part".into()));
    assert_eq!(both_deletes_ask(&mut state, "part"), (vec!["Face1".into()], vec![], false), "the spare is a part too");
}

#[test]
fn a_model_with_a_picked_face_asks_and_names_the_operation() {
    let mut state = document();
    let pick = top_of(&state, "part");
    face(&mut state, SrcRef::Selection(vec![pick]));
    assert_eq!(both_deletes_ask(&mut state, "part"), (vec!["Face1".into()], vec![], false));
}

/// The stock is a use of its model, also with no operation at all.
#[test]
fn a_model_that_the_stock_is_made_from_goes_only_after_the_question() {
    let mut state = document();
    run(&mut state, CommandKind::SetStock { shape: StockShape::FromModel { source: "part".into() }, pos: [0.0; 3], yaw_deg: 0.0 });
    assert_eq!(both_deletes_ask(&mut state, "part"), (vec![], vec![String::new()], false));
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    assert_eq!(both_deletes_ask(&mut state, "part").1, ["Setup1"], "the setup of the stock is named");
}

/// The last part of a program with operations: the checks lose what they
/// compare with, and the question says it, also with a plain box stock.
#[test]
fn the_last_part_says_that_nothing_checks_the_cuts_without_it() {
    let mut state = document();
    face(&mut state, SrcRef::Stock);
    run(&mut state, CommandKind::DeleteByName("spare".into()));
    if let Some(q) = &state.deletion.ask {
        assert!(!q.last_part);
        let revision = q.revision;
        run(&mut state, CommandKind::AnswerDelete { revision, delete: true });
    }
    assert!(!has(&state, "spare"));
    assert!(both_deletes_ask(&mut state, "part").2);
    run(&mut state, CommandKind::DeleteByName("Face1".into()));
    run(&mut state, CommandKind::DeleteByName("part".into()));
    assert!(!has(&state, "part") && state.deletion.ask.is_none(), "no operation, no check to lose");
}

/// "Face1" with typed heights: it reads no height of a model.
fn fixed_face(state: &mut State, src: SrcRef) {
    let mut params = operation::seed_params(OpType::Face.ordinal());
    if let operation::OpParams::Face { clearance_z, cut_z, .. } = &mut params {
        (*clearance_z, *cut_z) = (operation::Height::fixed(25.0), operation::Height::fixed(19.5));
    }
    run(state, CommandKind::CreateOperation { name: "Face1".into(), tool: TOOL.into(), src, params });
}

/// No operation and no stock uses the part, and it is the last one: the
/// question comes for the lost check alone.
#[test]
fn an_unused_last_part_asks_too() {
    let mut state = document();
    fixed_face(&mut state, SrcRef::Entity("spare".into()));
    run(&mut state, CommandKind::TagFixture { name: "spare".into(), setup: None });
    assert_eq!(both_deletes_ask(&mut state, "part"), (vec![], vec![], true));
}

/// A setup that goes with the model takes its stock along: only a stock that
/// stays is named.
#[test]
fn the_stock_of_a_setup_that_goes_too_is_not_named() {
    let mut state = document();
    for _ in 0..2 {
        run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
        run(&mut state, CommandKind::SetStock { shape: StockShape::FromModel { source: "part".into() }, pos: [0.0; 3], yaw_deg: 0.0 });
    }
    state.request_delete(vec!["part".into()]);
    assert_eq!(state.deletion.ask.take().map(|q| q.stocks), Some(vec!["Setup1".to_owned(), "Setup2".to_owned()]));
    state.request_delete(vec!["Setup2".into(), "part".into()]);
    assert_eq!(state.deletion.ask.take().map(|q| q.stocks), Some(vec!["Setup1".to_owned()]));
}

/// After the delete the program is not called checked: the Issues note and the
/// Collision row say what did not run.
#[test]
fn a_program_that_lost_its_part_is_partly_checked() {
    use crate::egui_app::issues_card::checks::{Check, Verdict, collect};
    let mut state = document();
    run(&mut state, CommandKind::DeleteByName("spare".into()));
    run(&mut state, CommandKind::DeleteByName("part".into()));
    fixed_face(&mut state, SrcRef::Stock);
    run(&mut state, CommandKind::GenerateOperation("Face1".into()));
    state.settle();
    let op = model::find_by_name(&state.world, "Face1").expect("the face");
    assert_eq!(operation::status_of(&state.world, &op), operation::OpStatus::Ok, "{}", *state.status);
    let row = collect(&state).into_iter().find(|r| r.check == Check::Collision).expect("the row");
    assert_eq!((row.verdict, row.cause.as_str()), (Verdict::Partial, "No part to check against: the gouge check did not run."));
}

#[test]
fn a_model_that_nothing_uses_is_deleted_and_undo_restores_it() {
    let mut state = document();
    run(&mut state, CommandKind::DeleteByName("spare".into()));
    assert!(!has(&state, "spare"), "{}", *state.status);
    assert_eq!(*state.status, "deleted spare");
    run(&mut state, CommandKind::Undo);
    assert!(has(&state, "spare") && has(&state, "part"), "one undo restores it");
}

#[test]
fn an_unknown_name_is_still_refused_as_not_found() {
    let mut state = document();
    run(&mut state, CommandKind::DeleteByName("nobody".into()));
    assert_eq!(*state.status, "delete failed: no entity named 'nobody'");
}
