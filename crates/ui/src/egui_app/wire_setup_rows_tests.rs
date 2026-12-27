//! The start holes and the wire on the Stock page of a wire EDM setup (#3183):
//! the drilled holes of an earlier setup are taken over with one click and one
//! undo step, the page and Issues say when one is not made, undo makes it whole,
//! and a new wire waits for its Apply.
//! Gate map: covers ui::egui_app::wire_setup_rows, ui::egui_app::issues_card::wire_start_rows, ui::setup_wire_edit.
//! Provenance: our own tests over our own page.

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, ImportModel, SetSetupMachine, SetStock};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Point3, cube};
use camcraft_app::operation::{Height, OpParams, SrcRef};
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use egui_kittest::kittest::Queryable;

use super::*;
use crate::egui_app::issues_card::rows::collect;
use crate::egui_app::test_harness::Harness;

/// A plate of 60 x 60 x 12, two through holes of Drill1 in Setup1, and Setup2
/// on a wire EDM machine.
fn job() -> State {
    let mut state = State::new();
    let (w, h) = (&state.world, &mut state.history);
    h.execute(w, ImportModel::from_mesh("plate", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 12.0))));
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 12.0 }, Location::default()).expect("stock"));
    let drill = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0400").expect("the drill").1;
    let drill = camcraft_app::tools::Tool { flute_len: 20.0, ..drill };
    h.execute(w, AddTool::new(w, "DR-0400", drill).expect("tool"));
    h.execute(w, CreateSetup::new(w, None, None).expect("Setup1"));
    let hole = |x: f64| Hole { xy: Point2::new(x, 5.0), radius: 2.0, entry_z: 12.0, floor_z: -2.0, through: true, stepped: false };
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(22.0),
        retract_z: None,
        top_z: Height::fixed(12.0),
        bottom_z: Some(Height::fixed(-2.0)),
        cycle: CycleChoice::Drill,
        peck: 0.0,
        deep_peck: None,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![hole(10.0), hole(-10.0)],
        cross: vec![],
        picks: Default::default(),
    };
    h.execute(w, CreateOperation::new(w, "Drill1", "DR-0400", SrcRef::Entity("plate".into()), params).expect("drill"));
    h.execute(w, GenerateOperation::new(w, "Drill1").expect("generates"));
    h.execute(w, CreateSetup::new(w, None, Some("Setup1")).expect("Setup2"));
    h.execute(w, SetSetupMachine::builtin(w, "Setup2", "Sodick AQ600L").expect("the wire machine"));
    h.execute(w, ActivateSetup::new(w, Some("Setup2")).expect("active"));
    state.doc_version += 1;
    state
}

fn page(state: State, size: egui::Vec2) -> Harness<'static, State> {
    let mut h = Harness::builder().with_size(size).build_ui_state(rows, state);
    h.run_steps(3);
    h
}

fn drain(h: &mut Harness<'static, State>) {
    h.run_steps(2);
    h.state_mut().drain_actions();
    h.run_steps(3);
}

fn asked(state: &State) -> Vec<String> {
    collect(state).into_iter().filter(|r| r.title().contains("start hole")).map(|r| format!("{} | {}", r.title(), r.subtitle())).collect()
}

#[test]
fn the_drilled_holes_are_taken_over_and_a_hole_that_is_not_made_is_said() {
    let state = job();
    let steps = state.history.done_len();
    let mut h = page(state, egui::vec2(420.0, 300.0));
    assert!(h.query_by_label("none stated").is_some());
    let at = h.get_by_label("Take 2 drilled holes").rect();
    h.get_by_label("Take 2 drilled holes").click();
    drain(&mut h);
    assert!(h.query_by_label("2 \u{b7} Drill1 of Setup1").is_some(), "{} (clicked at {at:?})", *h.state().status);
    assert!(h.query_by_label_contains("Take ").is_none(), "nothing is left to take");
    assert_eq!(h.state().history.done_len(), steps + 1, "one undo step");
    assert!(asked(h.state()).is_empty());

    let st = h.state_mut();
    let off = EditOperationParams::with_suppressed(&st.world, "Drill1", true).expect("suppressed");
    st.execute_edit(off);
    h.run_steps(2);
    assert!(h.query_by_label_contains("Start holes 1, 2: 'Drill1' is suppressed").is_some(), "one line for both");
    assert!(h.query_by_label("2 \u{b7} not made").is_some());
    let rows = asked(h.state());
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].starts_with("Setup2: 2 start holes are not made. |") && rows[0].contains("'Drill1' is suppressed"), "{rows:?}");
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    st.doc_version += 1;
    h.run_steps(2);
    assert!(h.query_by_label("2 \u{b7} Drill1 of Setup1").is_some(), "whole again");
    assert!(asked(h.state()).is_empty());
}

