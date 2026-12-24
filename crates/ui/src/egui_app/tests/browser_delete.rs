//! Provenance: original browser-menu tests over the existing undoable delete commands.
//! Gate map (M4.4): covers ui::egui_app::browser_pane, ui::egui_app::fixture_menu, ui::egui_app::tree_menu.
//! #7697: a tool has no row and no menu in the Browser any more, so the
//! tool's delete is asserted in `tests::tool_library_delete_tool`, where the
//! tool library window's door lives.

use super::*;

fn delete_from_menu(harness: &mut Harness<'static, ShellUi>, name: &str) {
    let delete_buttons = harness.query_all_by_role_and_label(egui::accesskit::Role::Button, "Delete").count();
    harness.get_by_label(&format!("Browser: {name}")).click_secondary();
    harness.run();
    assert_eq!(
        harness.query_all_by_role_and_label(egui::accesskit::Role::Button, "Delete").count(),
        delete_buttons + 1,
        "{name} adds a Delete menu entry",
    );
    // The foreground menu follows the shell's existing Delete buttons in the tree.
    harness.get_all_by_role_and_label(egui::accesskit::Role::Button, "Delete")
        .last().expect("the menu Delete button").click();
    harness.run_steps(5);
}

fn exists(harness: &Harness<'static, ShellUi>, name: &str) -> bool {
    model::find_by_name(&harness.state().state.world, name).is_some()
}

#[test]
fn model_context_delete_uses_clicked_model_and_supports_undo_redo() {
    let mut harness = shell_harness();
    let mesh = camcraft_app::geometry::cube(camcraft_app::geometry::Point3::ZERO, camcraft_app::geometry::Point3::new(5.0, 5.0, 5.0));
    harness.state_mut().state.land_import_for_test("spare.step".into(), camcraft_app::commands::ImportModel::from_mesh("spare", mesh));
    harness.state_mut().state.pending.push_back(CommandKind::Select(Some("Contour1".into())));
    harness.run_steps(2);

    delete_from_menu(&mut harness, "spare");
    // The contour's heights are read from the parts, so the menu asks here too.
    assert!(shown(&harness, "1 operation uses it: Contour1."));
    answer(&mut harness, "Delete");
    assert!(!exists(&harness, "spare"));
    assert!(exists(&harness, "Contour1"), "the previous selection survives");
    assert!(harness.state().state.tree_menu.is_none());

    harness.state_mut().state.pending.push_back(CommandKind::Undo);
    harness.run_steps(2);
    assert!(exists(&harness, "spare"));
    harness.state_mut().state.pending.push_back(CommandKind::Redo);
    harness.run_steps(2);
    assert!(!exists(&harness, "spare"));
    assert!(exists(&harness, "Contour1"));

    // The same menu entry asks for a model that is still used, and says who uses it.
    delete_from_menu(&mut harness, "Block");
    assert!(exists(&harness, "Block"), "a used model stays until the answer");
    assert!(shown(&harness, "1 operation uses it: Contour1."));
    answer(&mut harness, "Cancel");
    assert!(exists(&harness, "Block"));
}

/// The path of an operation whose model was deleted never posts: not after the
/// delete, and not after a save and an open. Undo brings the model and the path back.
#[test]
fn an_operation_without_its_model_does_not_post_and_undo_brings_both_back() {
    use camcraft_app::{posting::refusal::post_setup_unwritten, project, world::new_world};
    let mut h = shell_harness();
    super::post_refusal::make_the_seed_postable(&mut h);
    h.run_steps(3);
    let path = |h: &H| {
        let w = &h.state().state.world;
        let e = model::find_by_name(w, "Contour1").expect("the operation");
        camcraft_app::model::toolpath_of(w, &e).map(|t| t.path.moves.clone())
    };
    let posts = |h: &H| post_setup_unwritten(&h.state().state.world).is_ok();
    let before = path(&h);
    assert!(before.is_some() && posts(&h), "it posts with its model");
    delete_from_menu(&mut h, "Block");
    answer(&mut h, "Delete");
    assert!(!exists(&h, "Block") && exists(&h, "Contour1"));
    assert!(!posts(&h), "the path of a part that is gone does not post");
    let st = &h.state().state;
    let e = model::find_by_name(&st.world, "Contour1").expect("the operation");
    let word = crate::operation_state::OperationState::read(st, &e).word;
    assert!(!matches!(word, crate::operation_state::Word::UpToDate | crate::operation_state::Word::Review), "{word:?}");
    let opened = new_world();
    project::open(&opened, &project::save_text(&st.world).expect("save")).expect("open");
    assert!(model::find_by_name(&opened, "Contour1").is_some());
    assert!(post_setup_unwritten(&opened).is_err(), "nor after a save and an open");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run_steps(3);
    assert!(exists(&h, "Block") && posts(&h), "undo: the model is back and it posts");
    assert_eq!(path(&h), before, "with the same path");
}

