//! Edge selection cost from the interface plate report, on a synthetic grid.
//! Gate map: covers ui::egui_app::geo_page, app::commands::SetOperationGeometry.
use super::*;

#[test]
fn five_thousand_picks_apply_and_draw_in_one_walk() {
    // Stop a regression at the first growing walk count on a small grid,
    // before repeating it on thousands of edges.
    for n in [2, 25] {
        let (mut h, name) = grid_doc(n, Some(OpType::Contour));
        let st = &mut h.state_mut().state;
        st.geo_pick = GeoPick::Edge;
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
        st.pending.push_back(CommandKind::SetOperationGeometry { name, items });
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
            assert!(h.query_by_label("and 4990 more").is_some());
        }
    }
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
