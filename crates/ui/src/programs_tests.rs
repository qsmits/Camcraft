//! The posted programs of a document (flow slice 46): a row for each file, after
//! the last setup that it holds, each with its own state; a click shows it.
//! Gate map: covers ui::programs, ui::egui_app::program_page, app::program_print.
//! Provenance: our own tests over our own state.

use std::path::{Path, PathBuf};

use super::Written;
use crate::state::{CommandKind, State, UiTarget};

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn file(name: &str, setup: &str) -> Written {
    let program = format!("{name}\nM30\n");
    Written { path: PathBuf::from(name), program, line_pos: vec![None, None], blocks: Vec::new(), not_judged: None, warnings: Vec::new(), setups: vec![setup.to_owned()] }
}

/// The seed in Setup1, a Setup2, and a posted file for each.
fn job() -> State {
    let mut state = State::new();
    crate::egui_app::world::seed(&mut state);
    state.drain_actions();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: Some("Setup1".into()) });
    state.take_programs(vec![file("one.nc", "Setup1"), file("two.nc", "Setup2")], true);
    state
}

/// (the label, the word) of each program row, with the row before it.
fn rows(state: &State) -> Vec<(String, String, &'static str)> {
    let (rows, leaves) = crate::egui_app::browser_tree::browser_rows(state);
    let programs = leaves.iter().enumerate().filter(|(_, l)| matches!(l, crate::egui_app::browser_tree::Leaf::Program(_)));
    programs.map(|(i, _)| (rows[i].label.clone(), rows[i].subtitle.clone(), rows[i].state.as_ref().map_or("", |s| s.word))).collect()
}

fn words(state: &State) -> Vec<&'static str> {
    rows(state).into_iter().map(|r| r.2).collect()
}

#[test]
fn each_posted_file_is_a_row_with_its_own_state() {
    let mut state = job();
    let shown = rows(&state);
    assert_eq!(shown.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["Setup1 \u{b7} one.nc", "Setup2 \u{b7} two.nc"], "what tells them apart stands first");
    assert_eq!(words(&state), ["Posted", "Posted"]);
    let (_, leaves) = crate::egui_app::browser_tree::browser_rows(&state);
    let at = |f: &dyn Fn(&crate::egui_app::browser_tree::Leaf) -> bool| leaves.iter().position(f).expect("a row");
    use crate::egui_app::browser_tree::Leaf;
    let (one, second) = (at(&|l| matches!(l, Leaf::Program(p) if p == Path::new("one.nc"))), at(&|l| matches!(l, Leaf::Setup(n) if n == "Setup2")));
    assert!(one < second, "the program of Setup1 stands before Setup2");

    // A change of Setup2 makes its program out of date at once. The one of
    // Setup1 has no input that moved, and it is "Posted" again only when its
    // text was compared: no check runs here.
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup2".into(), slot: Some(3) });
    assert_eq!(words(&state), ["Not checked", "Out of date"], "{}", *state.status);
    run(&mut state, CommandKind::Undo);
    assert_eq!(words(&state), ["Not checked", "Not checked"], "undone, and not compared");
    // What holds for the whole document is in each program.
    run(&mut state, CommandKind::SetUnits(camcraft_app::units::Unit::Inches));
    assert_eq!(words(&state), ["Out of date", "Out of date"]);
}

#[test]
fn a_click_shows_that_program_and_a_new_post_of_one_keeps_the_others() {
    let mut state = job();
    assert_eq!(state.post_view.as_ref().map(|v| v.path.clone()), Some(PathBuf::from("one.nc")), "the first one is shown");
    assert_eq!(state.ui_target, UiTarget::Program);
    state.show_program(Path::new("two.nc"));
    assert!(state.post_view.as_ref().is_some_and(|v| v.program.starts_with("two.nc")));
    assert_eq!(rows(&state).len(), 2, "both stay");
    state.take_programs(vec![file("again.nc", "Setup1")], false);
    assert_eq!(rows(&state).iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["Setup1 \u{b7} again.nc", "Setup2 \u{b7} two.nc"]);
    state.take_programs(vec![file("all.nc", "Setup1")], true);
    let alone: Vec<String> = rows(&state).into_iter().map(|r| r.0).collect();
    assert_eq!(alone, ["all.nc"], "a post of the whole document replaces them, and one program needs no setup in front");
    run(&mut state, CommandKind::NewDocument);
    assert!(state.programs().is_empty());
}

