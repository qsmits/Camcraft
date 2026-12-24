//! Edge selection cost from the interface plate report, on a synthetic grid.
//! Gate map: covers ui::egui_app::geo_page, app::commands::SetOperationGeometry.
use super::*;
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;

#[test]
fn five_thousand_picks_apply_and_draw_in_one_walk() {
    // Stop a regression at the first growing walk count on a small grid,
    // before repeating it on thousands of edges.
    for n in [2, 25] {
        let (mut h, name) = grid_doc_sized(n, Some(OpType::Contour), Vec2::new(1366.0, 768.0));
        let st = &mut h.state_mut().state;
        st.op_tab = crate::egui_app::op_tabs::SEC_GEO;
        st.op_groups.show_only(OpType::Contour, st.op_tab);
        st.geo_pick = GeoPick::Edge;
        theme_set(&mut st.session_prefs, &ThemeRef::Named("dark".to_owned()));
        h.run_steps(3);
        let st = &mut h.state_mut().state;
        let history = st.history.done_len();
        let e = model::find_by_name(&st.world, "grid").expect("grid");
        let f = model::features_of(&st.world, &e).expect("features");
        let items: Vec<_> = feature::edge_runs(&f)
            .into_iter()
            .filter(|r| {
                let pts = feature::chain_points(&f, r);
                pts.windows(2).all(|p| p[0][2] == p[1][2])
            })
            .map(|r| GeoSel {
                entity: "grid".into(),
                feature: FeatureSel::Chain(r.id),
            })
            .collect();
        let count = 8 * n * n;
        assert_eq!(items.len(), count);
        let before = model::chain_walks();
        let start = std::time::Instant::now();
        st.pending.push_back(CommandKind::SetOperationGeometry { name: name.clone(), items });
        st.drain_actions();
        let applied = start.elapsed();
        h.step();
        let first = start.elapsed() - applied;
        h.step();
        let elapsed = start.elapsed();
        let still = elapsed - applied - first;
        assert_eq!(h.state().state.op_ui.geo.len(), count, "{}", h.state().state.status);
        assert!(model::chain_walks() - before <= 1, "{count} edges rewalked the model");
        eprintln!("{count} picks applied in {applied:?}, first frame {first:?}, still frame {still:?}");
        // A debug build and the complete AccessKit harness can take much
        // longer than the optimized frame. Always catch a returning hang.
        let limit_ms = if cfg!(debug_assertions) { 15_000 } else { 100 };
        assert!(
            applied.as_millis() < limit_ms && first.as_millis() < limit_ms && still.as_millis() < limit_ms,
            "edge selection took {elapsed:?}"
        );
        if count == 5000 {
            check_bulk_pick(&mut h, &name, history);
        }
    }
}