/// Holes drilled through the part that are no way through the stock the
/// wire cuts (its bottom on the drill's tip) are not offered, and the row
/// says why, with what helps - never an empty row.
#[test]
fn a_hole_that_is_no_way_through_is_said_on_the_row() {
    let mut state = job();
    let (w, h) = (&state.world, &mut state.history);
    if let Ok(c) = camcraft_app::commands::SetSetupStockSource::new(w, "Setup2", camcraft_app::setup_stock::StockSource::Own) {
        h.execute(w, c);
    }
    h.execute(w, SetStock::new(w, StockShape::Box { dx: 64.0, dy: 64.0, dz: 14.0 }, Location { pos: Point3::new(0.0, 0.0, -2.0), ..Location::default() }).expect("stock"));
    state.doc_version += 1;
    let h = page(state, egui::vec2(900.0, 300.0));
    assert!(h.query_by_label_contains("Take ").is_none(), "nothing to take");
    assert!(h.query_by_label_contains("'Drill1' does not go through the stock: it leaves only 0.000 mm for the wire at the bottom - drill at least").is_some(), "the row says why");
}

/// Another kind of machine has no start holes and no wire on its Stock page.
#[test]
fn a_mill_has_none_of_it() {
    let mut state = job();
    let (w, h) = (&state.world, &mut state.history);
    h.execute(w, ActivateSetup::new(w, Some("Setup1")).expect("the drilling"));
    state.doc_version += 1;
    let h = page(state, egui::vec2(420.0, 300.0));
    assert!(h.query_by_label(START_HOLES).is_none() && h.query_by_label(WIRE).is_none());
}

fn wires_of(state: &State) -> Vec<String> {
    let w = &state.world;
    setup::operation_order(w)
        .into_iter()
        .filter_map(|(_, e)| model::operation_of(w, &e))
        .filter(|o| matches!(o.params, OpParams::WireContour(_)))
        .map(|o| o.tool)
        .collect()
}

/// A new wire lists what it changes and changes nothing before Apply; Apply is
/// one undo step over both contours; Cancel keeps the wire; a wire that a
/// condition does not burn with is refused by the name of the contour.
#[test]
fn a_new_wire_waits_for_apply_and_is_one_undo_step() {
    let mut state = job();
    {
        let (w, h) = (&state.world, &mut state.history);
        let mut coated = camcraft_app::wire_tools::wire_tool(0.25);
        coated.material_group = "zinc coated".into();
        for (name, tool) in [("EDM-W025", camcraft_app::wire_tools::wire_tool(0.25)), ("EDM-W025Z", coated), ("EDM-W030", camcraft_app::wire_tools::wire_tool(0.30))] {
            h.execute(w, AddTool::new(w, name, tool).expect(name));
        }
        let kind = camcraft_app::operation::KindInfo::ALL.iter().position(|k| k.label == "Wire Contour").expect("wire kind");
        for name in ["Die1", "Die2"] {
            let mut params = crate::operations::quick_params(kind);
            camcraft_app::operation::seed_condition(w, "EDM-W025", &mut params);
            h.execute(w, CreateOperation::new(w, name, "EDM-W025", SrcRef::Entity("plate".into()), params).expect(name));
        }
    }
    state.doc_version += 1;
    let mut h = page(state, egui::vec2(700.0, 500.0));
    let choose = |h: &mut Harness<'static, State>, wire: &str| {
        h.get_by(|n| n.role() == egui::accesskit::Role::ComboBox).click();
        h.run_steps(3);
        h.get_by(|n| n.role() != egui::accesskit::Role::ComboBox && n.label().as_deref() == Some(wire)).click();
        h.run_steps(3);
    };
    let both = |t: &str| vec![t.to_owned(); 2];
    let steps = h.state().history.done_len();
    choose(&mut h, "EDM-W025Z");
    for c in setup_wire::plan(&h.state().world, Some("Setup2"), "EDM-W025Z").expect("fits") {
        let line = change_line(&c, h.state().units());
        assert!(h.query_by_label(&line).is_some(), "the page lists {line}");
    }
    assert_eq!((wires_of(h.state()), h.state().history.done_len()), (both("EDM-W025"), steps), "nothing before Apply");
    h.get_by_label(CANCEL_WIRE).click();
    drain(&mut h);
    assert_eq!((wires_of(h.state()), h.state().history.done_len()), (both("EDM-W025"), steps), "Cancel keeps it");
    choose(&mut h, "EDM-W025Z");
    h.get_by_label(APPLY_WIRE).click();
    drain(&mut h);
    assert_eq!((wires_of(h.state()), h.state().history.done_len()), (both("EDM-W025Z"), steps + 1), "{}", *h.state().status);
    let st = h.state_mut();
    assert!(st.history.undo(&st.world));
    st.doc_version += 1;
    h.run_steps(3);
    assert_eq!(wires_of(h.state()), both("EDM-W025"), "one undo puts both back");
    let why = setup_wire::plan(&h.state().world, Some("Setup2"), "EDM-W030").expect_err("another wire than the condition");
    assert!(why.contains("Die1"), "{why}");
}
