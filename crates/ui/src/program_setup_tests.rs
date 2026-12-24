//! The setup of the chosen program is the active one: by a click on the row,
//! and because a post shows it. Two setups with a program each, and one program
//! over both.
//! Gate map: covers ui::program_setup, ui::programs, ui::egui_app::browser_pane.
//! Provenance: our own tests over our own state.

use std::path::PathBuf;

use camcraft_app::operation::{Height, HeightReference, OpParams};
use camcraft_app::posting::{self, PostedMount, refusal::post_setup_unwritten};
use camcraft_app::commands::SetPostOptions;
use camcraft_app::schema::{BetweenSetups, PostOptions};
use camcraft_app::{model, setup, setup_mount};

use crate::egui_app::browser_tree::{Leaf, browser_rows};
use crate::state::{CommandKind, State, UiTarget};

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.settle();
}

/// Contour1 in Setup1 and Contour2 in Setup2, both with a path. Setup2 is active.
pub(crate) fn job() -> State {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    let e = model::find_by_name(&state.world, "Contour1").expect("the seed's operation");
    let mut op = model::operation_of(&state.world, &e).expect("a contour");
    if let OpParams::Contour { top_z, bottom_z, .. } = &mut op.params {
        (*top_z, *bottom_z) = (Height::of(HeightReference::TopOfStock, 0.0), Height::of(HeightReference::TopOfStock, -0.5));
    }
    run(&mut state, CommandKind::EditOperationParams { name: "Contour1".into(), params: op.params.clone() });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::StockFit { margin: 0.0, shape: 0 });
    run(&mut state, CommandKind::CreateOperation { name: "Contour2".into(), tool: op.tool, src: op.src, params: op.params });
    for name in ["Contour1", "Contour2"] {
        run(&mut state, CommandKind::GenerateOperation(name.into()));
    }
    assert_eq!(active(&state), "Setup2");
    state
}

fn active(state: &State) -> String {
    setup::active(&state.world).unwrap_or_default()
}

/// A post of one file for each setup, as its answer lands.
fn post_two(state: &mut State) {
    let mount = setup_mount::program_mounts(&state.world, true).into_iter().next().expect("a mount");
    let files = [("one.nc", "Setup1"), ("two.nc", "Setup2")].map(|(path, setup)| PostedMount {
        path: PathBuf::from(path),
        mount: setup_mount::Mount { setups: vec![setup.to_owned()], ..mount.clone() },
        posted: post_setup_unwritten(&state.world).unwrap_or_else(|why| panic!("{why:?}")),
    });
    state.append_post_warnings(["[script message] careful"]);
    state.show_posted_mounts(files.into_iter().collect::<Vec<posting::PostedMount>>());
}

fn click(state: &mut State, file: &str) {
    crate::egui_app::browser_pane::click(state, Leaf::Program(PathBuf::from(file)));
    state.settle();
}

fn words(state: &State) -> Vec<&'static str> {
    let (rows, leaves) = browser_rows(state);
    let programs = leaves.iter().enumerate().filter(|(_, l)| matches!(l, Leaf::Program(_)));
    programs.map(|(i, _)| rows[i].state.as_ref().map_or("", |s| s.word)).collect()
}

#[test]
fn a_post_and_a_click_make_the_setup_of_the_program_active() {
    let mut state = job();
    run(&mut state, CommandKind::Select(Some("Contour2".into())));
    let steps = state.history.done_len();
    post_two(&mut state);
    assert_eq!((active(&state).as_str(), &state.ui_target), ("Setup1", &UiTarget::Program), "the post shows the program of Setup1");
    assert!(state.status.starts_with("posted "), "the status line still says what was posted: {}", *state.status);
    assert_eq!(state.selected_operation(), None, "the operation of Setup2 is let go");
    assert_eq!(words(&state), ["Posted", "Posted"]);
    for (file, setup) in [("two.nc", "Setup2"), ("one.nc", "Setup1"), ("two.nc", "Setup2")] {
        click(&mut state, file);
        assert_eq!((active(&state).as_str(), &state.ui_target), (setup, &UiTarget::Program), "{file}");
        assert_eq!(words(&state), ["Posted", "Posted"], "no file changed with the view");
    }
    assert_eq!(state.history.done_len(), steps, "no undo step");
}

