//! #5504, the safety-floor review of #5700: the Checks rows close whole
//! classes. Every warning kind that stops the post fails its row or leaves
//! its operation unjudged, so no blocking warning lets a check pass; a
//! setup without a machine keeps the program's travel from passing; the
//! rows come from a cache that `State` owns, keyed by the inputs (a still
//! frame computes nothing, a changed input computes once). The Jobs log
//! frees the ends of a deleted operation (also an end that lands after the
//! deletion) and of a replaced document; a work-offset edit recomputes the
//! cached rows.
//! Gate map: covers ui::egui_app::issues_card (check_class, checks,
//! checks_cache) and ui::gen_worker (ended).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use std::sync::mpsc;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, GenerateOperation, LoadMachine, SetSetupMachine, SetStock, SetWcsOrigin};
use camcraft_app::geometry::Point3;
use camcraft_app::machine::{AxisLimits, Machine};
use camcraft_app::schema::{Location, Toolpath};
use camcraft_app::stock::StockShape;

use super::super::operation_state::generate_shallow;
use super::super::pane_fold::{make_stale, seeded};
use super::*;
use crate::egui_app::issues_card::check_class::{CheckClass, class, every_kind};
use crate::egui_app::issues_card::checks::{self, Verdict};
use crate::operation_state::{OperationState, Word};
use crate::unsaved::UnsavedChoice;

/// Put `warnings` on Contour1's current path, as a generation would.
fn set_warnings(h: &mut H, warnings: Vec<camcraft_app::verify::Warning>) {
    let w = &h.state().state.world;
    let e = model::find_by_name(w, "Contour1").expect("op");
    let tp = model::toolpath_of(w, &e).expect("generated");
    e.entity_view(w).set(Toolpath::new(tp.path.clone(), warnings));
}

#[test]
fn no_warning_that_stops_the_post_lets_its_check_pass() {
    let mut h = seeded();
    generate_shallow(&mut h);
    let rows = checks::collect(&h.state().state);
    assert_eq!(rows[0].verdict, Verdict::Passed, "the clean path passes collision first: {rows:?}");
    // #6123: the checks read the live warnings, as the post does. The live
    // first-traverse recheck owns the first-traverse kinds (a cached one is
    // dropped and judged again), so they are pinned by the live case below.
    let live_owned = |w: &camcraft_app::verify::Warning| {
        matches!(w, camcraft_app::verify::Warning::FirstTraverseLow { .. } | camcraft_app::verify::Warning::FirstTraverseUnderTable { .. })
    };
    for warn in every_kind().into_iter().filter(|w| w.blocks_post() && !live_owned(w)) {
        set_warnings(&mut h, vec![warn]);
        let rows = checks::collect(&h.state().state);
        let (collision, fixture) = (&rows[0], &rows[2]);
        match class(&warn) {
            CheckClass::Collision => assert_eq!(collision.verdict, Verdict::Failed, "{warn:?}: {rows:?}"),
            CheckClass::Fixture => assert_eq!(fixture.verdict, Verdict::Failed, "{warn:?}: {rows:?}"),
            CheckClass::Unjudged => {
                assert_eq!(collision.verdict, Verdict::DidNotRun, "{warn:?}: {rows:?}");
                assert_ne!(fixture.verdict, Verdict::Passed, "{warn:?}: {rows:?}");
            }
            CheckClass::Advisory => panic!("{warn:?} stops the post, so it is no advice"),
        }
    }
}

/// #6123: a block (40 x 40 x 10, centred on (60, 40)) with a face whose
/// clearance plane is `clear`, and, with `clamp`, a clamp of that height far
/// off every move. The first traverse is judged live, as the post does.
fn first_traverse_job(clear: f64, clamp: Option<f64>) -> State {
    use camcraft_app::commands::TagFixture;
    use camcraft_app::geometry::{IDENTITY_Q, cube};
    let mut state = State::new();
    let (w, hist) = (&state.world, &mut state.history);
    let at = Location { pos: Point3::new(60.0, 40.0, 0.0), rot: IDENTITY_Q };
    hist.execute(w, SetStock::new(w, StockShape::Box { dx: 40.0, dy: 40.0, dz: 10.0 }, at).expect("stock"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    hist.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    // A mill, so the Fixture check runs (without a machine it does not).
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    hist.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("document machine"));
    if let Some(top) = clamp {
        let e = model::spawn(w, "Clamp1");
        model::set_facets(w, &e, cube(Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, top)).facets.to_vec().into());
        model::set_rev(w, &e, 1);
        hist.execute(w, TagFixture::new(w, "Clamp1", None).expect("tag"));
    }
    let face = OpParams::Face {
        holes: Default::default(),
        blend_turns: false,
        blend_radius: None,
        tilt: None,
        stepover: 3.0,
        clearance_z: Height::fixed(clear),
        cut_z: Height::fixed(9.0),
        top_z: None,
        stepdown: None,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        picks: Default::default(),
    };
    hist.execute(w, CreateOperation::new(w, "Face1", TOOL, SrcRef::Stock, face).expect("create"));
    hist.execute(w, GenerateOperation::new(w, "Face1").expect("generate"));
    state
}