fn check_bulk_pick(h: &mut Harness<'static, ShellUi>, name: &str, history: usize) {
    if let Some(path) = std::env::var_os("CAMCRAFT_CONTOUR_SHOT") {
        let _gpu = crate::headless_gpu::gpu_guard();
        h.render().expect("render").save(path).expect("save");
    }
    let source = |h: &Harness<'static, ShellUi>| {
        let world = &h.state().state.world;
        let op = model::find_by_name(world, name).expect("operation");
        model::operation_of(world, &op).expect("stored operation").src
    };
    let selected = source(h);
    assert_eq!(h.state().state.history.done_len(), history + 1);
    let pane = h.get_by_role_and_label(Role::Pane, "Properties").rect();
    let all = h.get_by_role_and_label(Role::Button, "Select all").rect();
    let clear = h.get_by_role_and_label(Role::Button, "Clear").rect();
    assert!(!h.get_by_role_and_label(Role::Button, "Clear").accesskit_node().is_disabled());
    assert!(pane.contains_rect(all) && pane.contains_rect(clear), "{all:?} {clear:?} outside {pane:?}");
    assert!(
        all.right() <= clear.left() && all.y_range().contains(clear.center().y),
        "Clear {clear:?} must stand beside Select all {all:?}"
    );
    assert!(h.query_by_label("5000 edges").is_some());
    let rows = |h: &Harness<'static, ShellUi>| {
        h.query_all_by_label("×").filter(|n| pane.contains_rect(n.rect())).count()
    };
    assert_eq!(rows(h), 0);
    h.get_by_label("Show all").click();
    h.run_steps(2);
    assert!((1..=10).contains(&rows(h)));
    h.get_by_label("Fold list").click();
    h.run_steps(2);
    assert_eq!(rows(h), 0);
    // The row count alone cannot identify the visible chips after scrolling.
    let st = &h.state().state;
    let check_window = |start| {
        let chips = st.geo_chip_range(start..start + 6);
        assert_eq!(chips.len(), 6);
        assert_eq!(chips[0].sel, st.op_ui.geo[start]);
    };
    check_window(10);
    let builds = st.frame_cache.geo_chips.builds();
    check_window(10);
    assert_eq!(st.frame_cache.geo_chips.builds(), builds, "a still frame reuses the rows");
    check_window(11);
    assert_eq!(st.frame_cache.geo_chips.builds(), builds + 1, "scrolling changes the first row");
    h.get_by_role_and_label(Role::Button, "Clear").click();
    h.run_steps(3);
    assert!(h.state().state.op_ui.geo.is_empty());
    assert_eq!(h.state().state.history.done_len(), history + 2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(source(h), selected, "one undo restores the entire selection");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert_eq!(source(h), SrcRef::Stock, "one undo reverses the selection");
    assert_eq!(h.state().state.history.done_len(), history);
}

#[test]
fn cancel_or_change_mode_discards_the_edge_job_even_if_it_finishes() {
    let (mut h, name) = grid_doc(10, Some(OpType::Contour));
    let st = &mut h.state_mut().state;
    let history = st.history.done_len();
    let op = model::find_by_name(&st.world, &name).expect("op");
    for cancel in [true, false] {
        st.geo_pick = GeoPick::Edge;
        let walks = model::chain_walks();
        crate::geo_pick_toggle::select_all(st);
        assert!(st.edge_job.is_some(), "a large select-all leaves the window thread");
        assert_eq!(walks, model::chain_walks());
        if !cancel {
            st.geo_pick = GeoPick::Face;
        }
        crate::geo_pick_toggle::poll(st, cancel);
        assert!(st.edge_job.is_none());
        st.drain_actions();
        assert_eq!(st.history.done_len(), history);
        assert_eq!(
            model::operation_of(&st.world, &op).expect("operation").src,
            SrcRef::Stock
        );
    }
}

#[test]
fn bulk_pick_faces_fold_after_eight_and_undo_select_all() {
    let (mut h, name) = grid_doc(3, Some(OpType::Pocket));
    let st = &mut h.state_mut().state;
    st.op_tab = crate::egui_app::op_tabs::SEC_GEO;
    st.op_groups.show_only(OpType::Pocket, st.op_tab);
    st.geo_pick = GeoPick::Face;
    let history = st.history.done_len();
    h.run_steps(3);
    h.get_by_label("Select all").click();
    h.run_steps(3);
    let picks = h.state().state.op_ui.geo.clone();
    assert!(picks.len() >= 9, "{}", h.state().state.status);
    assert!(h.query_by_label(&format!("{} faces", picks.len())).is_some());
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(3);
    assert!(h.state().state.op_ui.geo.is_empty());
    assert_eq!(h.state().state.history.done_len(), history);
    for n in [8, 9] {
        let st = &mut h.state_mut().state;
        st.pending.push_back(CommandKind::SetOperationGeometry {
            name: name.clone(),
            items: picks[..n].to_vec(),
        });
        st.drain_actions();
        h.run_steps(3);
        assert_eq!(h.state().state.op_ui.geo.len(), n, "{}", h.state().state.status);
        assert_eq!(h.query_by_label("Show all").is_some(), n == 9);
        if n == 9 {
            h.get_by_label("Show all").click();
            h.run_steps(2);
            assert!(h.query_by_label("Fold list").is_some());
        }
        assert!(h.query_all_by_label("×").next().is_some());
        h.get_by_label("Clear").click();
        h.run_steps(3);
        assert!(h.state().state.op_ui.geo.is_empty());
    }
}