type H = Harness<'static, ShellUi>;

fn answer(h: &mut H, label: &str) {
    h.get_all_by_role_and_label(egui::accesskit::Role::Button, label)
        .last()
        .unwrap_or_else(|| panic!("missing {label}"))
        .click();
    h.run_steps(4);
}

fn shown(h: &H, text: &str) -> bool {
    super::structural::painted(h).iter().any(|(s, _)| s.contains(text))
}

fn two_setups() -> H {
    let mut sh = ShellUi::seeded();
    let st = &mut sh.state;
    let e = model::find_by_name(&st.world, "Contour1").expect("seed operation");
    let mut op = model::operation_of(&st.world, &e).expect("contour");
    // Make both paths usable before deletion, as in operation_state::generate_shallow.
    if let OpParams::Contour { top_z, bottom_z, .. } = &mut op.params {
        use camcraft_app::operation::HeightReference::TopOfStock;
        *top_z = Height::of(TopOfStock, 0.0);
        *bottom_z = Height::of(TopOfStock, -5.0);
    }
    st.run(CommandKind::EditOperationParams { name: "Contour1".into(), params: op.params.clone() });
    // A non-identity placement makes a second quaternion normalization visible.
    st.run(CommandKind::MoveModel {
        name: "Block".into(),
        pos: [1.25, -3.5, 0.0],
        roll_deg: 0.0,
        pitch_deg: 0.0,
        yaw_deg: 0.019_f64.to_degrees(),
    });
    st.run(CommandKind::CreateSetup { name: None, datum_from: None });
    st.run(CommandKind::CreateSetup { name: None, datum_from: None });
    st.run(CommandKind::StockFit { margin: 3.0, shape: 0 });
    st.run(CommandKind::SetWcs {
        pos: [1.0, 2.0, 0.0],
        roll_deg: 0.0,
        pitch_deg: 0.0,
        yaw_deg: 0.0,
    });
    st.run(CommandKind::CreateOperation {
        name: "Contour2".into(),
        tool: op.tool,
        src: op.src,
        params: op.params,
    });
    for name in ["Contour1", "Contour2"] {
        st.run(CommandKind::GenerateOperation(name.into()));
        st.settle();
    }
    let mut h = Harness::builder().with_size(Vec2::new(1366.0, 768.0)).build_ui_state(frame, sh);
    h.run_steps(4);
    h
}

fn ask_about_block(h: &mut H) {
    h.get_by_label("Browser: Block").click();
    h.run_steps(3);
    h.key_press(Key::Delete);
    h.run_steps(4);
    assert!(shown(h, "Delete Block?"));
    assert!(shown(h, "2 operations use it: Contour1, Contour2."));
    assert!(exists(h, "Block"));
}

#[test]
fn undo_button_restores_the_model_and_both_setups() {
    use camcraft_app::{operation, setup};
    let mut h = two_setups();
    let snapshot = |h: &H| {
        let w = &h.state().state.world;
        let part = model::find_by_name(w, "Block").expect("model");
        let facets = model::facets_of(w, &part).expect("block facets");
        let setups = [("Setup1", "Contour1"), ("Setup2", "Contour2")].map(|(name, contour)| {
            let e = model::find_by_name(w, contour).expect("operation");
            let op = model::operation_of(w, &e).expect("contour");
            assert!(setup::belongs(w, op.setup.as_deref(), name));
            assert!(matches!(&op.src, SrcRef::Selection(picks) if !picks.is_empty() && picks[0].entity == "Block"));
            let path = model::toolpath_of(w, &e).expect("generated path");
            assert!(!path.path.moves.is_empty());
            let stock = setup::stock_entity(w, Some(name)).expect("stock");
            let zero = setup::wcs_entity(w, Some(name)).expect("work zero");
            (
                op,
                path,
                operation::status_of(w, &e),
                model::stock_def_of(w, &stock).expect("stock shape"),
                model::transform_of(w, &stock).expect("stock pose"),
                model::transform_of(w, &zero).expect("zero pose"),
            )
        });
        (facets, model::transform_of(w, &part).expect("model pose"), setups)
    };
    let before = snapshot(&h);
    ask_about_block(&mut h);
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert!(exists(&h, "Block"), "Enter cannot confirm data loss");
    answer(&mut h, "Cancel");
    assert_eq!(snapshot(&h), before);
    ask_about_block(&mut h);
    answer(&mut h, "Delete");
    assert!(!exists(&h, "Block"));
    assert!(shown(&h, "deleted Block"), "the deletion message identifies the model");
    answer(&mut h, "Undo");
    assert_eq!(snapshot(&h), before, "both generated paths, picks, stocks and zeros");
}

