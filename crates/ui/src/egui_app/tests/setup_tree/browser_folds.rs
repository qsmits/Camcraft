//! Browser branches, exercised through the shell's kit controls.
//! Gate map: covers ui::egui_app::browser_tree, ui::egui_app::browser_pane,
//! ui::egui_app::browser_kit, ui::state_browser_folds.
//! Provenance: CamCraft owner report and our own setup tree fixtures.

use super::*;
use crate::egui_app::browser_setup_props::Prop;
use crate::egui_app::tree_state::Tone;
use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Mesh, Point3, cube};

type Browser = Harness<'static, ShellUi>;

fn job() -> Browser {
    let mut shell = ShellUi::seeded();
    let state = &mut shell.state;
    run(state, CommandKind::CreateSetup { name: None, datum_from: None });
    // Missing a facet, the jaw is checked as a box and carries that warning.
    let mut jaw = cube(Point3::new(0.0, -12.0, 0.0), Point3::new(60.0, -2.0, 16.0)).facets.to_vec();
    jaw.pop();
    state.history.execute(&state.world, ImportModel::from_mesh("Jaw", Mesh::from_facets(jaw)));
    state.doc_version += 1;
    run(state, CommandKind::TagFixture { name: "Jaw".into(), setup: Some("Setup1".into()) });
    run(state, CommandKind::FrameAll);
    theme_set(&mut state.session_prefs, &ThemeRef::Dark);
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, shell);
    h.run_steps(4);
    h
}

fn has(h: &Browser, leaf: Leaf) -> bool {
    panes::browser_rows(&h.state().state).1.contains(&leaf)
}

fn tool() -> Leaf {
    Leaf::Tool("EM-0600-4FL".into())
}

fn fixture() -> Leaf {
    Leaf::Model("Jaw".into())
}

