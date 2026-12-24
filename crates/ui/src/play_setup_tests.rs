//! A playback of a job with two setups shows each operation on the part as its
//! own setup holds it (`play_setup`): in the middle of each setup, at the border
//! in both directions, after a jump, and with the simulation closed again.
//! Gate map: covers ui::play_setup, ui::egui_app::world, ui::incoming_view, ui::stock_as_left.
//! Provenance: our own tests over our own scene.

use camcraft_app::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, GenerateOperation, ImportModel, SetOperationSetup, SetStock};
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::setup;
use camcraft_app::sim::{OpStarts, Script};
use camcraft_app::stock::StockShape;

use crate::state::{Sim, State};
#[path = "play_blank_tests.rs"]
mod blank;

/// A plate of 100 x 60 x 20 with a step of 30 x 60 x 20 on it, a Face in Setup1
/// and one in Setup2, where the part is turned over.
pub(crate) fn turned_job() -> State {
    turned_job_to(41.0)
}

/// [`turned_job`] with the Face of Setup1 at `cut`: the top of the part is 40.
fn turned_job_to(cut: f64) -> State {
    turned_job_in(2.0, cut)
}

/// The turned job in a block that is `over` larger than the part above and
/// below; Face2 takes half of that.
fn turned_job_in(over: f64, cut: f64) -> State {
    let mut state = State::new();
    let w = &state.world;
    let h = &mut state.history;
    let mut mesh = cube(Point3::new(0.0, 0.0, 0.0), Point3::new(100.0, 60.0, 20.0));
    let step = cube(Point3::new(0.0, 0.0, 20.0), Point3::new(30.0, 60.0, 40.0));
    mesh.facets = mesh.facets.iter().chain(step.facets.iter()).cloned().collect();
    h.execute(w, ImportModel::from_mesh("part", mesh));
    h.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    let at = Location { pos: Point3::new(50.0, 30.0, -over), ..Location::default() };
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 104.0, dy: 64.0, dz: 40.0 + 2.0 * over }, at).expect("stock"));
    h.execute(w, CreateSetup::new(w, None, Some("Setup1")).expect("Setup2"));
    h.execute(w, AlignPartToSetup::angles(w, "Setup2", [180.0, 0.0, 0.0]).expect("turned over"));
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("tool").1;
    h.execute(w, AddTool::new(w, "EM", tool).expect("tool"));
    for (name, of, cut) in [("Face1", "Setup1", cut), ("Face2", "Setup2", 40.0 + over * 0.5)] {
        let face = OpParams::Face {
            floor_stock: 0.0,
            holes: Default::default(),
            blend_turns: false,
            blend_radius: None,
            tilt: None,
            stepover: 6.0,
            clearance_z: Height::fixed(60.0),
            cut_z: Height::fixed(cut),
            top_z: None,
            stepdown: None,
            feed: 1200.0,
            plunge_feed: 300.0,
            climb: true,
            picks: Default::default(),
        };
        h.execute(w, CreateOperation::new(w, name, "EM", SrcRef::Stock, face).expect("face"));
        if let Ok(go) = SetOperationSetup::new(w, name, Some(of)) {
            h.execute(w, go);
        }
        h.execute(w, GenerateOperation::new(w, name).expect("generate"));
    }
    camcraft_app::commands::ActivateSetup::new(w, Some("Setup2")).expect("Setup2").follow(w);
    state.doc_version += 1;
    state
}

fn play(state: &mut State, t: f64) -> std::sync::Arc<Script> {
    state.sim = Some(Sim { t, playing: false, speed: 1.0 });
    crate::egui_app::shell::cached_script(state)
}

/// How wide the top of the drawn part is in X: 30 with the step up (Setup1),
/// 100 with the plate up (Setup2).
fn top(state: &State) -> f32 {
    let scene = crate::egui_app::world::collect(state);
    let part = scene.parts.iter().find(|p| !p.stock && !p.fill).expect("the part");
    let high = part.verts.iter().map(|v| v[2]).fold(f32::MIN, f32::max);
    let xs: Vec<f32> = part.verts.iter().filter(|v| v[2] > high - 1e-3).map(|v| v[0]).collect();
    xs.iter().copied().fold(f32::MIN, f32::max) - xs.iter().copied().fold(f32::MAX, f32::min)
}

