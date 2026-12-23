//! The joiner's walk of 23 Dec (owner's rule, 22 Dec: an operation page does
//! not edit the tool): "Use suggestion" on one operation makes the
//! suggestion THAT operation's own speed and feeds; a second operation on the
//! same tool keeps its posted S and F, and the tool's rows stay. "Save in the
//! tool" still writes the tool's row. Each test prints the numbers.
//! Provenance: our own page law over `cutting::suggest_for`.

use egui::accesskit::Role;

use camcraft_app::commands::{AddTool, CreateOperation, SetStock, SetStockMaterial};
use camcraft_app::operation::{self, KindInfo, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{ToolMaterial, WorkMaterial};

use super::*;
use crate::state::State;

const MILL: &str = "EM-0600-4FL";

/// Two 2D Pockets on one carbide end mill, mild steel stock; "A" open on its
/// Tool group.
fn two_on_one_tool() -> Harness<'static, State> {
    let mut st = State::new();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog tool");
    let t = camcraft_app::tools::Tool { tool_material: Some(ToolMaterial::Carbide), flutes: t.flutes.or(Some(4)), ..t };
    st.history.execute(&st.world, AddTool::new(&st.world, MILL, t).expect("tool"));
    st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 200.0, dy: 200.0, dz: 15.0 }, Default::default()).expect("stock"));
    st.history.execute(&st.world, SetStockMaterial::new(&st.world, Some(WorkMaterial::MildSteel)).expect("material"));
    let k = KindInfo::ALL.iter().position(|i| i.label == "2D Pocket").expect("kind");
    for name in ["A", "B"] {
        let op = CreateOperation::new(&st.world, name, MILL, SrcRef::Entity("hole_on_pocket_wall".into()), operation::seed_params(k)).expect("operation");
        st.history.execute(&st.world, op);
    }
    st.pending.push_back(CommandKind::Select(Some("A".into())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation("A".into());
    st.sync_ops_ui();
    st.op_tab = super::super::op_tabs::SEC_FEEDS;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = super::super::dialog_tests::page(st);
    h.run();
    h
}

/// (posted S, posted F) of `name`, and the tool as stored.
fn numbers(st: &State, name: &str) -> (f64, f64) {
    let op = model::find_by_name(&st.world, name).and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    let tool = model::find_by_name(&st.world, &op.tool).and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
    (camcraft_app::posting::posted_rpm_in(&st.world, &op, &tool), camcraft_app::cutting::feed_of(&op.params).unwrap_or(f64::NAN))
}

fn tool(st: &State) -> camcraft_app::tools::Tool {
    model::find_by_name(&st.world, MILL).and_then(|e| model::tool_of(&st.world, &e)).expect("tool")
}

#[test]
fn use_suggestion_is_this_operations_own_and_leaves_the_other_and_the_tool() {
    let mut h = two_on_one_tool();
    let s = camcraft_app::cutting::suggest(&h.state().world, "A").expect("a suggestion");
    let (b_before, tool_before) = (numbers(h.state(), "B"), tool(h.state()));
    h.get_by_role_and_label(Role::Button, crate::egui_app::suggestion_own::USE).click();
    h.run_steps(3);
    assert_eq!(h.state().op_ui.spindle_rpm, Some(s.rpm), "the page's draft takes the suggested speed as its own");
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    h.state_mut().drain_actions();
    let st = h.state();
    let (a, b) = (numbers(st, "A"), numbers(st, "B"));
    eprintln!("suggested S{} F{}; A posts {a:?}; B {b_before:?} -> {b:?}", s.rpm, s.feed);
    assert_eq!(a, (s.rpm, s.feed), "A posts the suggestion");
    assert_eq!(b, b_before, "B posts what it did");
    assert_eq!(tool(st), tool_before, "the tool's rows stay");
    // One undo step takes it back.
    let st = h.state_mut();
    st.history.undo(&st.world);
    let own = model::find_by_name(&st.world, "A").and_then(|e| model::operation_of(&st.world, &e)).and_then(|o| o.spindle_rpm);
    assert_eq!(own, None, "one undo step");
}

#[test]
fn save_in_the_tool_writes_the_tools_row_for_the_material() {
    let mut h = two_on_one_tool();
    let s = camcraft_app::cutting::suggest(&h.state().world, "A").expect("a suggestion");
    h.get_by_label(crate::egui_app::suggestion_own::SAVE).click();
    h.run_steps(2);
    h.state_mut().drain_actions();
    let st = h.state();
    let b = numbers(st, "B");
    eprintln!("saved S{} F{}; B posts {b:?}", s.rpm, s.feed);
    assert_eq!(b.0, s.rpm, "B, without a speed of its own, follows the tool's row");
}
