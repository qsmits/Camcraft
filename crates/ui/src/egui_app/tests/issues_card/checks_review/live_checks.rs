//! Provenance: CamCraft test fixtures for the live first-traverse Checks verdict.

use super::*;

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
    // The part under the face: the cuts are checked against it.
    let part = cube(Point3::new(45.0, 25.0, 0.0), Point3::new(75.0, 55.0, 8.0));
    hist.execute(w, camcraft_app::commands::ImportModel::from_mesh("part", part));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("tool");
    hist.execute(w, AddTool::new(w, TOOL, tool).expect("add tool"));
    // A mill, so the Fixture check runs (without a machine it does not).
    let axis = |name: &str| AxisLimits { name: name.into(), travel: Some((-1000.0, 1000.0)), ..Default::default() };
    let mill = Machine { kind: Some("mill".into()), axes: vec![axis("X"), axis("Y"), axis("Z")], ..Default::default() };
    hist.execute(w, LoadMachine::new(w, "mill.mch".to_owned(), Some(mill)).expect("document machine"));
    if let Some(top) = clamp {
        let block = cube(Point3::new(150.0, 150.0, 0.0), Point3::new(160.0, 160.0, top)).facets;
        let e = camcraft_app::testkit::model_with(w, "Clamp1", block.to_vec().into());
        camcraft_app::testkit::pin_rev(w, &e, 1);
        hist.execute(w, TagFixture::new(w, "Clamp1", None).expect("tag"));
    }
    let face = OpParams::Face {
        floor_stock: 0.0,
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
/// The clearance plane Z9.5 is under the stock top Z10 (and over the cut at
/// Z9: Face refuses a clearance at or under its first cut, #6549): Collision fails and
/// the post holds the op. Above it (Z30), both checks pass.
#[test]
fn a_low_first_traverse_into_the_stock_fails_collision() {
    assert_eq!(verdicts(&first_traverse_job(9.5, None)).0, Verdict::Failed);
    assert_eq!(verdicts(&first_traverse_job(9.5, None)).2, Word::PostRefused);
    let (collision, fixture, word) = verdicts(&first_traverse_job(30.0, None));
    // No clamp in this job: the machine table alone was judged, never "passed".
    assert_eq!((collision, fixture), (Verdict::Passed, Verdict::Partial));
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

#[test]
fn a_suppressed_incomplete_path_still_fails_live_collision() {
    let mut state = first_traverse_job(9.5, None);
    let w = &state.world;
    let e = model::find_by_name(w, "Face1").expect("op");
    let mut path = model::toolpath_of(w, &e).expect("generated").path;
    path.skipped = 1;
    // Remove the generation findings so the collision can only come from the live check.
    e.entity_view(w).set(Toolpath::new(path, Vec::new()));
    let suppress = camcraft_app::commands::EditOperationParams::with_suppressed(w, "Face1", true).expect("suppress");
    state.history.execute(w, suppress);

    let (collision, _, word) = verdicts(&state);
    assert_eq!(word, Word::Suppressed, "the row says it is out of the program");
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    assert_eq!(OperationState::of(&state.world, &e).path, Word::Incomplete, "the suppressed path remains current");
    assert_eq!(collision, Verdict::Failed, "the live collision remains visible");
}

/// A switch of the document's post moves the hold's key and the live
/// verdict, with no edit revision bump (a direct world edit): the Klartext
/// post traverses at the axis top (safe), the built-in one does not.
#[test]
fn a_switch_of_the_document_post_moves_the_hold_key_and_the_live_hold() {
    use camcraft_app::schema::PostRef;
    let state = first_traverse_job(30.0, Some(50.0));
    let e = model::find_by_name(&state.world, "Face1").expect("op");
    state.world.set(PostRef::Named("Heidenhain Klartext".into()));
    let (safe_key, safe_hold) = (camcraft_app::operation::hold_inputs(&state.world, &e), camcraft_app::operation::post_hold(&state.world, &e));
    state.world.set(PostRef::Builtin);
    let (key, hold) = (camcraft_app::operation::hold_inputs(&state.world, &e), camcraft_app::operation::post_hold(&state.world, &e));
    assert_ne!(safe_key.first_traverse_revision, key.first_traverse_revision, "the post is part of the key");
    assert!(hold.blocking > safe_hold.blocking, "{safe_hold:?} then {hold:?}");
}

#[test]
fn review_n7_suppressed_cut_is_an_issue_before_post() {
    let mut state = first_traverse_job(30.0, None);
    let w = &state.world;
    let e = model::find_by_name(w, "Face1").expect("first face");
    let op = model::operation_of(w, &e).expect("operation");
    state.history.execute(w, CreateOperation::new(w, "Face2", TOOL, SrcRef::Stock, op.params).expect("second face"));
    state.history.execute(w, GenerateOperation::new(w, "Face2").expect("generate second face"));
    state.history.execute(w, camcraft_app::commands::EditOperationParams::with_suppressed(w, "Face1", true).expect("suppress"));
    state.doc_version += 1;
    let deps = camcraft_app::active_program::suppressed_dependencies(w);
    assert!(deps.iter().any(|d| d.name == "Face2" && d.gone == "Face1"), "{deps:?}");
    let rows = crate::egui_app::issues_card::rows::collect(&state);
    assert!(rows.iter().any(|r| r.say.stops && r.cause.contains("suppressed Face1") && r.operation() == Some("Face2")), "{rows:?}");
}

#[test]
fn review_s1_moved_fixture_is_not_passed() {
    use camcraft_app::commands::MoveFixture;
    use camcraft_app::geometry::IDENTITY_Q;
    let mut state = first_traverse_job(30.0, Some(10.0));
    let w = &state.world;
    let moved = Location { pos: Point3::new(-90.0, -110.0, 0.0), rot: IDENTITY_Q };
    state.history.execute(w, MoveFixture::new(w, "Clamp1", moved).expect("move clamp"));
    state.doc_version += 1;
    let hits = camcraft_app::posting::fixture_findings(w).expect("current toolpath");
    assert!(!hits.hits.is_empty(), "the live fixture walk finds the hit: {hits:?}");
    let (_, fixture, word) = verdicts(&state);
    assert_eq!(fixture, Verdict::Failed, "the Checks line must agree with the live fixture walk");
    assert_eq!(word, Word::CheckAgain, "the cut remains current but workholding changed");
    let hold = camcraft_app::posting::post_hold(&state.world, false);
    assert!(hold.is_err(), "the post still refuses");
    let verdict = crate::egui_app::post_dialog_tabs::post_verdict::of_hold(&state, &hold);
    let checks = state.check_rows();
    let lines = crate::egui_app::post_dialog_tabs::readiness::lines(&state, None, &verdict, &checks);
    let check = lines.iter().find(|line| line.subject == "Checks").expect("checks line");
    assert!(check.facts.contains("Fixture failed") && !check.facts.contains("passed"), "{check:?}");
    state.history.undo(&state.world);
    state.doc_version += 1;
    assert_ne!(verdicts(&state).2, Word::CheckAgain, "undo restores the judged workholding");
}

#[test]
fn review_s2_release_frame_probe() {
    use std::time::Instant;
    use crate::egui_app::tests::{ShellUi, frame};
    let mut sh = ShellUi::blank();
    sh.state = first_traverse_job(30.0, None);
    let mut h = crate::egui_app::tests::Harness::builder()
        .with_size(egui::vec2(1366.0, 768.0)).build_ui_state(frame, sh);
    let idle = |label: &str, h: &mut crate::egui_app::tests::pane_fold::H| {
        h.run_steps(3);
        let started = Instant::now();
        let (_, costs) = crate::frame_cost::record(|| {
            for _ in 0..30 { h.step(); }
        });
        println!("REVIEW S2 {label} mean {:.3}ms costs {costs:?}", started.elapsed().as_secs_f64()*1000.0/30.0);
        costs.iter().filter(|c| c.name == "operation_state/derive").map(|c| c.count).sum::<u32>()
    };
    let one = idle("one setup one face", &mut h);
    h.state_mut().state = super::two_setups(false);
    let two = idle("two setups two faces", &mut h);
    crate::egui_app::tests::issues_card::open_card(&mut h);
    let issues = idle("Issues open", &mut h);
    h.state_mut().state.pending.push_back(crate::state::CommandKind::PostProgramDialog);
    let post = idle("Post open", &mut h);
    assert_eq!([one, two, issues, post], [0; 4], "idle frames must reuse derived operation states");
}

/// The hold and Checks rows must expire even when a writer bypassed the
/// UI edit counter. Repeat the same request to prove it is cached.
fn check_changed_input(edit: impl FnOnce(&mut State)) {
    use crate::egui_app::issues_card::checks_cache::Key;
    use crate::egui_app::post_dialog::PostDialogState;
    let mut state = first_traverse_job(30.0, None);
    state.post_jobs.background = false;
    let initial = PostDialogState::open(&state);
    let _ = state.hold_verdict(&initial);
    let _ = state.check_rows();
    let key = Key::of(&state);
    let (holds, checks) = (state.post_jobs.hold.in_window, state.checks_cache.computed());
    let _ = state.hold_verdict(&initial);
    let _ = state.check_rows();
    assert_eq!((state.post_jobs.hold.in_window, state.checks_cache.computed()), (holds, checks));
    edit(&mut state);
    assert_ne!(Key::of(&state), key, "the display cache must see this input change");
    let changed = PostDialogState::open(&state);
    let _ = state.hold_verdict(&changed);
    let _ = state.check_rows();
    assert_eq!((state.post_jobs.hold.in_window, state.checks_cache.computed()), (holds + 1, checks + 1));
    let _ = state.hold_verdict(&changed);
    let _ = state.check_rows();
    assert_eq!((state.post_jobs.hold.in_window, state.checks_cache.computed()), (holds + 1, checks + 1));
}

#[test]
fn review_s2_document_invalidates_cached_verdict() {
    check_changed_input(|state| state.doc_version += 1);
}

#[test]
fn review_s2_tool_invalidates_cached_verdict() {
    check_changed_input(|state| {
        let w = &state.world;
        let mut tool = model::tool_of(w, &model::find_by_name(w, TOOL).expect("tool")).expect("tool data");
        tool.diameter *= 0.9;
        state.history.execute(w, camcraft_app::commands::ChangeTool::new(w, TOOL, tool).expect("change tool"));
    });
}

#[test]
fn review_s2_machine_invalidates_cached_verdict() {
    check_changed_input(|state| {
        let w = &state.world;
        let (_, mut mill) = camcraft_app::setup_mount::document_machine(w);
        mill.as_mut().expect("machine").axes[0].travel = Some((-20.0, 20.0));
        state.history.execute(w, LoadMachine::new(w, "smaller.mch".into(), mill).expect("machine"));
    });
}

#[test]
fn review_s2_post_invalidates_cached_verdict() {
    check_changed_input(|state| {
        let w = &state.world;
        state.history.execute(w, camcraft_app::commands::SelectPost::new(w, camcraft_app::schema::PostRef::Named("Heidenhain Klartext".into())).expect("post"));
    });
}

#[test]
fn review_s2_settings_invalidate_cached_verdict() {
    check_changed_input(|state| {
        let w = &state.world;
        let mut options = camcraft_app::posting::post_options(w);
        options.per_op = !options.per_op;
        camcraft_app::posting::post_options_set(w, options);
    });
}

#[test]
fn review_s2_external_post_edit_invalidates_cached_verdict() {
    use camcraft_app::schema::PostRef;
    use crate::egui_app::issues_card::checks_cache::Key;
    use crate::egui_app::post_dialog::PostDialogState;
    let mut state = first_traverse_job(30.0, None);
    state.post_jobs.background = false;
    let path = std::env::temp_dir().join(format!("camcraft-review-s2-{}.cps", std::process::id()));
    let script = camcraft_app::posting::builtin_post_text("Fanuc").expect("shipped post");
    std::fs::write(&path, script).expect("write test post");
    struct Remove(std::path::PathBuf);
    impl Drop for Remove {
        fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
    }
    let _remove = Remove(path.clone());
    let post = PostRef::File(path.to_string_lossy().into_owned());
    state.history.execute(&state.world, camcraft_app::commands::SelectPost::new(&state.world, post).expect("select post"));
    let dlg = PostDialogState::open(&state);
    let _ = state.hold_verdict(&dlg);
    let key = Key::of(&state);
    let count = state.post_jobs.hold.in_window;
    std::fs::write(&path, "function invalid(").expect("change mounted script outside the app");
    assert_ne!(Key::of(&state), key, "the mounted file changed without a document edit");
    let dlg = PostDialogState::open(&state);
    let verdict = state.hold_verdict(&dlg);
    assert_eq!(state.post_jobs.hold.in_window, count + 1);
    assert!(matches!(verdict, crate::egui_app::post_dialog_tabs::post_verdict::Verdict::Failed { .. }), "{verdict:?}");
    assert!(camcraft_app::posting::post_hold(&state.world, false).is_err(), "fresh posting refuses the broken script too");
}

#[test]
fn review_s1_a_clear_fixture_recheck_needs_no_regeneration() {
    use camcraft_app::commands::MoveFixture;
    use camcraft_app::geometry::IDENTITY_Q;
    let mut state = first_traverse_job(30.0, Some(10.0));
    let w = &state.world;
    let e = model::find_by_name(w, "Face1").expect("face");
    let before = model::with_toolpath(w, &e, |tp| tp.path_sig()).expect("path");
    let moved = Location { pos: Point3::new(10.0, 0.0, 0.0), rot: IDENTITY_Q };
    state.history.execute(w, MoveFixture::new(w, "Clamp1", moved).expect("move clamp"));
    state.doc_version += 1;
    assert_eq!(OperationState::read(&state, &e).word, Word::CheckAgain);
    let rows = state.check_rows();
    assert_eq!(rows.iter().find(|r| r.check == checks::Check::Fixture).expect("fixture check").verdict, Verdict::Passed);
    assert_ne!(OperationState::read(&state, &e).word, Word::CheckAgain);
    assert_eq!(model::with_toolpath(&state.world, &e, |tp| tp.path_sig()), Some(before));
}

#[test]
fn astra22_refused_fixture_walk_keeps_check_again_and_explains_why() {
    use crate::egui_app::{issues_card::rows, op_page, post_dialog_tabs::{post_verdict, readiness}};
    use camcraft_app::{commands::MoveFixture, geometry::IDENTITY_Q, posting};

    let mut state = first_traverse_job(30.0, Some(10.0));
    let w = &state.world;
    let first = model::find_by_name(w, "Face1").expect("first face");
    let op = model::operation_of(w, &first).expect("operation");
    state.history.execute(w, CreateOperation::new(w, "Face2", TOOL, SrcRef::Stock, op.params).expect("second face"));
    state.history.execute(w, GenerateOperation::new(w, "Face2").expect("generate second face"));
    // Put the clamp beside the stock (X80), in the overrun of the face mill.
    // Penetrating the stock would be an independent refusal by the seat check.
    let moved = Location { pos: Point3::new(-69.9, -110.0, 0.0), rot: IDENTITY_Q };
    state.history.execute(w, MoveFixture::new(w, "Clamp1", moved).expect("move clamp"));
    let hits = posting::fixture_findings(w).expect("both paths are current");
    assert!(hits.hits.iter().any(|(name, _)| name == "Face1"), "{hits:?}");

    // A migration note on another operation stops the walk before Face1.
    let second = model::find_by_name(w, "Face2").expect("second face");
    let mut meta = model::operation_meta_of(w, &second);
    meta.needs_review = vec!["Legacy rest settings were dropped".into()];
    second.entity_view(w).set(meta);
    state.doc_version += 1;
    let why = posting::fixture_findings(w).expect_err("the walk was refused");
    assert!(why.contains("Face2") && why.contains("needs review"), "{why}");
    let hold = posting::post_hold(w, false);
    assert!(hold.is_err());
    let verdict = post_verdict::of_hold(&state, &hold);
    assert_eq!(OperationState::read(&state, &first).word, Word::CheckAgain);
    let _before = rows::collect(&state); // prime Issues before opening Checks

    let checks = state.check_rows();
    let fixture = checks.iter().find(|r| r.check == checks::Check::Fixture).expect("fixture row");
    assert_eq!(fixture.verdict, Verdict::DidNotRun, "{fixture:?}, refused because {why}");
    assert!(fixture.cause.contains(&why), "{fixture:?}");
    assert_eq!(OperationState::read(&state, &first).word, Word::CheckAgain);
    let explains = |s: &str| s.contains("did not run") && s.contains("Face2") && s.contains("needs review");
    let issues = rows::collect(&state);
    assert!(issues.iter().any(|r| r.operation() == Some("Face1") && explains(&r.cause)), "{issues:?}");
    let (line, _, details) = op_page::status_text(&state, "Face1");
    assert!(explains(&line) || details.iter().any(|d| explains(d)), "{line} {details:?}");
    let lines = readiness::lines(&state, None, &verdict, &checks);
    let check = lines.iter().find(|l| l.subject == readiness::CHECKS).expect("Checks line");
    assert!(check.facts.contains("Fixture did not run") && explains(&check.facts), "{check:?}");

    let travel = checks.iter().find(|r| r.check == checks::Check::Travel).expect("travel row");
    assert_eq!(travel.verdict, Verdict::DidNotRun, "{travel:?}");
    assert!(travel.cause.contains(&why), "{travel:?}");
    let problems = posting::verification_report(&state.world).problems;
    assert!(problems.iter().any(|p| p.contains("Fixture check did not run") && p.contains(&why)), "{problems:?}");
}

#[test]
fn astra22_unjudged_stock_simulation_is_not_a_collision_pass() {
    // The generator judged the path, but the stock simulation cannot check a tilted move.
    let mut state = first_traverse_job(30.0, None);
    let w = &state.world;
    let face = model::find_by_name(w, "Face1").expect("face");
    let mut path = model::toolpath_of(w, &face).expect("generated path").path;
    let cut = path.moves.iter_mut().find(|m| m.kind == camcraft_app::cl::MoveKind::Feed).expect("cut");
    cut.axis = Some([0.6, 0.0, 0.8]);
    face.entity_view(w).set(Toolpath::new(path, Vec::new()));
    let sim = camcraft_app::posting::sim_clause(w);
    assert!(sim.problem.is_none(), "{sim:?}");
    let reason = sim.not_judged.expect("the simulation could not finish");
    assert!(reason.contains("posed moves"), "{reason}");
    let rows = state.check_rows();
    let collision = rows.iter().find(|r| r.check == checks::Check::Collision).expect("collision row");
    assert_eq!(collision.verdict, Verdict::DidNotRun, "{collision:?}");
    assert!(collision.cause.contains("posed moves"), "{collision:?}");
}

mod script;
