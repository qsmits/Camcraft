//! Coordinator BLOCKER of 23 Dec on the main trial (#8143 joined): the
//! Tool card shows the speed that POSTS - the operation's own, else the
//! tool's row for the material in force on the operation's setup
//! (`posting::posted_rpm_in`) - and a typed speed is the operation's own
//! even when it equals the tool's number. Face, Pocket, Contour and Drill,
//! in two setups of different material, with and without a row.
//! Provenance: our own page law over main's posted speed.

use egui::accesskit::Role;

use camcraft_app::commands::{AddTool, CreateOperation, CreateSetup, SetStock, SetStockMaterial};
use camcraft_app::operation::{self, KindInfo, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::WorkMaterial;

use super::*;
use crate::state::State;

const MILL: &str = "EM-0600-4FL";
const DRILL: &str = "DR-0600";

/// A part, the catalog, and two setups: Setup1's stock aluminium, Setup2's
/// mild steel. `rows`: the two tools have 6000 rpm of their own and an
/// aluminium row of 12000 rpm.
fn job(rows: bool) -> State {
    let mut st = State::new();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    for (name, tool) in camcraft_app::tools::catalog() {
        if [MILL, DRILL].contains(&name) {
            let cutting = if rows { vec![CuttingRow::plain(Some(WorkMaterial::Aluminium6061), 12000.0, tool.feed)] } else { Vec::new() };
            let t = camcraft_app::tools::Tool { rpm: 6000.0, cutting, ..tool };
            st.history.execute(&st.world, AddTool::new(&st.world, name, t).expect("tool"));
        }
    }
    let stock = |st: &mut State, m: WorkMaterial| {
        let cmd = SetStock::new(&st.world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock");
        st.history.execute(&st.world, cmd);
        st.history.execute(&st.world, SetStockMaterial::new(&st.world, Some(m)).expect("material"));
    };
    if camcraft_app::setup::active(&st.world).is_none() {
        st.history.execute(&st.world, CreateSetup::new(&st.world, None, None).expect("Setup1"));
    }
    stock(&mut st, WorkMaterial::Aluminium6061);
    st.history.execute(&st.world, CreateSetup::new(&st.world, None, None).expect("Setup2"));
    st.pending.push_back(CommandKind::ActivateSetup(Some("Setup2".into())));
    st.drain_actions();
    stock(&mut st, WorkMaterial::MildSteel);
    st
}

/// A `kind` operation named `name` in `setup`, its page open on the Tool group.
fn page_of(mut st: State, kind: &str, setup: &str, name: &str) -> Harness<'static, State> {
    st.pending.push_back(CommandKind::ActivateSetup(Some(setup.into())));
    st.drain_actions();
    let k = KindInfo::ALL.iter().position(|i| i.label == kind).expect("kind");
    let (tool, src) = if kind == "Drill" { (DRILL, SrcRef::Entity("hole_on_pocket_wall".into())) } else if kind == "Face" { (MILL, SrcRef::Stock) } else { (MILL, SrcRef::Entity("hole_on_pocket_wall".into())) };
    let op = CreateOperation::new(&st.world, name, tool, src, operation::seed_params(k)).expect("operation");
    st.history.execute(&st.world, op);
    st.pending.push_back(CommandKind::Select(Some(name.into())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation(name.into());
    st.sync_ops_ui();
    st.op_tab = super::super::op_tabs::SEC_FEEDS;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = super::super::dialog_tests::page(st);
    h.run();
    h
}

fn shown(h: &Harness<'static, State>) -> f64 {
    let v = h.get_by_role_and_label(Role::SpinButton, "Spindle speed").value().unwrap_or_default();
    v.split_whitespace().next().and_then(|n| n.parse::<f64>().ok()).unwrap_or(f64::NAN)
}

fn posted(h: &Harness<'static, State>, name: &str) -> f64 {
    let w = &h.state().world;
    let op = model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).expect("op");
    let tool = model::find_by_name(w, &op.tool).and_then(|e| model::tool_of(w, &e)).expect("tool");
    camcraft_app::posting::posted_rpm_in(w, &op, &tool)
}

#[test]
fn the_tool_card_shows_the_speed_that_posts_in_every_kind_and_setup() {
    for rows in [true, false] {
        for kind in ["Face", "2D Pocket", "2D Contour", "Drill"] {
            for (setup, want) in [("Setup1", if rows { 12000.0 } else { 6000.0 }), ("Setup2", 6000.0)] {
                let h = page_of(job(rows), kind, setup, "Op");
                assert_eq!(posted(&h, "Op"), want, "{kind} in {setup}, rows {rows}: the post's speed");
                assert_eq!(shown(&h), want, "{kind} in {setup}, rows {rows}: the card shows the speed that posts");
            }
        }
    }
}

/// The worst case of the review: the tool's own 6000, its aluminium row
/// 12000, aluminium stock; the user types 6000 - the post writes S6000.
/// And the reader's case (S6): typing the row's own 12000 also makes it the
/// operation's own, so a later change to steel still posts S12000. Each
/// step reads draft -> document -> posted.
#[test]
fn a_typed_speed_equal_to_the_tools_own_or_the_rows_own_still_posts() {
    for typed in [6000.0, 12000.0] {
        let mut h = page_of(job(true), "2D Pocket", "Setup1", "Op");
        assert_eq!(shown(&h), 12000.0);
        let f = h.get_by_role_and_label(Role::SpinButton, "Spindle speed");
        f.focus();
        f.type_text(&format!("{typed:.0}"));
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!(h.state().op_ui.spindle_rpm, Some(typed), "draft: the typed {typed} is the operation's own");
        h.get_by_role_and_label(Role::Button, "Apply").click();
        h.run_steps(3);
        h.state_mut().drain_actions();
        h.run_steps(2);
        let own = {
            let st = h.state();
            camcraft_app::model::find_by_name(&st.world, "Op").and_then(|e| camcraft_app::model::operation_of(&st.world, &e)).and_then(|o| o.spindle_rpm)
        };
        assert_eq!(own, Some(typed), "document: the operation stores {typed}");
        assert_eq!(posted(&h, "Op"), typed, "posted: S{typed}");
        let st = h.state_mut();
        st.history.execute(&st.world, camcraft_app::commands::SetStockMaterial::new(&st.world, Some(WorkMaterial::MildSteel)).expect("steel stock"));
        assert_eq!(posted(&h, "Op"), typed, "after a change to steel the typed {typed} still posts");
    }
}

#[test]
fn review_b12_zero_does_not_clear_a_fixed_spindle() {
    let mut h = page_of(job(true), "Drill", "Setup1", "Op");
    for input in ["1888", "0"] {
        let f = h.get_by_role_and_label(Role::SpinButton, "Spindle speed");
        f.focus();
        f.type_text(input);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        assert_eq!(h.state().op_ui.spindle_rpm, Some(1888.0), "after {input}");
    }
    assert!(h.query_by_label_contains("above zero").is_some() || h.state().status.contains("above zero"));
}

#[test]
fn review_b17_rejected_number_does_not_freeze_automatic_speed() {
    let mut h = page_of(job(true), "2D Pocket", "Setup1", "Op");
    let f = h.get_by_role_and_label(Role::SpinButton, "Spindle speed");
    f.focus();
    f.type_text("abc");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().op_ui.spindle_rpm, None, "rejected text does not make the shown value a fixed rpm");
    assert!(h.query_by_label_contains("Enter a finite number").is_some());
    let st = h.state_mut();
    st.history.execute(&st.world, camcraft_app::commands::SetStockMaterial::new(&st.world, Some(WorkMaterial::MildSteel)).expect("steel stock"));
    assert_eq!(posted(&h, "Op"), 6000.0);
}
