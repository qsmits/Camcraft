//! Part turn 1. Pending geometry when the operation changes before Apply.
//! Gate map: covers ui::op_draft, ui::state_history, ui::state_sync.
//! Provenance: CamCraft operation page commands and the two-hole test plate.

use super::*;

#[test]
fn part_turn_1_unrecognised_draft_places_are_dropped_with_a_reason_and_feed_stays() {
    let mut st = fixture([(-15, -3), (15, 3)]);
    st.run(CommandKind::ActivateSetup(Some(SETUPS[0].into())));
    st.run(CommandKind::TurnPart { setup: "Setup1".into(), angles: [0.0, 0.0, 90.0], pivot: TurnPivot::PartCentre });
    crate::actions::target(&mut st, UiTarget::Operation("Drill1".into()));
    st.sync_ops_ui();
    let OpParams::Drill { holes, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes[0].xy.x = 999.0;
    *plunge_feed = 137.0;
    st.run(CommandKind::Undo);
    st.sync_ops_ui();
    let OpParams::Drill { holes, plunge_feed, .. } = &st.op_ui.params else { panic!("a drill") };
    assert_eq!(*plunge_feed, 137.0);
    assert_eq!(holes.len(), 2);
    assert_eq!(st.op_ui.params, {
        let mut p = live(&st, CUT).params;
        let OpParams::Drill { plunge_feed, .. } = &mut p else { panic!("a drill") };
        *plunge_feed = 137.0;
        p
    });
    let line = &*st.status;
    assert!(line.contains("Drill1") && line.contains("places") && line.contains("dropped"), "{line}");
}

#[test]
fn part_turn_1_slot_endpoint_follows_undo_even_when_apply_is_already_queued() {
    use camcraft_app::geo2d::Point2;

    for queued in [false, true] {
        let mut st = fixture([(-15, -3), (15, 3)]);
        st.run(CommandKind::ActivateSetup(Some(SETUPS[0].into())));
        let w = &st.world;
        let (tool, cutter) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").unwrap();
        let mut params = operation::seed_params(OpType::Slot.ordinal());
        operation::seed_for_tool(w, &mut params, &cutter);
        let OpParams::Slot { a, b, width, .. } = &mut params else { panic!("a slot") };
        *a = Point2::new(-10.0, 6.0);
        *b = Point2::new(10.0, 6.0);
        *width = 10.0;
        st.history.execute(w, AddTool::new(w, tool, cutter).unwrap());
        st.history.execute(w, CreateOperation::new(w, "Slot1", tool, SrcRef::Stock, params).unwrap());
        st.run(CommandKind::TurnPart { setup: "Setup1".into(), angles: [0.0, 0.0, 90.0], pivot: TurnPivot::PartCentre });
        assert!(camcraft_app::setup_align::stored(&st.world, "Setup1").is_some(), "{}", *st.status);
        crate::actions::target(&mut st, UiTarget::Operation("Slot1".into()));
        st.sync_ops_ui();
        let OpParams::Slot { b, .. } = &mut st.op_ui.params else { panic!("a slot") };
        b.y += 3.0;
        if queued {
            st.apply_operation_params("Slot1");
        }
        st.run(CommandKind::Undo);
        if !queued {
            st.sync_ops_ui();
            st.apply_operation_params("Slot1");
        }
        st.drain_window_commands();
        let e = model::find_by_name(&st.world, "Slot1").unwrap();
        let OpParams::Slot { a, b, .. } = model::operation_of(&st.world, &e).unwrap().params else { panic!("a slot") };
        assert!((a.x + 10.0).hypot(a.y - 6.0) < 1e-6, "queued={queued}, a={a:?}");
        assert!((b.x - 13.0).hypot(b.y - 6.0) < 1e-6, "queued={queued}, b={b:?}, {}", *st.status);
    }
}

#[test]
fn part_turn_1_pending_subset_follows_relink_then_a_turn_of_the_parent_setup() {
    use camcraft_app::commands::SetSetupRelative;

    let mut st = fixture([(-15, -3), (15, 3)]);
    st.execute_edit(SetOperationSetup::new(&st.world, CUT, Some(SETUPS[1])).unwrap());
    st.sync_ops_ui();
    let OpParams::Drill { holes, plunge_feed, .. } = &mut st.op_ui.params else { panic!("a drill") };
    holes.remove(0);
    *plunge_feed = 137.0;

    // The second hole is the original (+15, +3). A half turn makes
    // its old XY denote the other hole, even though it still fits.
    let check = |st: &State, x: f64, y: f64| {
        let OpParams::Drill { holes, plunge_feed, .. } = &st.op_ui.params else { panic!("a drill") };
        assert_eq!((*plunge_feed, holes.len()), (137.0, 1));
        assert!((holes[0].xy.x - x).hypot(holes[0].xy.y - y) < 1e-6, "pending: {holes:?}");
        let OpParams::Drill { holes, .. } = live(st, CUT).params else { panic!("a drill") };
        assert_eq!(holes.len(), 2, "still pending");
        assert!((holes[1].xy.x - x).hypot(holes[1].xy.y - y) < 1e-6, "stored: {holes:?}");
    };
    check(&st, -3.0, 15.0);
    st.execute_edit(SetSetupRelative::link(&st.world, SETUPS[1], SETUPS[0], [0.0; 3]).unwrap());
    st.sync_ops_ui();
    check(&st, 15.0, 3.0);
    st.execute_edit(AlignPartToSetup::turn_by(&st.world, SETUPS[0], [0.0, 0.0, 180.0], TurnPivot::WcsOrigin).unwrap());
    st.sync_ops_ui();
    check(&st, -15.0, -3.0);
    st.run(CommandKind::Undo);
    st.sync_ops_ui();
    check(&st, 15.0, 3.0);
    st.run(CommandKind::Redo);
    st.sync_ops_ui();
    check(&st, -15.0, -3.0);
    st.apply_operation_params(CUT);
    st.drain_window_commands();
    let OpParams::Drill { holes, plunge_feed, .. } = live(&st, CUT).params else { panic!("a drill") };
    assert_eq!((plunge_feed, holes.len()), (137.0, 1));
    assert!((holes[0].xy.x + 15.0).hypot(holes[0].xy.y + 3.0) < 1e-6);
}

#[test]
fn part_turn_1_drop_only_the_pending_sheet_tab_and_carry_the_picks_action_and_feed() {
    use camcraft_app::commands::LoadMachine;
    use camcraft_app::geo2d::Point2;
    use camcraft_app::operation::JetTabsOp;
    use camcraft_app::path_picks::PathPick;
    use camcraft_app::plasma::ActionPoint;

    let mut st = State::new();
    let w = &st.world;
    st.history.execute(w, LoadMachine::builtin(w, "Tormach 1300PL").unwrap());
    st.history.execute(w, AddTool::new(w, "Torch", camcraft_app::tools::torch_tool(1.5)).unwrap());
    st.history.execute(w, ImportModel::from_mesh("Plate", plate([(-15, -3), (15, 3)])));
    st.history.execute(w, CreateSetup::new(w, None, None).unwrap());
    let mut params = operation::seed_params(OpType::PlasmaProfile.ordinal());
    let OpParams::PlasmaProfile(o) = &mut params else { panic!("plasma") };
    o.clearance_z = Height::fixed(25.0);
    o.top_z = Height::fixed(5.0);
    o.bottom_z = Height::fixed(-5.0);
    st.history.execute(w, CreateOperation::new(w, "Plasma1", "Torch", SrcRef::Entity("Plate".into()), params).unwrap());
    open(&mut st, "Plasma1");
    let OpParams::PlasmaProfile(o) = &mut st.op_ui.params else { panic!("plasma") };
    o.feed = Some(2345.0);
    o.picks.start.push(PathPick::xy(Point2::new(30.0, 4.0)));
    o.picks.exit.push(PathPick::xy(Point2::new(-30.0, 6.0)));
    o.tabs = Some(JetTabsOp { count: 1, width: 2.0, at: vec![[6.0, 15.0]], ..Default::default() });
    o.rules.actions.push(ActionPoint { at: Point2::new(5.0, -15.0), length: 5.0, feed: 0.5, thc_lock: true, signal: None });

    st.execute_edit(AlignPartToSetup::turn_by(&st.world, SETUPS[0], [0.0, 0.0, 90.0], TurnPivot::PartCentre).unwrap());
    st.sync_ops_ui();
    let line = &*st.status;
    assert!(line.contains("Plasma1") && line.contains("dropped"), "{line}");
    let check = |p: &OpParams| {
        let OpParams::PlasmaProfile(o) = p else { panic!("plasma") };
        assert!(o.tabs.is_none());
        assert_eq!(o.feed, Some(2345.0));
        let near = |p: Point2, x: f64, y: f64| assert!((p.x - x).hypot(p.y - y) < 1e-6, "{p:?}");
        near(o.picks.start[0].xy, -4.0, 30.0);
        near(o.picks.exit[0].xy, -6.0, -30.0);
        near(o.rules.actions[0].at, 15.0, 5.0);
        assert!(o.rules.actions[0].thc_lock);
    };
    check(&st.op_ui.params);
    assert!(st.has_page_edits());
    st.apply_operation_params("Plasma1");
    st.drain_window_commands();
    check(&live(&st, "Plasma1").params);
}
