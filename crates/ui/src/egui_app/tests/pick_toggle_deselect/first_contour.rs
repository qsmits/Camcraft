//! The unpicked contour and the first wall click in the real egui shell.
//! Provenance: own harness on the public interface plate from testdata.
//! Gate map: covers ui::actions, ui::egui_app::geo_page, ui::feature_click.
use super::*;
use camcraft_app::stock::StockShape;

const MILL: &str = "EM-1200-2FL";
const HINT: &str = "Nothing picked: the outside of the part. Or click a flat face, a wall or an edge.";

#[test]
fn owner_contour_single_bottom_rim_is_a_proposal_until_the_first_pick() {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    st.history
        .execute(&st.world, ImportModel::from_mesh("box_part", box_mesh()));
    st.run(CommandKind::SetStock {
        shape: StockShape::Box {
            dx: 44.0,
            dy: 44.0,
            dz: TOP,
        },
        pos: [X0 + 20.0, 20.0, 0.0],
        yaw_deg: 0.0,
    });
    rack(st, &[MILL]);
    crate::actions::add_operation_with(st, OpType::Contour.ordinal(), MILL);
    st.drain_actions();
    st.sync_ops_ui();
    let name = st.op_ui.name.clone();
    st.op_tab = SEC_GEO;
    st.op_groups.show_only(OpType::Contour, SEC_GEO);
    st.properties_shown = true;
    st.panels_open.properties = true;
    st.hidden_stocks
        .push(camcraft_app::setup::stock_entity_name(&st.world, None));
    st.geo_pick = GeoPick::Face;
    st.cam = crate::viewport::Camera::frame([X0 + 20.0, 20.0, 5.0], 60.0).toward([0.0, 0.0, 1.0]);
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, sh);
    h.run_steps(3);
    let bottom = picks(&h, &name);
    assert!(matches!(
        bottom.as_slice(),
        [GeoSel {
            feature: FeatureSel::Face(_),
            ..
        }]
    ));
    // The face stands in the list, so the line never says that nothing is picked.
    let taken = crate::geo_pick_toggle::PROPOSED_CONTOUR;
    assert!(h.query_by_label(HINT).is_none() && h.query_by_label(taken).is_some());
    click_world(&mut h, [X0 + 20.0, 20.0, TOP], Mods::default());
    let top = picks(&h, &name);
    assert_eq!(top.len(), 1);
    assert_ne!(top, bottom);
    assert!(h.query_by_label(HINT).is_none() && h.query_by_label(taken).is_none());
}

fn plate() -> Harness<'static, ShellUi> {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/plate/interface_plate_y.step");
    st.history
        .execute(&st.world, ImportModel::new(&path).expect("interface plate"));
    st.run(CommandKind::SetStock {
        shape: StockShape::Box {
            dx: 48.0,
            dy: 183.0,
            dz: 17.0,
        },
        pos: [22.0, 89.5, -1.0],
        yaw_deg: 0.0,
    });
    let tool = camcraft_app::tools::catalog()
        .into_iter()
        .find(|(n, _)| *n == MILL)
        .expect("tool")
        .1;
    st.history
        .execute(&st.world, AddTool::new(&st.world, MILL, tool).expect("mill"));
    crate::actions::add_operation_with(st, OpType::Contour.ordinal(), MILL);
    st.drain_actions();
    st.sync_ops_ui();
    st.op_tab = SEC_GEO;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    st.properties_shown = true;
    st.panels_open.properties = true;
    st.hidden_stocks
        .push(camcraft_app::setup::stock_entity_name(&st.world, None));
    st.cam = crate::viewport::Camera::frame([22.0, 89.5, 7.5], 87.0).toward([1.0, -0.5, 0.95]);
    let mut h = Harness::builder()
        .with_size(Vec2::new(1366.0, 768.0))
        .build_ui_state(frame, sh);
    h.run_steps(3);
    h
}

fn viewed(h: &mut Harness<'static, ShellUi>, n: u8) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_CONTOUR_SHOTS") {
        let _gpu = crate::headless_gpu::gpu_guard();
        let _snapshot = snapshot_guard();
        let out = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&out).expect("output");
        let png = super::super::guide_images::paint_and_capture(h);
        std::fs::write(out.join(format!("contour-{n}.png")), png).expect("capture");
    }
}