#[test]
fn an_operation_goes_at_once_and_a_later_edit_retires_its_undo() {
    let mut h = shell_harness();
    let undo_count = |h: &H| h.query_all_by_role_and_label(egui::accesskit::Role::Button, "Undo").count();
    let buttons = undo_count(&h);
    h.key_press(Key::Delete);
    h.run_steps(4);
    assert!(!exists(&h, "Contour1"));
    assert_eq!(undo_count(&h), buttons + 1);
    let st = &mut h.state_mut().state;
    let revision = st.history.revision().get();
    st.pending.push_back(CommandKind::CreateSetup { name: None, datum_from: None });
    st.pending.push_back(CommandKind::UndoDelete(revision));
    h.run_steps(3);
    assert_eq!(undo_count(&h), buttons, "a stale Undo cannot undo the setup");
    assert!(exists(&h, "Setup1"));
}

#[test]
#[ignore = "manual deletion evidence, requires a GPU"]
fn render_owner_delete() {
    let _gpu = crate::headless_gpu::gpu_guard();
    let _guard = snapshot_guard();
    let mut h = two_setups();
    theme_set(&mut h.state_mut().state.session_prefs, &ThemeRef::Named("dark".to_owned()));
    h.run_steps(4);
    ask_about_block(&mut h);
    super::review_1710_evidence::viewport(&mut h);
    h.render().expect("question").save("keys-1.png").expect("save");
    answer(&mut h, "Delete");
    super::review_1710_evidence::viewport(&mut h);
    h.render().expect("message").save("keys-2.png").expect("save");
}

#[test]
fn deleting_a_used_setup_asks_and_undo_restores_its_operation() {
    let mut h = two_setups();
    h.get_by_label("Browser: Block").click();
    h.run_steps(3);
    h.get_by_label("Browser: Setup2").click();
    h.run_steps(3);
    let before = h.state().state.history.done_len();
    h.key_press(Key::Delete);
    h.run_steps(3);
    assert!(shown(&h, "Delete Setup2?"));
    assert!(shown(&h, "1 operation uses it."));
    assert_eq!(h.state().state.history.done_len(), before);
    answer(&mut h, "Delete");
    assert!(!exists(&h, "Setup2") && !exists(&h, "Contour2"));
    assert!(exists(&h, "Setup1") && exists(&h, "Contour1") && exists(&h, "Block"));
    assert_eq!(h.state().state.history.done_len(), before + 1);
    answer(&mut h, "Undo");
    assert!(exists(&h, "Setup2") && exists(&h, "Contour2"));
    assert_eq!(h.state().state.history.done_len(), before);
}

#[test]
fn a_fixture_used_by_the_setup_asks_before_deletion() {
    let mut h = shell_harness();
    let vise = camcraft_app::vise::size("6 in").map(camcraft_app::vise::ViseSize::half_open).expect("vise");
    let st = &mut h.state_mut().state;
    st.run(CommandKind::InsertBuiltinVise { setup: None, params: vise, fit_stock: true, pos: [0.0; 3], yaw_deg: 0.0 });
    let name = camcraft_app::fixture::tagged(&st.world, None)[0].0.clone();
    st.run(CommandKind::DeleteFixture(name.clone()));
    h.run_steps(3);
    assert!(shown(&h, "1 operation uses it: Contour1."));
    assert!(exists(&h, &name));
    answer(&mut h, "Delete");
    assert!(!exists(&h, &name));
    answer(&mut h, "Undo");
    assert_eq!(camcraft_app::fixture::tagged(&h.state().state.world, None)[0].0, name);
}

#[test]
fn the_wrong_kind_and_a_late_answer_both_keep_the_model() {
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    st.run(CommandKind::DeleteSetup("Block".into()));
    assert!(st.deletion.ask.is_none(), "a setup command cannot target a model");
    assert!(model::find_by_name(&st.world, "Block").is_some());
    st.run(CommandKind::DeleteByName("Block".into()));
    let revision = st.deletion.ask.as_ref().expect("used part").revision;
    st.run(CommandKind::CreateSetup { name: None, datum_from: None });
    st.run(CommandKind::AnswerDelete { revision, delete: true });
    assert!(exists(&h, "Block") && exists(&h, "Setup1"));
}

/// The question of a setup and its refusals.
mod setups;