fn near(got: f32, want: f32, what: &str) {
    assert!((got - want).abs() < 1e-2, "{what}: {got} for {want}");
}

#[test]
fn the_view_shows_the_part_as_the_playing_setup_holds_it() {
    let mut state = turned_job();
    near(top(&state), 100.0, "no simulation: the active Setup2, turned over");
    let sc = play(&mut state, 0.0);
    let starts = OpStarts::of(&sc);
    let border = starts.as_slice().iter().find(|(op, _)| sc.ops[*op] == "Face2").expect("Face2 plays").1;
    assert!(border > 0.0 && border < sc.total);
    let (steps, docs, user) = (state.history.done_len(), state.doc_version, setup::stored_active(&state.world));
    let (one, two) = (border * 0.5, (border + sc.total) * 0.5);
    // The start, the middle of each setup, the border both ways, a jump back, the end.
    let walk = [
        (0.0, "Setup1", 30.0),
        (one, "Setup1", 30.0),
        (border - 1e-6, "Setup1", 30.0),
        (border + 1e-6, "Setup2", 100.0),
        (two, "Setup2", 100.0),
        (border - 1e-6, "Setup1", 30.0),
        (sc.total, "Setup2", 100.0),
        (one, "Setup1", 30.0),
    ];
    for (t, of, width) in walk {
        play(&mut state, t);
        assert_eq!(super::playing(&state).map(|(_, s)| s).as_deref(), Some(of), "at {t}");
        near(top(&state), width, of);
        assert_eq!(setup::stored_active(&state.world), user, "the user's active setup stands");
    }
    assert_eq!((state.history.done_len(), state.doc_version), (steps, docs), "no undo step, no change");
    state.sim = None;
    near(top(&state), 100.0, "closed: the active setup again");
    camcraft_app::commands::ActivateSetup::new(&state.world, Some("Setup1")).expect("Setup1").follow(&state.world);
    state.doc_version += 1;
    near(top(&state), 30.0, "and a new active setup is followed");
}

/// The stock, the work zero and the paths come from the playing setup too, and
/// a document that never chose an active setup keeps that.
#[test]
fn everything_in_the_view_follows_and_the_cursor_is_put_back() {
    let mut state = turned_job();
    let sc = play(&mut state, 0.0);
    let last = sc.total;
    let drawn = |state: &State| {
        super::seen(state, || (state.op_hidden_by_setup("Face1"), state.op_hidden_by_setup("Face2"), setup::active(&state.world)))
    };
    assert_eq!(drawn(&state), (false, true, Some("Setup1".to_owned())));
    play(&mut state, last);
    assert_eq!(drawn(&state), (true, false, Some("Setup2".to_owned())));
    setup::set_active(&state.world, None);
    let inside = super::seen_mut(&mut state, |state| setup::active(&state.world));
    assert_eq!((inside.as_deref(), setup::stored_active(&state.world)), (Some("Setup2"), None));
}

/// With Face2 selected, its region and its height planes stand in the view while
/// Setup2 plays, and not on the block of Setup1.
#[test]
fn the_region_of_the_selected_operation_stays_in_its_setup() {
    let mut state = turned_job();
    state.pending.push_back(crate::state::CommandKind::Select(Some("Face2".into())));
    state.drain_actions();
    state.sync_ops_ui();
    let end = play(&mut state, 0.0).total;
    let drawn = |state: &State| super::seen(state, || (crate::interact::shown_regions(state).len(), !crate::interact::height_planes(state).is_empty()));
    assert_eq!(drawn(&state), (0, false), "Setup1 plays");
    play(&mut state, end);
    assert_eq!(drawn(&state), (1, true), "Setup2 plays");
}