#[test]
fn owner_contour_first_click_replaces_the_whole_model_hint() {
    let mut h = plate();
    let st = &mut h.state_mut().state;
    let name = st.op_ui.name.clone();
    let op = model::find_by_name(&st.world, &name).expect("new contour");
    let source = model::operation_of(&st.world, &op).expect("operation").src;
    assert!(
        matches!(source, SrcRef::Entity(_)),
        "expected the whole plate, got {source:?}"
    );
    st.run(CommandKind::GenerateOperation(name.clone()));
    st.settle();
    let tp = model::toolpath_of(&st.world, &op).unwrap_or_else(|| panic!("no path: {}", st.status));
    assert!(
        tp.path
            .moves
            .iter()
            .any(|m| m.kind == camcraft_app::cl::MoveKind::Feed && m.to.z.abs() < 1e-6)
    );
    st.show_all_toolpaths();
    h.run_steps(3);
    h.get_by_label(HINT).scroll_to_me();
    h.run_steps(3);
    viewed(&mut h, 1);
    h.pick_choice("Click selects", "Faces");
    h.state_mut().state.hide_all_toolpaths();
    click_world(&mut h, [44.0, 89.5, 7.5], Mods::default());
    let start = std::time::Instant::now();
    while h.state().state.edge_job.is_some() {
        assert!(start.elapsed().as_secs() < 60, "plate wall selection hung");
        h.run_steps(1);
    }
    h.run_steps(3);
    viewed(&mut h, 2);
    let all = picks(&h, &name);
    assert!(
        !all.is_empty() && all.iter().all(|g| matches!(g.feature, FeatureSel::Chain(_))),
        "expected the wall outline, got {all:?}, {}",
        h.state().state.status
    );
    assert!(h.query_by_label(HINT).is_none());
}

#[test]
fn owner_contour_select_all_on_plate() {
    let mut h = plate();
    h.pick_choice("Click selects", "Edges");
    h.run_steps(3);
    let st = &h.state().state;
    let name = st.op_ui.name.clone();
    let op = model::find_by_name(&st.world, &name).expect("new contour");
    let source = model::operation_of(&st.world, &op).expect("operation").src;
    let SrcRef::Entity(part) = &source else { panic!("whole plate") };
    let entity = model::find_by_name(&st.world, part).expect("plate");
    let facets = model::facets_of(&st.world, &entity).expect("facets").len();
    assert!(facets > 100_000, "{facets} facets");
    let history = st.history.done_len();

    let start = std::time::Instant::now();
    h.get_by_label("Select all").click();
    let mut longest = std::time::Duration::ZERO;
    let mut frames = 0;
    // The worker queues a command when it returns. Include the frame that
    // drains the queue and the next frame that draws the changed operation.
    let mut settled = 0;
    while settled < 3 {
        assert!(start.elapsed().as_secs() < 60, "plate selection hung");
        let frame_start = std::time::Instant::now();
        h.step();
        longest = longest.max(frame_start.elapsed());
        frames += 1;
        if h.state().state.edge_job.is_some() {
            settled = 0;
        } else {
            settled += 1;
        }
    }
    let elapsed = start.elapsed();
    let selected = picks(&h, &name);
    eprintln!(
        "Select all on {facets} facets: {} edges in {elapsed:?}, {frames} frames, longest {longest:?}",
        selected.len()
    );
    assert!(!selected.is_empty(), "{}", h.state().state.status);
    assert!(selected.iter().all(|g| matches!(g.feature, FeatureSel::Chain(_))));
    assert_eq!(h.state().state.history.done_len(), history + 1);
    if !cfg!(debug_assertions) {
        assert!(longest.as_millis() < 1000, "Select all blocked the window for {longest:?}");
    }
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    let st = &h.state().state;
    assert_eq!(st.history.done_len(), history);
    assert_eq!(model::operation_of(&st.world, &op).expect("operation").src, source);
    redo(&mut h);
    assert_eq!(picks(&h, &name), selected);
    let st = &mut h.state_mut().state;
    st.run(CommandKind::GenerateOperation(name));
    st.settle();
    let tp = model::toolpath_of(&st.world, &op).unwrap_or_else(|| panic!("no path after Select all: {}", st.status));
    assert!(
        tp.path.moves.iter().any(|m| m.kind == camcraft_app::cl::MoveKind::Feed && m.to.z.abs() < 1e-6),
        "no feed to the plate bottom: {}",
        st.status
    );
}
