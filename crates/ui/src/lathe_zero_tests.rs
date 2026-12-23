//! A lathe setup proposes its work zero on the part's axis, and places
//! nothing by itself. Provenance: our own tests over our own sample part.
//! Gate map: covers ui::lathe_zero.

use camcraft_app::{model, operation, setup};

use super::*;

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.settle();
}

fn turned_part() -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::NewDocument);
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/spline_revolved.step");
    run(&mut state, CommandKind::ImportFile(file));
    state
}

#[test]
fn a_lathe_proposes_the_front_face_on_the_axis_and_places_it_on_the_click_only() {
    let mut state = turned_part();
    let ctx = Some("Setup1");
    assert!(proposal(&state, ctx).is_none(), "no machine yet: {}", *state.status);
    run(&mut state, CommandKind::LoadBuiltinMachine("Lathe".into()));
    let p = proposal(&state, ctx).unwrap_or_else(|| {
        let (_, body) = model::model_entities(&state.world).into_iter().next().expect("the part");
        let facets = model::world_facets(&state.world, &body).expect("facets");
        panic!("no proposal: {} / {:?}", *state.status, operation::spindle_reading(&facets, [10.5, 10.5, 0.0]))
    });
    assert!(setup::wcs_entity(&state.world, ctx).is_none(), "a proposal places nothing");
    let part = camcraft_app::stock_fit::part_bounds(&state.world, ctx).expect("the part");
    assert!((p.x - 0.5 * (part.min.x + part.max.x)).abs() < 0.01 && (p.y - 0.5 * (part.min.y + part.max.y)).abs() < 0.01, "on the axis: {p:?}");
    assert!((p.z - part.max.z).abs() < 1e-3, "at the front face: {p:?}");

    let steps = state.history.done_len();
    place(&mut state, p);
    state.settle();
    assert_eq!(state.history.done_len(), steps + 1, "one undo step");
    let e = setup::wcs_entity(&state.world, ctx).expect("placed");
    let at = model::transform_of(&state.world, &e).expect("a place").pos;
    let (_, body) = model::model_entities(&state.world).into_iter().next().expect("the part");
    let facets = model::world_facets(&state.world, &body).expect("facets");
    let read = operation::spindle_reading(&facets, [at.x, at.y, at.z]).expect("an axis");
    assert!(read.worst() <= operation::SPINDLE_TOL, "the turning kinds take it: {read:?}");
    assert!(proposal(&state, ctx).is_none(), "a placed zero needs no proposal");
    assert_eq!(placed_words(&state, ctx), Some("spindle axis, front face"), "the page says where it stands");
}

#[test]
fn a_mill_proposes_no_spindle_zero() {
    let mut state = turned_part();
    run(&mut state, CommandKind::LoadBuiltinMachine("Tormach 770MX".into()));
    assert!(proposal(&state, Some("Setup1")).is_none());
}