/// Whether the cut stock of the view has material at `(x, 30, z)`, in the frame
/// of the setup that plays, with the playhead at `t`.
fn stands(state: &mut State, t: f64, x: f64, z: f64) -> bool {
    play(state, t);
    let since = std::time::Instant::now();
    loop {
        crate::actions::ensure_field_view(state);
        if let Some(Err(why)) = &state.field_view {
            panic!("at {t}: {why}");
        }
        // The picture stays uncut while the removal is calculated.
        if !crate::play_precalc::holds_playhead(state)
            && state.field_play.as_ref().is_some_and(|p| !p.needs_poll())
            && let Some(Ok(view)) = &state.field_view
        {
            return view.stock.distance(Point3::new(x, 30.0, z)) < 0.0;
        }
        assert!(since.elapsed() < std::time::Duration::from_secs(120), "the removal does not land at {t}");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The stock removal of each setup that starts from its own block. The block is
/// 10 mm over the part above and below and each Face takes 5 mm of it; the
/// points are more than one cell of the drawn stock (1 mm) from each surface.
#[test]
fn a_setup_with_its_own_block_is_cut_in_the_view() {
    let mut state = turned_job_in(10.0, 45.0);
    let own = camcraft_app::commands::SetSetupStockSource::new(&state.world, "Setup2", camcraft_app::setup_stock::StockSource::Own).expect("its own block");
    state.history.execute(&state.world, own);
    state.history.execute(&state.world, GenerateOperation::new(&state.world, "Face2").expect("Face2 again"));
    state.doc_version += 1;
    let sc = play(&mut state, 0.0);
    let border = OpStarts::of(&sc).as_slice().iter().find(|(op, _)| sc.ops[*op] == "Face2").expect("Face2 plays").1;
    let (before, after, end, x) = (border - 1e-6, border + 1e-6, sc.total, 60.0);
    let (top, under_the_cut, bottom) = (47.5, 42.5, -7.5);
    assert!(stands(&mut state, 0.0, x, top), "the raw block of Setup1");
    assert!(!stands(&mut state, before, x, top), "Face1 cut it");
    assert!(stands(&mut state, before, x, under_the_cut) && stands(&mut state, before, x, bottom), "and no more");
    assert!(stands(&mut state, after, x, top) && stands(&mut state, after, x, bottom), "the raw block of Setup2");
    assert!(!stands(&mut state, end, x, top) && stands(&mut state, end, x, under_the_cut), "Face2 cut it");
    assert!(!stands(&mut state, before, x, top), "back over the border: Setup1 again");
    assert_eq!(super::uncut_note(&state), None, "the view draws the cuts");
}

/// The removal runs through a border where the part is turned over: Setup2
/// starts from what Setup1 leaves, and cuts that. The volume of the picture is
/// the one of the body that the checks carry.
#[test]
fn the_stock_that_is_taken_over_is_cut_on() {
    let mut state = turned_job_in(10.0, 45.0);
    let sc = play(&mut state, 0.0);
    let border = OpStarts::of(&sc).as_slice().iter().find(|(op, _)| sc.ops[*op] == "Face2").expect("Face2 plays").1;
    let (before, after, end, x) = (border - 1e-6, border + 1e-6, sc.total, 60.0);
    let (top, under_the_cut, bottom, over_the_cut) = (47.5, 42.5, -7.5, -2.5);
    assert!(!stands(&mut state, before, x, top) && stands(&mut state, before, x, bottom), "Face1 cut the top");
    // Turned over about the centre of the part (Z 20): that face lies at Z -5.
    assert!(stands(&mut state, after, x, top), "the other side is raw");
    assert!(!stands(&mut state, after, x, bottom) && stands(&mut state, after, x, over_the_cut), "what Setup1 cut is gone, and no more");
    let Some(Ok(view)) = &state.field_view else { panic!("the view") };
    let steps = |lo: f64, n: i32| (0..n).map(move |i| lo + f64::from(i));
    let cubes = steps(-3.5, 108).flat_map(|x| steps(-3.5, 68).flat_map(move |y| steps(-11.5, 63).map(move |z| Point3::new(x, y, z))));
    let shown = cubes.filter(|p| view.stock.distance(*p) < 0.0).count() as f64;
    let checks = camcraft_app::setup_stock::incoming(&state.world, "Setup2").expect("a body").volume;
    assert!((shown - checks).abs() < 0.015 * checks, "the picture has {shown:.0} mm3, the checks {checks:.0} mm3");
    assert!(!stands(&mut state, end, x, top) && stands(&mut state, end, x, under_the_cut), "Face2 cut its side");
    assert!(!stands(&mut state, end, x, bottom), "and the side of Setup1 stays cut");
    assert_eq!(super::uncut_note(&state), None, "nothing is left out");
    // The sheet of the measured body and the block of Setup2 are not drawn too.
    crate::incoming_view::refresh(&mut state);
    assert_eq!(super::seen(&state, || crate::incoming_view::mesh(&state).map(<[_]>::len)), None);
    assert!(crate::egui_app::world::collect(&state).parts.iter().all(|p| !p.stock));
    assert!(!stands(&mut state, before, x, top) && stands(&mut state, before, x, bottom), "back over the border: Setup1 again");
}

/// A part that is put on its side is no turn of this view: it shows the stock as
/// the checks measured it, without the cuts of Setup2, and says so.
#[test]
fn a_part_on_its_side_shows_the_measured_stock_and_says_so() {
    let mut state = turned_job_in(10.0, 45.0);
    let side = AlignPartToSetup::angles(&state.world, "Setup2", [90.0, 0.0, 0.0]).expect("on its side");
    state.history.execute(&state.world, side);
    state.history.execute(&state.world, GenerateOperation::new(&state.world, "Face2").expect("Face2 again"));
    state.doc_version += 1;
    let end = play(&mut state, 0.0).total;
    play(&mut state, end);
    crate::actions::ensure_field_view(&mut state);
    crate::incoming_view::refresh(&mut state);
    assert!(state.field_play.is_none() && matches!(state.field_view, Some(Err(_))));
    let note = super::uncut_note(&state).expect("a word");
    assert_eq!(note, "The view shows the stock as Setup1 leaves it, without the cuts of Setup2: the part is put on its side. The checks do cover them.");
    assert!(super::seen(&state, || crate::incoming_view::mesh(&state).is_some()), "the measured body stands there");
}

/// One setup: nothing changes, the simulation cuts its stock as before.
#[test]
fn a_job_with_one_setup_has_no_playing_setup() {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.drain_actions();
    play(&mut state, 0.0);
    assert_eq!(super::playing(&state), None);
}

/// The picture stood in the frame of the active setup, the results never did:
/// the program verdict and the fixture findings of the turned job are the same
/// with each setup active, and a gouge and a struck clamp of Setup1 are found
/// in both cases.
#[test]
fn the_results_do_not_read_the_active_setup() {
    use camcraft_app::commands::{ImportFixture, SetSetupStockSource};
    let read = |state: &State| {
        let of = |active: &str| {
            camcraft_app::commands::ActivateSetup::new(&state.world, Some(active)).expect("a setup").follow(&state.world);
            let sim = camcraft_app::stock_sim::simulate_document(&state.world).expect("a verdict");
            let fixtures = camcraft_app::posting::fixture_findings(&state.world).expect("the fixture walk");
            let hits: Vec<String> = fixtures.hits.iter().map(|(op, w)| format!("{op}: {w:?}")).collect();
            // `dev` is not compared as a number: a cell with no verdict is NaN.
            let cells: Vec<u64> = sim.dev.dev.iter().map(|d| d.to_bits()).collect();
            let facts = format!(
                "gouge {} {} {} at {:?}, rest {} {} {} at {:?}, off part {:?}, unjudged {:?}",
                sim.dev.gouge_cells, sim.dev.gouge_volume, sim.dev.max_gouge, sim.dev.max_gouge_at, sim.dev.rest_cells, sim.dev.rest_volume,
                sim.dev.max_rest, sim.dev.max_rest_at, sim.off_part, fixtures.unjudged
            );
            (facts, cells, hits, sim.dev.gouge_cells)
        };
        let (one, two) = (of("Setup1"), of("Setup2"));
        assert_eq!(one, two, "the same results with Setup1 and with Setup2 active");
        one
    };
    use camcraft_app::setup_stock::StockSource::{FromPrevious, Own};
    for source in [FromPrevious, Own] {
        for (cut, gouges) in [(41.0, false), (37.0, true)] {
            let mut state = turned_job_to(cut);
            // A part that is turned over takes what Setup1 leaves by itself.
            assert_eq!(camcraft_app::setup_stock::effective(&state.world, "Setup2"), Some(FromPrevious));
            if source == Own {
                let own = SetSetupStockSource::new(&state.world, "Setup2", Own).expect("its own block");
                state.history.execute(&state.world, own);
                state.history.execute(&state.world, GenerateOperation::new(&state.world, "Face2").expect("Face2 again"));
            }
            let (facts, _, hits, gouged) = read(&state);
            assert_eq!(gouged > 0, gouges, "Setup1 cuts to {cut}, Setup2 on {source:?}: {facts}");
            assert!(hits.is_empty(), "no clamp yet: {hits:?}");
            // A clamp of Setup1 in the way of Face1; Setup2 does not have it.
            let clamp = ImportModel::from_mesh("Clamp", cube(Point3::new(45.0, 25.0, 38.0), Point3::new(55.0, 35.0, 55.0)));
            state.history.execute(&state.world, ImportFixture::new(&state.world, clamp, Some("Setup1")).expect("a clamp"));
            let (_, _, hits, _) = read(&state);
            assert!(!hits.is_empty() && hits.iter().all(|h| h.starts_with("Face1: ")), "only Setup1 strikes it: {hits:?}");
        }
    }
}

/// At the border into a setup that takes the stock over, the body is measured on
/// a worker: the playhead waits, no stock is drawn meanwhile, the card says why,
/// and the result is the one of the window, kept for the document version.
#[test]
fn the_border_waits_for_the_stock_and_the_window_does_not() {
    let mut state = turned_job_in(10.0, 45.0);
    let end = play(&mut state, 0.0).total;
    play(&mut state, end);
    state.drain_actions();
    let body = |state: &State| super::seen(state, || crate::incoming_view::mesh(state).map(<[_]>::to_vec));
    let here = body(&state).expect("measured in the window");
    let stocks = |state: &State| crate::egui_app::world::collect(state).parts.iter().filter(|p| p.stock).count();
    assert!(stocks(&state) > 0 && !crate::play_precalc::holds_playhead(&state));

    state.post_jobs.background = true;
    state.doc_version += 1;
    let measured = state.incoming_view.measured;
    play(&mut state, end);
    for _ in 0..2 {
        state.drain_actions();
    }
    assert!(state.incoming_view.job.busy(), "a worker measures");
    assert!(crate::play_precalc::holds_playhead(&state), "the playhead waits");
    crate::play_precalc::advance_playhead(&mut state, -1.0, end);
    assert_eq!(state.sim.map(|s| s.t), Some(end));
    assert_eq!((stocks(&state), body(&state)), (0, None), "no stock of the other setup and no old one");
    assert_eq!(super::uncut_note(&state).as_deref(), Some("Setup2: calculating what Setup1 leaves"));

    // A change of the document stops it; the next one is for the new version.
    state.doc_version += 1;
    play(&mut state, end);
    let since = std::time::Instant::now();
    while crate::play_precalc::holds_playhead(&state) {
        state.drain_actions();
        assert!(since.elapsed() < std::time::Duration::from_secs(120), "no answer");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(state.incoming_view.measured, measured + 1, "only the last version counts");
    assert_eq!(body(&state).expect("the body"), here, "the same body as in the window");
    assert!(!state.incoming_view.job.busy() && stocks(&state) > 0);
    // Back into Setup1 and again over the border: kept.
    play(&mut state, 0.0);
    state.drain_actions();
    play(&mut state, end);
    state.drain_actions();
    assert_eq!((state.incoming_view.measured, crate::play_precalc::holds_playhead(&state)), (measured + 1, false));
    // The end of the playback stops a job.
    state.doc_version += 1;
    play(&mut state, end);
    state.drain_actions();
    assert!(state.incoming_view.job.busy());
    state.sim = None;
    state.pending.push_back(crate::state::CommandKind::Select(None));
    state.drain_actions();
    assert!(!state.incoming_view.job.busy());
}

/// A playback costs the moving tool, not the document: over 60 frames in the
/// setup that takes the stock over, the sheet is converted once, and the models
/// and the stock are uploaded once. A new measurement converts again.
#[test]
fn sixty_frames_convert_and_upload_the_carried_stock_once() {
    let mut state = turned_job_in(10.0, 45.0);
    let sc = play(&mut state, 0.0);
    let border = OpStarts::of(&sc).as_slice().iter().find(|(op, _)| sc.ops[*op] == "Face2").expect("Face2 plays").1;
    let mut gate = crate::egui_app::scene_gate::SceneGate::default();
    let mut run = |state: &mut State| {
        let (mut documents, mut tools) = (0, 0);
        for i in 0..60 {
            play(state, border + 0.05 + f64::from(i) * 0.02);
            state.drain_actions();
            let scene = crate::egui_app::world::collect(state);
            assert!(scene.parts.iter().any(crate::viewport::is_incoming) && scene.tool.is_some());
            let changed = gate.changed(&scene);
            documents += usize::from(changed.document);
            tools += usize::from(changed.tool);
        }
        (documents, tools > 40, gate.document_walks())
    };
    assert_eq!(run(&mut state), (1, true, 1), "one upload, one walk, and the tool moves");
    assert_eq!(state.incoming_view.converted, 1);
    assert_eq!(run(&mut state), (0, true, 1), "the next 60 frames cost none");
    state.doc_version += 1;
    run(&mut state);
    assert_eq!(state.incoming_view.converted, 2, "a new measurement is a new sheet");
}

/// While the view shows another setup than the active one, it changes nothing:
/// a drag of the part would be read in the shown frame and land in the active
/// one, which here is turned over, so the part would go the other way.
#[test]
fn the_view_of_another_setup_takes_no_pick_and_no_drag() {
    let mut state = turned_job();
    state.pending.push_back(crate::state::CommandKind::Select(Some("part".into())));
    state.drain_actions();
    state.move_handles = true;
    let end = play(&mut state, 0.0).total;
    let drag = || crate::move_drag::BodyDrag { name: "part".into(), axis: 2, origin: [0.0; 3], start_t: 0.0, raw_delta: 5.0, delta: 5.0 };
    let look = |state: &mut State| {
        state.body_drag = Some(drag());
        super::seen_mut(state, |state| {
            crate::move_drag::release(state);
            super::pick_at(state, [1.0, 1.0], Default::default());
            crate::move_drag::one_part(state).is_some()
        })
    };
    assert!(!look(&mut state), "no handles while Setup1 plays");
    assert!(state.pending.is_empty(), "no move and no selection is queued");
    assert!(state.status.contains("the simulation shows Setup1"), "{}", *state.status);
    // Setup2 is active: while it plays, and with the simulation closed, all works as before.
    play(&mut state, end);
    assert!(look(&mut state) && !state.pending.is_empty(), "Setup2 plays");
    state.pending.clear();
    play(&mut state, 0.0);
    look(&mut state);
    state.sim = None;
    assert!(look(&mut state) && !state.pending.is_empty(), "closed");
}

/// The verdict is in the frame of the last setup: its sheet, rings and buttons
/// stand in the view while that setup plays, and not on the part of Setup1.
#[test]
fn the_verdict_stands_in_the_setup_that_the_program_ends_in() {
    let mut state = turned_job();
    state.program_sim = Some(camcraft_app::stock_sim::simulate_document(&state.world).expect("a verdict"));
    assert!(super::verdict(&state).is_some(), "no simulation");
    let end = play(&mut state, 0.0).total;
    assert!(super::verdict(&state).is_none(), "Setup1 plays");
    assert!(crate::play_precalc::stock_drawn_uncut(&state), "and its raw block is drawn");
    play(&mut state, end);
    assert!(super::verdict(&state).is_some(), "Setup2 plays");
}