/// (Collision verdict, Fixture verdict, the op's word) of `first_traverse_job`.
fn verdicts(state: &State) -> (Verdict, Verdict, Word) {
    let rows = checks::collect(state);
    let of = |c: checks::Check| rows.iter().find(|r| r.check == c).map(|r| r.verdict).expect("the row");
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    (of(checks::Check::Collision), of(checks::Check::Fixture), OperationState::read(state, &e).word)
}

/// The review's case: a first traverse low into the stock (not a fixture).
/// The clearance plane Z8 is under the stock top Z10: Collision fails and
/// the post holds the op. Above it (Z30), both checks pass.
#[test]
fn a_low_first_traverse_into_the_stock_fails_collision() {
    assert_eq!(verdicts(&first_traverse_job(8.0, None)).0, Verdict::Failed);
    assert_eq!(verdicts(&first_traverse_job(8.0, None)).2, Word::PostRefused);
    let (collision, fixture, word) = verdicts(&first_traverse_job(30.0, None));
    assert_eq!((collision, fixture), (Verdict::Passed, Verdict::Passed));
    assert_ne!(word, Word::PostRefused);
}

/// #6123: a clamp (Z50) over the clearance plane (Z30) fails the Fixture
/// check live; lowered under it (Z10) without a new generation, the cached
/// finding stays on the path, but the live check drops it: Fixture passes
/// and the op is not held, as the post reads it.
#[test]
fn a_live_fixture_first_traverse_fails_the_fixture_check_and_a_lowered_clamp_passes() {
    use camcraft_app::commands::MoveFixture;
    use camcraft_app::geometry::IDENTITY_Q;
    let mut state = first_traverse_job(30.0, Some(50.0));
    let (_, fixture, word) = verdicts(&state);
    assert_eq!((fixture, word), (Verdict::Failed, Word::PostRefused));
    let lowered = Location { pos: Point3::new(0.0, 0.0, -40.0), rot: IDENTITY_Q };
    let (w, hist) = (&state.world, &mut state.history);
    hist.execute(w, MoveFixture::new(w, "Clamp1", lowered).expect("lower the clamp"));
    state.doc_version += 1;
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    let cached = model::toolpath_of(&state.world, &e).expect("path").warnings;
    assert!(cached.iter().any(|x| matches!(x, camcraft_app::verify::Warning::FirstTraverseLow { fixture: true, .. })), "{cached:?}");
    let (_, fixture, word) = verdicts(&state);
    assert_eq!(fixture, Verdict::Passed);
    assert_ne!(word, Word::PostRefused);
}

const TOOL: &str = "EM-0400-2FL";

/// Two setups, each with one generated face, a document mill with stated
/// X/Y/Z travel, and Setup2 deliberately without a machine when `split`.
fn two_setups(split: bool) -> State {
    let mut state = State::new();
    let (w, hist) = (&state.world, &mut state.history);
    let stock = || SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Location::default()).expect("stock");
    hist.execute(w, stock());
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    hist.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    hist.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("document machine"));
    for i in 1..=2 {
        hist.execute(w, CreateSetup::new(w, None, None).expect("setup"));
        if i > 1 {
            hist.execute(w, stock());
        }
        let name = format!("Face{i}");
        let face = OpParams::Face {
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 3.0,
            clearance_z: Height::fixed(25.0),
            cut_z: Height::fixed(19.5),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        hist.execute(w, CreateOperation::new(w, &name, TOOL, SrcRef::Stock, face).expect("create"));
        hist.execute(w, GenerateOperation::new(w, &name).expect("generate"));
    }
    if split {
        hist.execute(w, SetSetupMachine::new(w, "Setup2", Some((String::new(), None))).expect("no machine"));
    }
    state
}

