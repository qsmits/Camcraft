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
    let mut h = super::super::dialog_tests::page(two_on_one_state());
    h.run();
    h
}

fn two_on_one_state() -> State {
    let mut st = State::new();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog tool");
    // The user's own tool (another general feed): a shipped one has the
    // suggestion already.
    let t = camcraft_app::tools::Tool { tool_material: Some(ToolMaterial::Carbide), flutes: t.flutes.or(Some(4)), feed: t.feed - 100.0, ..t };
    st.history.execute(&st.world, AddTool::new(&st.world, MILL, t).expect("tool"));
    st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 200.0, dy: 200.0, dz: 15.0 }, Default::default()).expect("stock"));
    st.history.execute(&st.world, SetStockMaterial::new(&st.world, Some(WorkMaterial::MildSteel)).expect("material"));
    let k = KindInfo::ALL.iter().position(|i| i.label == "2D Pocket").expect("kind");
    // Made as the app makes an operation, with the numbers of its tool.
    let mut params = operation::seed_params(k);
    operation::seed_for_tool(&st.world, &mut params, &tool(&st));
    for name in ["A", "B"] {
        let op = CreateOperation::new(&st.world, name, MILL, SrcRef::Entity("hole_on_pocket_wall".into()), params.clone()).expect("operation");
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
    st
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

/// B13 (the last review, 23 Dec): the link on a page with tabs wrote the
/// tool's general values, and nothing at all under a speed of the operation.
#[test]
fn save_in_the_tool_on_a_page_with_tabs_makes_the_row_too() {
    for own in [None, Some(4321.0)] {
        let mut st = two_on_one_state();
        if own.is_some() {
            st.history.execute(&st.world, camcraft_app::commands::EditOperationParams::with_spindle_rpm(&st.world, "A", own).expect("own speed"));
        }
        st.sync_ops_ui();
        let before = tool(&st);
        let s = camcraft_app::cutting::suggest(&st.world, "A").expect("a suggestion");
        let mut h = Harness::builder().with_size(egui::vec2(620.0, 900.0)).build_ui_state(|ui, st: &mut State| super::super::feeds_page::cutting_group(ui, st, "A"), st);
        h.run();
        h.get_by_label(crate::egui_app::suggestion_own::SAVE).click();
        h.run_steps(2);
        h.state_mut().drain_actions();
        let now = tool(h.state());
        let pair = |m| camcraft_app::cutting_rows::row_in(&now, m).map(|r| (r.rpm, r.feed));
        assert_eq!(pair(None), Some((before.rpm, before.feed)), "the general values stay ({own:?}): {}", *h.state().status);
        assert_eq!(pair(Some(WorkMaterial::MildSteel)), Some((s.rpm, s.feed)), "a row for mild steel ({own:?})");
    }
}

/// The walk of 23 Dec: after "Use suggestion" the link was refused with
/// "already runs the suggestion", and the tool never got its row.
#[test]
fn save_in_the_tool_works_after_use_suggestion_and_leaves_the_operation() {
    let mut h = two_on_one_tool();
    let s = camcraft_app::cutting::suggest(&h.state().world, "A").expect("a suggestion");
    let before = tool(h.state());
    h.get_by_role_and_label(Role::Button, crate::egui_app::suggestion_own::USE).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    h.state_mut().drain_actions();
    let own = |st: &State| model::find_by_name(&st.world, "A").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    let a = own(h.state());
    h.get_by_label(crate::egui_app::suggestion_own::SAVE).click();
    h.run_steps(2);
    h.state_mut().drain_actions();
    let st = h.state_mut();
    assert!(st.status.starts_with("saved in tool"), "{}", *st.status);
    assert_eq!(numbers(st, "B").0, s.rpm, "B, without a speed of its own, follows the tool's new row");
    assert_eq!((own(st).spindle_rpm, own(st).params), (a.spindle_rpm, a.params), "A keeps its own numbers");
    let (now, steel) = (tool(st), Some(WorkMaterial::MildSteel));
    let general = camcraft_app::cutting_rows::row_in(&now, None).map(|r| (r.rpm, r.feed));
    assert_eq!(general, Some((before.rpm, before.feed)), "the general values, for every other material, stay");
    assert_eq!(camcraft_app::cutting_rows::row_in(&now, steel).map(|r| (r.material, r.rpm, r.feed)), Some((steel, s.rpm, s.feed)), "a row for mild steel");
    assert_eq!(camcraft_app::cutting_rows::row_in(&now, Some(WorkMaterial::ALL[0])).and_then(|r| r.material), None, "no row for another material");
    let again = camcraft_app::commands::ApplyCuttingData::in_tool(&st.world, "A").err().map(|e| e.to_string()).unwrap_or_default();
    assert!(again.contains("has these values for Mild steel already"), "{again}");
    st.history.undo(&st.world);
    assert_eq!(tool(st), before, "one undo step takes the row away");
}

/// The coordinator's rule (23 Dec): under a low load the cutting feed takes
/// the raised F, but a helix, ramp or plunge cuts at full engagement and
/// takes the table's feed without the raise. Use suggestion, Apply,
/// generate: no chip finding on the operation, and every helix or ramp move
/// (a move that falls while it cuts) runs at most at the table's feed.
fn entry_feeds_after_use(kind: &str, edit: impl Fn(&mut camcraft_app::operation::OpParams)) {
    let mut h = two_on_one_tool();
    {
        let st = h.state_mut();
        let k = KindInfo::ALL.iter().position(|i| i.label == kind).expect("kind");
        let mut p = operation::seed_params(k);
        edit(&mut p);
        st.history.execute(&st.world, CreateOperation::new(&st.world, "C", MILL, SrcRef::Entity("hole_on_pocket_wall".into()), p).expect("operation"));
        st.pending.push_back(CommandKind::Select(Some("C".into())));
        st.drain_actions();
        st.ui_target = UiTarget::Operation("C".into());
        st.sync_ops_ui();
        st.op_tab = super::super::op_tabs::SEC_FEEDS;
        st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    }
    h.run_steps(3);
    let s = camcraft_app::cutting::suggest(&h.state().world, "C").expect("a suggestion");
    let table = camcraft_app::suggestion_feeds::base_feed(&s);
    h.get_by_role_and_label(Role::Button, crate::egui_app::suggestion_own::USE).click();
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    let st = h.state_mut();
    st.drain_actions();
    st.history.execute(&st.world, camcraft_app::commands::GenerateOperation::new(&st.world, "C").expect("generate"));
    let e = model::find_by_name(&st.world, "C").expect("op");
    let op = model::operation_of(&st.world, &e).expect("op");
    let tp = model::toolpath_of(&st.world, &e).expect("path");
    let falling: Vec<f64> = tp.path.moves.iter().filter(|m| m.feed.is_some() && m.to.z < m.from.z - 1e-9).filter_map(|m| m.feed).collect();
    let chips = camcraft_app::chip_pair::warning_texts(&st.world, Some(&["C".to_owned()]));
    let held = camcraft_app::chip_pair::of_entity(&st.world, &e);
    eprintln!("{kind}: F {} (thinning {:?}), table {table}; cut at {:?}; entry feeds {:?}; chip warnings {chips:?}; finding {held:?}", s.feed, s.thinning, camcraft_app::cutting::feed_of(&op.params), falling.iter().fold(Vec::<f64>::new(), |mut v, f| { if !v.contains(f) { v.push(*f) } v }));
    assert_eq!(camcraft_app::cutting::feed_of(&op.params), Some(s.feed), "{kind}: the cut takes F");
    assert!(falling.iter().all(|f| *f <= table + 1e-6), "{kind}: every helix, ramp or plunge at most the table's {table}");
    assert!(chips.is_empty() && held.is_none(), "{kind}: our own suggestion trips no chip check");
}

#[test]
fn after_use_suggestion_the_entry_feeds_are_the_tables_and_no_chip_check_trips() {
    use camcraft_app::operation::OpParams;
    for load in [0.10, 0.17] {
        entry_feeds_after_use("2D Adaptive", |p| {
            if let OpParams::Adaptive2D { optimal_load, .. } = p {
                *optimal_load = load;
            }
        });
    }
    entry_feeds_after_use("2D Pocket", |p| {
        if let OpParams::Pocket { stepover, .. } = p {
            *stepover = 0.6;
        }
    });
    entry_feeds_after_use("2D Contour", |_| {});
}


/// The walk of 23 Dec (1366 x 768): "the tool's general values" ran into
/// "Change ›". At the narrowest pane the link keeps its place and the value
/// wraps beside it; the value names what the general values are for.
#[test]
fn the_values_row_keeps_its_link_clear_at_the_narrowest_pane() {
    let st = two_on_one_state();
    let group = crate::egui_app::cutting_record::group_words(&tool(&st).material_group);
    assert_eq!(crate::egui_app::cutting_record::group_words("aluminum"), "Aluminium", "the material list's spelling");
    assert_eq!(crate::egui_app::cutting_record::group_words("unobtainium"), "unobtainium", "an unknown text as it is");
    let mut h: Harness<'static, State> = Harness::builder()
        .with_size(egui::Vec2::new(300.0, 2400.0))
        .build_ui_state(|ui, st: &mut State| super::super::pages::properties(ui, st, &super::super::theme::current()), st);
    h.run_steps(3);
    let link = h.get_by_label("Change \u{203a}").rect();
    let words = format!("{} ({group})", crate::egui_app::cutting_record::NO_RECORD);
    let value = h.query_all_by(|n| [n.label(), n.value()].into_iter().flatten().any(|l| l == words)).next().unwrap_or_else(|| panic!("the value names its group: {words}")).rect();
    eprintln!("value {value:?}, link {link:?}");
    assert!(value.right() <= link.left() + 0.5 || value.top() >= link.bottom() - 0.5, "the value stays clear of the link: {value:?} {link:?}");
    assert!(value.right() <= 300.0 + 0.5, "inside the pane");
    assert!(h.query_by_label_contains("This tool has no values for mild steel").is_some(), "and why the suggestion differs");
}

/// Seen in a picture (walk f37): the numbers were the suggestion's, and the
/// row said "the tool's general values (Aluminium)" over a steel cut. The page,
/// its folded group and MCP say the source that the law used.
#[test]
fn the_values_row_names_the_source_that_the_law_used() {
    let shows = |typed: Option<f64>| {
        let mut st = two_on_one_state();
        // The shipped tool as it is.
        let shipped = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == MILL).map(|(_, t)| t).expect("catalog tool");
        st.pending.push_back(CommandKind::ChangeTool { name: MILL.to_owned(), tool: shipped });
        st.drain_actions();
        if typed.is_some() {
            let c = camcraft_app::commands::EditOperationParams::with_spindle_rpm(&st.world, "A", typed).expect("speed");
            st.execute_edit(c);
        }
        st.sync_ops_ui();
        let ask = serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "get_job", "arguments": {} } });
        let answer = camcraft_app::mcp::answer_live(&st.world, &mut st.history, None, &ask.to_string()).reply.expect("a reply");
        let job = serde_json::from_str::<serde_json::Value>(&answer).expect("JSON")["result"]["structuredContent"].clone();
        let row = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "A")).cloned().expect("A");
        let mut h = super::super::dialog_tests::page(st);
        h.run_steps(3);
        let sees = |h: &Harness<'static, State>, words: &str| h.query_all_by(|n| [n.label(), n.value()].into_iter().flatten().any(|l| l.contains(words))).next().is_some();
        assert!(!sees(&h, "general values") && !sees(&h, "has no values for mild steel"), "steel is not cut with aluminium numbers");
        let open = (sees(&h, "the suggestion for mild steel"), sees(&h, "speed typed, feed the suggestion for mild steel"));
        h.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("drill-cutting-data-open"), false));
        h.run_steps(3);
        // The folded group paints its summary, and says it as the header's text.
        let folded = h.query_all_by(|n| n.description().is_some_and(|d| d.contains("the suggestion for mild steel"))).next().is_some();
        (open, folded, row["values_from"].clone())
    };
    let suggestion = "the suggestion for mild steel";
    assert_eq!(shows(None), ((true, false), true, serde_json::json!({ "speed": suggestion, "feed": suggestion })));
    assert_eq!(shows(Some(5000.0)), ((true, true), true, serde_json::json!({ "speed": "typed", "feed": suggestion })));
}
