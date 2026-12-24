//! The "Start holes" row (flow slice 50): the drilled holes of an earlier setup
//! are taken over with one click and one undo step, the row and Issues say when
//! one is not made, and undo makes it whole.
//! Gate map: covers ui::egui_app::setup_home (start_hole_row), ui::egui_app::issues_card::stock_reasons.
//! Provenance: our own tests over our own page.

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, EditOperationParams, GenerateOperation, ImportModel, SetSetupMachine, SetStock};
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
    state.doc_version += 1;
    state
}

fn asked(state: &State) -> Vec<String> {
    collect(state).into_iter().filter(|r| r.title().contains("start hole")).map(|r| format!("{} | {}", r.title(), r.subtitle())).collect()
}

#[test]
fn the_drilled_holes_are_taken_over_and_a_hole_that_is_not_made_is_said() {
    let state = job();
    let steps = state.history.done_len();
    let mut h = Harness::builder().with_size(egui::vec2(420.0, 200.0)).build_ui_state(|ui, st: &mut State| row(ui, st, "Setup2", "none \u{b7} from the operations"), state);
    h.run();
    assert!(h.query_by_label("none \u{b7} from the operations").is_some());
    let at = h.get_by_label("Take 2 drilled holes").rect();
    h.get_by_label("Take 2 drilled holes").click();
    h.run_steps(3);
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
    let fact = crate::egui_app::setup_home::wire::stock_fact(h.state(), Some("Setup2"));
    assert_ne!(fact.0, crate::egui_app::op_page::groups::Check::Set, "the Stock group has no tick: {fact:?}");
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
    let mut h = Harness::builder().with_size(egui::vec2(900.0, 200.0)).build_ui_state(|ui, st: &mut State| row(ui, st, "Setup2", "none \u{b7} from the operations"), state);
    h.run();
    assert!(h.query_by_label_contains("Take ").is_none(), "nothing to take");
    assert!(h.query_by_label_contains("'Drill1' does not go through the stock: it leaves only 0.000 mm for the wire at the bottom - drill at least").is_some(), "the row says why");
}