#[test]
fn a_setup_without_a_machine_keeps_travel_from_passing() {
    let both = checks::collect(&two_setups(false));
    assert_ne!(both[1].verdict, Verdict::Failed, "control: the mill judges both setups: {both:?}");
    let split = checks::collect(&two_setups(true));
    let travel = &split[1];
    assert_eq!(travel.verdict, Verdict::DidNotRun, "{split:?}");
    assert!(travel.cause.starts_with("1 of 2 setups have no machine"), "{travel:?}");
    assert_ne!(split[2].verdict, Verdict::Passed, "nor does fixture pass: {split:?}");
}

/// A Jobs entry for Contour1 that no state records: its worker stopped.
fn lose_contour(h: &mut H) {
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    drop(tx);
    h.run_steps(2);
    assert_eq!(h.state().state.gen_jobs.lost().len(), 1, "the stopped worker is kept");
}

#[test]
fn a_deleted_operation_frees_its_job_ends() {
    let mut h = seeded();
    lose_contour(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, "Contour1").is_none(), "deleted");
    assert!(h.state().state.gen_jobs.lost().is_empty(), "nothing kept: {:?}", h.state().state.gen_jobs.lost());
}

#[test]
fn a_replaced_document_frees_every_job_end() {
    let mut h = seeded();
    lose_contour(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(2);
    crate::actions::resolve_unsaved(&mut h.state_mut().state, UnsavedChoice::DontSave);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.gen_jobs.lost().is_empty() && st.gen_jobs.ended().is_empty(), "nothing of the old document is kept");
}

/// The review's late end: the worker of Contour1 still runs when the
/// operation is deleted, and its end (here: it stops without a result)
/// lands after the deletion. The end goes with the operation all the same.
#[test]
fn a_late_worker_end_of_a_deleted_operation_is_not_kept() {
    let mut h = seeded();
    let (tx, rx) = mpsc::channel();
    h.state_mut().state.gen_jobs.run_with("Contour1", rx);
    h.run_steps(1);
    h.state_mut().state.pending.push_back(CommandKind::DeleteOperation("Contour1".into()));
    h.run_steps(3);
    assert!(model::find_by_name(&h.state().state.world, "Contour1").is_none(), "deleted");
    assert!(h.state().state.gen_jobs.lost().is_empty(), "nothing ended yet");
    drop(tx);
    h.run_steps(3);
    let st = &h.state().state;
    assert!(st.gen_jobs.lost().is_empty(), "the late end is not kept: {:?}", st.gen_jobs.lost());
    assert!(st.gen_jobs.ended().iter().all(|j| j.name != "Contour1"), "nor logged");
}

/// The review's stale pass: moving a setup's work offset (the undoable
/// `SetWcsOrigin`) changes no stamp, state word or machine, but the machine
/// check judges the moves in that offset. The cached rows follow it, and
/// its undo and redo, with no other edit counted (`doc_version` unchanged).
#[test]
fn a_work_offset_edit_recomputes_the_cached_travel() {
    let mut state = two_setups(false);
    assert_eq!(state.check_rows()[1].verdict, Verdict::Passed, "control: inside the stroke");
    let far = Location { pos: Point3::new(5000.0, 0.0, 0.0), ..Location::default() };
    let cmd = SetWcsOrigin::for_setup(&state.world, Some("Setup2"), far).expect("offset");
    state.history.execute(&state.world, cmd);
    let moved = checks::collect(&state);
    assert_eq!(moved[1].verdict, Verdict::Failed, "the far offset puts travel out of the stroke: {moved:?}");
    assert_eq!(state.check_rows(), moved, "the cache follows the offset");
    assert!(state.history.undo(&state.world), "undo");
    assert_eq!(state.check_rows(), checks::collect(&state), "and its undo");
    assert_eq!(state.check_rows()[1].verdict, Verdict::Passed);
    assert!(state.history.redo(&state.world), "redo");
    assert_eq!(state.check_rows(), checks::collect(&state), "and its redo");
    assert_eq!(state.check_rows()[1].verdict, Verdict::Failed);
}

/// The frame-cost rule (#2238): a still frame computes no Checks rows; a
/// changed input computes them once.
#[test]
fn the_checks_rows_compute_once_for_each_input_change() {
    let mut h = seeded();
    open_card(&mut h);
    h.get_by_label("Checks \u{b7} 1 failed").click();
    h.run_steps(3);
    let still = h.state().state.checks_cache.computed();
    assert!(still >= 1, "computed for the first frame");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.computed(), still, "a still frame computes nothing");
    make_stale(&mut h);
    h.run_steps(3);
    assert_eq!(h.state().state.checks_cache.computed(), still + 1, "a changed input computes once");
    h.run_steps(10);
    assert_eq!(h.state().state.checks_cache.computed(), still + 1);
}