fn click(h: &mut Browser, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

#[test]
fn collapse_all_reaches_below_setups_and_expand_all_restores_the_children() {
    let mut h = job();
    assert!(has(&h, tool()) && has(&h, fixture()));
    click(&mut h, "Collapse all");
    let (rows, _) = panes::browser_rows(&h.state().state);
    for label in ["Setup1 · 5", "MODELS · 1"] {
        assert!(rows.iter().any(|r| r.display_label() == label), "missing {label}");
    }
    h.state_mut().state.set_setup_open("Setup1", true);
    assert!(!has(&h, tool()) && !has(&h, fixture()), "opening just the setup keeps its two branches folded");
    h.run_steps(3);
    click(&mut h, "Expand all");
    assert!(has(&h, tool()) && has(&h, fixture()));
}

#[test]
fn arrow_clicks_fold_only_their_own_branch_and_keep_the_page() {
    let mut h = job();
    let before = h.state().state.pane_target();
    click(&mut h, "Collapse Tools");
    assert!(!has(&h, tool()) && has(&h, fixture()));
    click(&mut h, "Collapse Fixtures");
    assert!(!has(&h, tool()) && !has(&h, fixture()));
    assert_eq!(h.state().state.pane_target(), before);
    let (rows, _) = panes::browser_rows(&h.state().state);
    for label in ["Tools · 1", "Fixtures · 1"] {
        assert!(rows.iter().any(|r| r.display_label() == label), "missing {label}");
    }
}

#[test]
fn tools_row_opens_its_page_and_accepts_fold_keys() {
    let mut h = job();
    click(&mut h, "Browser: Tools");
    assert_eq!(h.state().state.pane_target(), UiTarget::SetupNode("Setup1".into(), SetupPage::Tools));
    assert!(has(&h, tool()));
    for (key, visible) in [(Key::ArrowLeft, false), (Key::ArrowRight, true)] {
        h.key_press(key);
        h.run_steps(3);
        assert_eq!(has(&h, tool()), visible, "{key:?}");
    }
}

#[test]
fn folded_fixtures_body_opens_the_page_and_only_its_arrow_unfolds() {
    let mut h = job();
    click(&mut h, "Collapse Fixtures");
    click(&mut h, "Browser: Fixtures");
    assert_eq!(h.state().state.pane_target(), UiTarget::SetupNode("Setup1".into(), SetupPage::Fixtures));
    assert!(!has(&h, fixture()));
    click(&mut h, "Expand Fixtures");
    assert!(has(&h, fixture()));
}

#[test]
fn selection_reveals_just_the_fixture_path() {
    let mut h = job();
    click(&mut h, "Collapse all");
    h.state_mut().state.pending.push_back(CommandKind::Select(Some("Jaw".into())));
    h.run_steps(3);
    assert!(has(&h, fixture()), "a new selection reveals both ancestors");
    assert!(!has(&h, tool()), "unrelated branches stay folded");
}

#[test]
fn the_jaw_warning_survives_two_levels_of_folding() {
    let mut h = job();
    // Neither a missing machine nor a bad operation can stand in for the jaw.
    run(&mut h.state_mut().state, CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    run(&mut h.state_mut().state, CommandKind::SuppressOperation { name: "Contour1".into(), suppressed: true });
    h.run_steps(3);
    let tone = |h: &Browser, leaf: Leaf| {
        let (rows, leaves) = panes::browser_rows(&h.state().state);
        rows.into_iter().zip(leaves).find(|(_, l)| *l == leaf).and_then(|(r, _)| r.state.map(|s| s.tone))
    };
    assert_eq!(tone(&h, fixture()), Some(Tone::Warn));
    click(&mut h, "Collapse Fixtures");
    assert_eq!(tone(&h, Leaf::Prop("Setup1".into(), Prop::Fixtures)), Some(Tone::Warn));
    click(&mut h, "Collapse all");
    assert_eq!(tone(&h, Leaf::Setup("Setup1".into())), Some(Tone::Warn));
}

#[test]
#[ignore = "manual capture of open and folded Browser branches"]
fn capture_browser_folds() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let mut h = job();
    let state = &mut h.state_mut().state;
    run(state, CommandKind::LoadBuiltinMachine("VMC 3-axis".into()));
    run(state, CommandKind::ClearToolpath("Contour1".into()));
    crate::actions::target(state, UiTarget::SetupNode("Setup1".into(), SetupPage::Settings));
    h.run_steps(4);
    for path in ["fold-1.png", "fold-2.png"] {
        if path == "fold-2.png" {
            click(&mut h, "Collapse Tools");
            click(&mut h, "Collapse Fixtures");
            h.input_mut().events.push(Event::PointerGone);
        }
        std::fs::write(path, super::super::guide_images::paint_and_capture(&mut h)).expect("save");
    }
}

#[test]
fn the_saved_job_keeps_its_folded_tools_separate_from_another_job() {
    let dir = std::env::current_dir().expect("working directory").join(format!(".browser-folds-{}", std::process::id()));
    std::fs::create_dir(&dir).expect("new test directory");
    let prefs = dir.join(camcraft_app::prefs::FILE_NAME);
    let path = dir.join("job.camproj");
    let mut h = job();
    h.state_mut().state.load_prefs_from(prefs.clone());
    click(&mut h, "Collapse Tools");
    h.state_mut().state.save_project_path(path.clone());

    let mut other = State::new();
    other.load_prefs_from(prefs);
    world::seed(&mut other);
    run(&mut other, CommandKind::CreateSetup { name: None, datum_from: None });
    let other_id = other.document_id();
    assert!(panes::browser_rows(&other).1.contains(&tool()));
    assert!(other.open_project_path(path), "{}", other.status);
    let reopened = other.document_id();
    let rows = panes::browser_rows(&other).1;
    assert!(!rows.contains(&tool()) && rows.contains(&fixture()), "only the Tools branch stayed closed");
    assert!(other.activate_document(other_id));
    assert!(panes::browser_rows(&other).1.contains(&tool()));
    assert!(other.activate_document(reopened));
    assert!(!panes::browser_rows(&other).1.contains(&tool()));
    std::fs::remove_dir_all(dir).expect("test files");
}

#[test]
fn dragging_an_operation_onto_a_folded_setup_does_not_move_it_across_setups() {
    let mut h = job();
    let state = &mut h.state_mut().state;
    run(state, CommandKind::CreateSetup { name: None, datum_from: None });
    state.set_setup_open("Setup2", false);
    let history = state.history.top_id();
    h.run_steps(3);
    let from = h.get_by_label("Browser: Contour1").rect().center();
    let to = h.get_by_label("Browser: Setup2").rect().center();
    let press = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    for event in [Event::PointerMoved(from), press(from, true), Event::PointerMoved(to)] {
        h.input_mut().events.push(event);
        h.run_steps(3);
    }
    assert!(egui::DragAndDrop::has_any_payload(&h.ctx));
    h.input_mut().events.push(press(to, false));
    h.run_steps(3);
    let state = &h.state().state;
    let op = model::find_by_name(&state.world, "Contour1").expect("seed operation");
    assert_eq!(camcraft_app::program_entry::effective_setup(&state.world, &op).as_deref(), Some("Setup1"));
    assert_eq!(state.history.top_id(), history);
}

#[test]
fn folds_follow_their_setup_through_an_edit_and_a_rename() {
    let mut h = job();
    click(&mut h, "Collapse Tools");
    let state = &mut h.state_mut().state;
    run(state, CommandKind::CreateSetup { name: None, datum_from: None });
    assert!(state.prop_open("Setup2", Prop::Tools));
    assert!(!state.prop_open("Setup1", Prop::Tools));
    run(state, CommandKind::Undo);
    assert!(!state.prop_open("Setup1", Prop::Tools));
    // No RenameSetup command exists yet. Exercise the same remap an
    // external edit triggers when the entity keeps its identity.
    state.set_setup_open("Setup1", false);
    state.rename_setup_folds("Setup1", "Rear");
    assert!(!state.setup_open("Rear"));
    assert!(!state.prop_open("Rear", Prop::Tools));
    assert!(state.prop_open("Rear", Prop::Fixtures));
    assert!(state.setup_open("Setup1") && state.prop_open("Setup1", Prop::Tools));
}

#[test]
fn a_tool_page_reveals_its_ancestors_only() {
    let mut h = job();
    click(&mut h, "Collapse all");
    crate::actions::target(&mut h.state_mut().state, UiTarget::Tool("EM-0600-4FL".into()));
    h.run_steps(3);
    assert!(has(&h, tool()));
    assert!(!has(&h, fixture()));
}

#[test]
fn a_model_inside_a_group_is_revealed_from_a_folded_models_section() {
    use crate::state::ModelGroupAction;
    let mut h = job();
    let state = &mut h.state_mut().state;
    let make = ModelGroupAction::Create { label: Some("Assembly".into()), members: vec!["Block".into()] };
    run(state, CommandKind::ModelGroup(make));
    let block = Leaf::Model("Block".into());
    assert!(state.model_group_expanded("ModelGroup1"));
    assert!(panes::browser_rows(state).1.contains(&block));
    state.set_browser_open(false);
    assert!(!state.model_group_expanded("ModelGroup1"));
    state.set_section_open(crate::egui_app::browser_tree::BrowserSection::Models, true);
    let (rows, leaves) = panes::browser_rows(state);
    assert!(rows.iter().any(|r| r.display_label() == "Assembly · 1"));
    assert!(!leaves.contains(&block));
    state.set_browser_open(false);
    run(state, CommandKind::Select(Some("Block".into())));
    assert!(panes::browser_rows(state).1.contains(&block));
    assert!(!state.setup_open("Setup1"));
}

#[test]
fn still_frames_reuse_children_and_a_fixture_edit_refreshes_them() {
    let mut h = job();
    let builds = h.state().state.browser_children_builds();
    h.run_steps(4);
    assert_eq!(h.state().state.browser_children_builds(), builds);
    run(&mut h.state_mut().state, CommandKind::UntagFixture("Jaw".into()));
    h.run_steps(3);
    assert!(h.state().state.browser_children_builds() > builds);
    assert!(h.query_by_label("Collapse Fixtures").is_none(), "no arrow on empty Fixtures");
}

#[test]
fn replacing_a_jaws_facets_clears_the_folded_warning_without_a_document_edit() {
    let mut h = job();
    click(&mut h, "Collapse Fixtures");
    let mark = |state: &State| {
        let (rows, leaves) = panes::browser_rows(state);
        let prop = Leaf::Prop("Setup1".into(), Prop::Fixtures);
        let (row, _) = rows.into_iter().zip(leaves).find(|(_, leaf)| *leaf == prop).expect("Fixtures row");
        assert_eq!(row.folded_count, Some(1));
        row.state.map(|s| s.tone)
    };
    let state = &h.state().state;
    let version = state.doc_version;
    assert_eq!(mark(state), Some(Tone::Warn));
    let before = state.browser_children_builds();
    let jaw = model::find_by_name(&state.world, "Jaw").expect("fixture");
    let closed = cube(Point3::new(0.0, -12.0, 0.0), Point3::new(60.0, -2.0, 16.0));
    model::set_facets(&state.world, &jaw, closed.facets);
    assert_eq!(mark(state), None);
    assert_eq!(state.doc_version, version);
    assert_eq!(state.browser_children_builds(), before + 1);
    assert_eq!(mark(state), None);
    assert_eq!(state.browser_children_builds(), before + 1);
}

/// A click selects the tool, so that Delete means the tool and not the model
/// behind. Its row shows under Setup2: the folded Tools of Setup1 stay folded.
#[test]
fn a_click_on_a_visible_shared_tool_selects_it_and_opens_no_other_branch() {
    let mut h = job();
    let st = &mut h.state_mut().state;
    let contour = model::find_by_name(&st.world, "Contour1").and_then(|e| model::operation_of(&st.world, &e)).expect("contour");
    run(st, CommandKind::CreateSetup { name: Some("Setup2".into()), datum_from: None });
    run(st, CommandKind::ActivateSetup(Some("Setup2".into())));
    let again = camcraft_app::commands::CreateOperation::new(&st.world, "Contour2", &contour.tool, contour.src, contour.params).expect("operation");
    st.history.execute(&st.world, again);
    st.set_prop_open("Setup1", Prop::Tools, false);
    h.run_steps(3);
    assert!(has(&h, tool()), "the row under Setup2");
    h.get_all_by_label("Browser: EM-0600-4FL").next().expect("one row").click();
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(st.selected_names(), ["EM-0600-4FL"]);
    assert!(!st.prop_open("Setup1", Prop::Tools), "it stays folded");
}
