//! The law of the view: it never fades a fixture that the post gate names for the operation. One table of jobs;
//! for each job the gate is asked first (the scene must be one that the gate refuses, or accepts), then the view.
//! Provenance: our own tests over our own scene.

use super::*;
use camcraft_app::commands::{CreatePatternFolder, SetFixtureFixed, SetPatternInstanceEnabled};
use camcraft_app::fixture_clear::clear_of;
use camcraft_app::schema::{PatternKind, PatternOrder};

type At = (f64, f64, f64);

struct Job {
    name: &'static str,
    build: fn(&mut State, At),
    /// The fixtures that the job puts in the way of the operation: the gate must refuse them, the view must not fade them.
    struck: &'static [&'static str],
    /// The fixtures that the job leaves clear: the view must fade them (a view that never fades is no view).
    listed: &'static [&'static str],
}

fn regenerate(state: &mut State) {
    state.history.execute(&state.world, GenerateOperation::new(&state.world, "Face1").expect("regenerate"));
    state.doc_version += 1;
}

fn folder(state: &mut State, spacing: f64, off: Option<u32>) {
    let kind = PatternKind::Linear { dir: [0.0, -1.0, 0.0], count: 2, spacing };
    let w = &state.world;
    state.history.execute(w, CreatePatternFolder::new(w, &kind, PatternOrder::ByTool, &["Face1".to_owned()]).expect("folder"));
    if let Some(copy) = off {
        state.history.execute(w, SetPatternInstanceEnabled::new(w, "Pattern1", copy, false).expect("copy off"));
    }
    regenerate(state);
}

fn coarse(state: &mut State, name: &str, chord: Option<f64>) {
    let e = model::find_by_name(&state.world, name).expect("fixture");
    camcraft_app::model_fidelity::set(&state.world, &e, chord);
    state.doc_version += 1;
}

/// A clamp 1 mm clear of the cutter of the path (4 mm tool, 2 mm radius), at the end of the path in X.
fn beside_the_cutter(state: &mut State, name: &str, (_, y0, x1): At) {
    add_fixture(state, name, p(x1 + 3.0, y0, -5.0), p(x1 + 23.0, y0 + 60.0, 21.0));
}

const JOBS: &[Job] = &[
    Job { name: "one far clamp", build: |s, (x0, y0, x1)| add_fixture(s, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0)), struck: &[], listed: &["ClampFar"] },
    Job {
        name: "a jaw in the path, a clamp far away",
        build: |s, (x0, y0, x1)| {
            add_fixture(s, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
            add_fixture(s, "JawLo", p(x0 - 10.0, y0 - 25.0, -5.0), p(x1 + 10.0, y0 - 1.0, 21.0));
        },
        struck: &["JawLo"],
        listed: &["ClampFar"],
    },
    Job {
        name: "a fixed jaw in the path",
        build: |s, (x0, y0, x1)| {
            add_fixture(s, "JawLo", p(x0 - 10.0, y0 - 25.0, -5.0), p(x1 + 10.0, y0 - 1.0, 21.0));
            s.history.execute(&s.world, SetFixtureFixed::new(&s.world, "JawLo", true).expect("fixed"));
            s.doc_version += 1;
        },
        struck: &["JawLo"],
        listed: &[],
    },
    Job {
        name: "copy 2 of a pattern strikes the clamp",
        build: |s, (x0, y0, x1)| {
            add_fixture(s, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
            folder(s, 285.0, None);
        },
        struck: &["ClampFar"],
        listed: &[],
    },
    Job {
        name: "the copies of a pattern are clear",
        build: |s, (x0, y0, x1)| {
            add_fixture(s, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
            folder(s, 800.0, None);
        },
        struck: &[],
        listed: &["ClampFar"],
    },
    Job {
        name: "the copy that strikes is switched off",
        build: |s, (x0, y0, x1)| {
            add_fixture(s, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
            folder(s, 285.0, Some(2));
        },
        struck: &[],
        listed: &["ClampFar"],
    },
    Job {
        name: "a clamp 1 mm clear of the cutter, imported coarse",
        build: |s, at| {
            beside_the_cutter(s, "Clamp", at);
            coarse(s, "Clamp", Some(2.0));
        },
        struck: &["Clamp"],
        listed: &[],
    },
    Job { name: "the same clamp at full fidelity", build: |s, at| beside_the_cutter(s, "Clamp", at), struck: &[], listed: &["Clamp"] },
];

/// The fixtures that a problem of the gate names, for the operation.
fn gate_names(state: &State, fixtures: &[&str]) -> (Vec<String>, bool) {
    let problems: Vec<String> = camcraft_app::posting::verification_gate(&state.world).into_iter().filter(|t| t.contains("Face1")).collect();
    let named = fixtures.iter().filter(|f| problems.iter().any(|t| t.contains(**f))).map(|f| (*f).to_owned()).collect();
    (named, problems.iter().any(|t| t.to_lowercase().contains("fixture") || t.contains("strikes")))
}

#[test]
fn the_view_never_fades_a_fixture_that_the_post_gate_names_for_the_operation() {
    for job in JOBS {
        let (mut state, at) = face_world();
        (job.build)(&mut state, at);
        let all: Vec<&str> = job.struck.iter().chain(job.listed).copied().collect();
        let (named, refused) = gate_names(&state, &all);
        let clear = clear_of(&state.world, "Face1");
        // The scene is what the job says it is.
        assert_eq!(refused, !job.struck.is_empty(), "{}: the gate says {:?}", job.name, camcraft_app::posting::verification_gate(&state.world));
        // The law.
        for f in &named {
            assert!(!clear.contains(f), "{}: the gate names {f} and the view lists it clear: {clear:?}", job.name);
        }
        for f in job.struck {
            assert!(!clear.contains(&(*f).to_owned()), "{}: {f} is struck and the view lists it clear: {clear:?}", job.name);
        }
        // And the view is not a view that never fades.
        for f in job.listed {
            assert!(clear.contains(&(*f).to_owned()), "{}: {f} is clear and the view keeps it solid: {clear:?}", job.name);
        }
    }
}

/// A copy that strikes a clamp is the case of the post that the cached path (copy 1) does not show: the path
/// is up to date, the clamp stands 270 mm from copy 1, and the copy 285 mm away strikes it.
#[test]
fn a_pattern_copy_that_strikes_the_clamp_keeps_it_solid() {
    let (mut state, (x0, y0, x1)) = face_world();
    add_fixture(&mut state, "ClampFar", p(x0, y0 - 300.0, -5.0), p(x1, y0 - 280.0, 21.0));
    select(&mut state, "Face1");
    assert!(faded(&part(&state, "ClampFar")), "the setup: without a pattern it fades");
    folder(&mut state, 285.0, None);
    assert!(!faded(&part(&state, "ClampFar")), "copy 2 strikes it: solid");
}

/// The box that the post grows by the chord error of a coarse import, and the mesh that it does not take for it.
#[test]
fn a_coarse_import_keeps_the_box_the_post_grows_and_takes_no_mesh() {
    let (mut state, at) = face_world();
    beside_the_cutter(&mut state, "Clamp", at);
    select(&mut state, "Face1");
    assert!(faded(&part(&state, "Clamp")), "the setup: at full fidelity it fades");
    coarse(&mut state, "Clamp", Some(2.0));
    assert!(!faded(&part(&state, "Clamp")), "imported coarse: the post judges the grown box, so it stays solid");
    coarse(&mut state, "Clamp", None);
    assert!(faded(&part(&state, "Clamp")), "back at full fidelity: it fades again");
}