/// A machine file or a post script that changes outside CamCraft moves no
/// document. The program is out of date then, until a new post, and also when
/// the file is gone.
#[test]
fn a_file_that_changes_on_disk_makes_the_program_out_of_date() {
    use camcraft_app::machine::{draft::MachineDraft, library::MachineSource};
    let dir = std::env::temp_dir().join(format!("camcraft-programs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a folder");
    let mut state = job();
    let mut draft = MachineDraft::open(&MachineSource::Builtin("VMC 3-axis")).expect("the shipped machine");
    let machine = draft.save_as(Some(&dir), "mine", true).expect("a copy");
    run(&mut state, CommandKind::UseCatalogueMachine(MachineSource::File(machine.clone())));
    let script = dir.join("mine.cps");
    std::fs::write(&script, camcraft_app::posting::builtin_post_text("Fanuc").expect("a shipped post")).expect("written");
    run(&mut state, CommandKind::SelectPostFile(script.clone()));
    let mounted = camcraft_app::setup::active(&state.world).expect("a setup");
    let other = if mounted == "Setup1" { "Setup2" } else { "Setup1" };
    let of = |state: &State, setup: &str| {
        let programs = state.programs();
        let record = programs.iter().filter_map(|v| v.record.as_ref()).find(|r| r.setups == [setup.to_owned()]).expect("its program");
        record.word(state)
    };
    for path in [machine, script] {
        state.take_programs(vec![file("one.nc", "Setup1"), file("two.nc", "Setup2")], true);
        let look = |state: &mut State| {
            state.post_jobs.programs.disk.look_now();
            crate::program_files::check(state, camcraft_app::clock::Instant::now());
        };
        look(&mut state);
        assert_eq!(of(&state, &mounted), super::Word::Posted, "{}", *state.status);
        let docs = state.doc_version;
        let was = std::fs::read(&path).expect("the file");
        std::fs::write(&path, [was.as_slice(), b"\n\n"].concat()).expect("changed outside");
        look(&mut state);
        assert_eq!(of(&state, &mounted), super::Word::OutOfDate, "{}", path.display());
        assert_eq!(of(&state, other), super::Word::Posted, "the other program is not made with it");
        std::fs::remove_file(&path).expect("gone");
        look(&mut state);
        assert_eq!(of(&state, &mounted), super::Word::OutOfDate, "{} is gone", path.display());
        std::fs::write(&path, was).expect("put back");
        look(&mut state);
        assert_eq!((of(&state, &mounted), state.doc_version), (super::Word::Posted, docs));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Post window lists the programs with their states (flow slice 47a). The
/// button asks for one file; a held document has no such button to press.
#[test]
fn the_post_window_posts_one_program() {
    use crate::egui_app::post_dialog::PostDialogState;
    use crate::egui_app::post_dialog_tabs::{post_verdict::Verdict, programs_list};
    use camcraft_app::schema::BetweenSetups;
    use egui_kittest::kittest::{NodeT, Queryable};
    let mut state = job();
    let first = camcraft_app::model::find_by_name(&state.world, "Contour1").and_then(|e| camcraft_app::model::operation_of(&state.world, &e)).expect("the seed");
    let second = camcraft_app::commands::CreateOperation::new(&state.world, "Second", &first.tool, first.src.clone(), first.params).expect("an operation");
    state.history.execute(&state.world, second);
    if let Ok(go) = camcraft_app::commands::SetOperationSetup::new(&state.world, "Second", Some("Setup2")) {
        state.history.execute(&state.world, go);
    }
    state.doc_version += 1;
    for name in ["Setup1", "Setup2"] {
        run(&mut state, CommandKind::ActivateSetup(Some(name.into())));
        let options = camcraft_app::schema::PostOptions { between_setups: BetweenSetups::FilePerSetup, ..camcraft_app::posting::post_options(&state.world) };
        run(&mut state, CommandKind::SetPostOptions(options));
    }
    assert_eq!(camcraft_app::posting::job::planned(&state.world), [["Setup1"], ["Setup2"]]);
    state.take_programs(vec![file("one.nc", "Setup1")], true);
    for (verdict, on) in [(Verdict::Failed { problems: 1 }, false), (Verdict::Unapplied, false), (Verdict::Passed, true)] {
        let mut dlg = PostDialogState::open(&state);
        (dlg.target_dir, dlg.file_name) = ("somewhere".into(), "job.nc".into());
        let mut h = crate::egui_app::test_harness::Harness::builder()
            .with_size(egui::vec2(620.0, 200.0))
            .build_ui_state(move |ui, st: &mut State| programs_list::show(ui, st, &mut dlg, &verdict), std::mem::take(&mut state));
        h.run();
        assert!(h.query_by_label("Setup1 \u{b7} Posted").is_some() && h.query_by_label("Setup2 \u{b7} Not posted").is_some());
        let buttons: Vec<_> = h.query_all_by_label(programs_list::POST_ONE).collect();
        assert_eq!(buttons.len(), 2);
        assert!(buttons.iter().all(|b| b.accesskit_node().is_disabled() != on), "held: {}", !on);
        buttons[1].click();
        h.run_steps(3);
        let asked: Vec<_> = h.state().pending.iter().filter(|c| matches!(c, CommandKind::PostOneProgram(p, s) if p.ends_with("somewhere/job.nc") && s == &["Setup2".to_owned()])).collect();
        assert_eq!(asked.len(), usize::from(on));
        state = std::mem::take(h.state_mut());
    }
}