#[test]
fn a_warning_of_the_post_stays_when_its_program_is_chosen() {
    let mut state = job();
    post_two(&mut state);
    state.append_post_warnings(["[script message] careful"]);
    state.bind_post_warning();
    assert!(state.post_warning_current());
    click(&mut state, "one.nc");
    run(&mut state, CommandKind::ActivateSetup(Some("Setup2".into())));
    state.append_post_warnings(["[script message] careful"]);
    state.bind_post_warning();
    state.follow_shown_program();
    assert_eq!(active(&state), "Setup1");
    assert!(state.post_warning_current(), "the document is the same one");
}

#[test]
fn a_program_over_two_setups_follows_the_chosen_line_else_its_first() {
    let mut state = job();
    let posted = post_setup_unwritten(&state.world).unwrap_or_else(|why| panic!("{why:?}"));
    let begins: Vec<usize> = posted.blocks.iter().filter(|b| b.label.starts_with("section")).map(|b| b.first).collect();
    assert_eq!(begins.len(), 2, "one section for each operation");
    let setups = state.program_setups();
    state.take_programs(vec![crate::programs::Written::new("both.nc".into(), posted, setups)], true);
    state.follow_shown_program();
    assert_eq!(active(&state), "Setup1", "no line is chosen: its first setup");
    for (line, setup) in [(begins[1] + 1, "Setup2"), (begins[0] + 1, "Setup1"), (begins[1], "Setup2"), (0, "Setup1")] {
        state.post_view.as_mut().expect("the program").line = line;
        state.follow_shown_program();
        assert_eq!(active(&state), setup, "line {line}");
    }
    // Another count of operations than the file has: no guess, its first setup.
    state.post_view.as_mut().expect("the program").line = begins[1] + 1;
    run(&mut state, CommandKind::DeleteOperation("Contour1".into()));
    if state.deletion.ask.is_some() {
        let revision = state.history.revision().get();
        run(&mut state, CommandKind::AnswerDelete { revision, delete: true });
    }
    state.follow_shown_program();
    assert_eq!(active(&state), "Setup1");
}

/// Each way to post shows a program, so each one brings its setup.
#[test]
fn every_way_to_post_brings_the_setup_of_the_shown_program() {
    let dir = std::env::temp_dir().join(format!("camcraft-program-setup-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let mut state = job();
    state.post_jobs.background = false;
    assert_eq!(state.program_setups(), ["Setup1", "Setup2"]);
    type Door<'a> = Box<dyn Fn(&mut State) + 'a>;
    let doors: [(&str, Door<'_>); 4] = [
        ("one file", Box::new(|s| run(s, CommandKind::PostProgramFile(dir.join("all.nc"))))),
        ("only this file", Box::new(|s| {
            let split = PostOptions { between_setups: BetweenSetups::FilePerSetup, ..posting::post_options(&s.world) };
            let command = SetPostOptions::new(&s.world, split).expect("one file per setup");
            s.history.execute(&s.world, command);
            run(s, CommandKind::PostOneProgram(dir.join("all.nc"), vec!["Setup1".into()]));
        })),
        ("one file for each operation", Box::new(|s| run(s, CommandKind::PostProgramFolder(dir.clone())))),
        ("a download", Box::new(State::download_program)),
    ];
    for (name, post) in &doors {
        run(&mut state, CommandKind::ActivateSetup(Some("Setup2".into())));
        assert_eq!(active(&state), "Setup2");
        post(&mut state);
        assert!(state.status.starts_with("posted "), "{name}: {}", *state.status);
        assert_eq!(active(&state), "Setup1", "{name}");
    }
    drop(doors);
    let _ = std::fs::remove_dir_all(&dir);
}
