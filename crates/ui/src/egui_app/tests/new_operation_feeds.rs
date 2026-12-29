//! #9696: a new milling operation on the page. It shows the feed that runs, the line says where that
//! comes from, a tool without values for the material has a warning, and an edit of another field
//! keeps the feed one that nobody gave. Structural only: no golden PNG.
//! Provenance: our own shell harness tests over the app's feed rule.

use camcraft_app::commands::AddTool;
use camcraft_app::open_feeds::{self, OpenFeeds, pair};
use camcraft_app::operation::KindInfo;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, ToolMaterial, WorkMaterial};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::feeds_another_kind::mcp;
use super::feeds_typed_again::{Page, type_in};
use super::*;
use crate::egui_app::op_tabs::{SEC_FEEDS, adv};
use crate::state::State;

/// Two pockets made by the window on a mill of S4000 F400 with a row for brass, S2000 F150. The stock
/// is mild steel.
fn document() -> State {
    let mut st = State::new();
    let mill = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("catalog");
    let cutting = vec![CuttingRow::plain(Some(WorkMaterial::Brass), 2000.0, 150.0)];
    let mill = Tool { rpm: 4000.0, feed: 400.0, flutes: Some(4), tool_material: Some(ToolMaterial::Carbide), cutting, ..mill };
    st.history.execute(&st.world, AddTool::new(&st.world, "MILL", mill).expect("tool"));
    mcp(&mut st, "set_stock", json!({ "box": { "dx": 80.0, "dy": 60.0, "dz": 20.0 } }));
    mcp(&mut st, "set_stock_material", json!({ "material": "mild_steel" }));
    let kind = KindInfo::ALL.iter().position(|k| k.label == "2D Pocket").expect("kind");
    for name in ["P", "Q"] {
        let params = crate::operations::retype(&camcraft_app::operation::seed_params(kind), kind);
        st.pending.push_back(CommandKind::CreateOperation { name: name.into(), tool: "MILL".into(), src: SrcRef::Stock, params });
    }
    st.drain_actions();
    st
}

fn page(mut st: State) -> Page {
    st.pending.push_back(CommandKind::Select(Some("P".into())));
    st.ui_target = UiTarget::Operation("P".into());
    st.drain_actions();
    st.sync_ops_ui();
    let mut h = Harness::builder().with_size(egui::Vec2::new(700.0, 2400.0)).build_ui_state(
        |ui, st: &mut State| {
            crate::egui_app::params_page::params_fields(ui, st, SEC_FEEDS);
            crate::egui_app::params_page::params_fields(ui, st, adv(SEC_FEEDS));
            crate::egui_app::feeds_page::cutting_group(ui, st, "P");
            crate::egui_app::feeds_page::take_typed_feed(ui, st);
        },
        st,
    );
    h.run_steps(3);
    h
}

/// The stored feeds, those that run, and the marks.
fn feeds(st: &State, name: &str) -> ((f64, f64), (f64, f64), OpenFeeds) {
    let e = model::find_by_name(&st.world, name).expect(name);
    let of = |op: Option<camcraft_app::schema::Operation>| pair(&op.expect(name).params).expect("feeds");
    (of(model::stored_operation_of(&st.world, &e)), of(model::operation_of(&st.world, &e)), open_feeds::of(&st.world, &e))
}

fn settle(h: &mut Page) {
    h.state_mut().drain_actions();
    h.state_mut().sync_ops_ui();
    h.run_steps(3);
}

const NEW: ((f64, f64), (f64, f64), OpenFeeds) = ((1200.0, 300.0), (400.0, 100.0), OpenFeeds::BOTH);

#[test]
fn a_new_pocket_shows_and_runs_the_feed_of_its_tool() {
    let st = document();
    assert_eq!(feeds(&st, "P"), NEW);
    let mut h = page(st);
    assert_eq!((pair(&h.state().op_ui.params), h.state().has_page_edits()), (Some((400.0, 100.0)), false));
    // Another field of the page, then the feed.
    type_in(&mut h, "Plunge feed", "90");
    assert!(h.state_mut().apply_open_page(""), "{}", *h.state().status);
    settle(&mut h);
    assert_eq!(feeds(h.state(), "P"), ((1200.0, 90.0), (400.0, 90.0), OpenFeeds { feed: true, plunge_feed: false }));
    type_in(&mut h, "Feed", "400");
    assert!(h.state_mut().apply_open_page(""), "{}", *h.state().status);
    settle(&mut h);
    assert_eq!(feeds(h.state(), "P").2, OpenFeeds::default(), "the shown number, typed, is given");
}

/// The port that the user edits in the operation graph is the one feed that is given, also with the
/// number that stood there. Another tool is faster then: a given feed stays.
#[test]
fn the_graph_gives_the_port_that_was_edited() {
    let fast = |st: &mut State| {
        let tool = model::find_by_name(&st.world, "MILL").and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
        st.run(CommandKind::AddTool { name: "FAST".into(), tool: Tool { feed: 800.0, ..tool } });
        mcp(st, "set_tool", json!({ "operation": "P", "tool": "FAST" }));
        feeds(st, "P").1
    };
    for (label, text, want, then) in [
        ("Feed", "400", ((400.0, 300.0), (400.0, 100.0), OpenFeeds { feed: false, plunge_feed: true }), (400.0, 100.0)),
        ("Plunge feed", "100", ((1200.0, 100.0), (400.0, 100.0), OpenFeeds { feed: true, plunge_feed: false }), (800.0, 100.0)),
        ("Stepdown", "0.4", NEW, (800.0, 200.0)),
    ] {
        let mut st = document();
        st.debug_op_graph = true;
        // Without a helix each field of the graph stands inside the window.
        mcp(&mut st, "edit_operation", json!({ "name": "P", "params": { "entry": "plunge" } }));
        assert_eq!(feeds(&st, "P"), NEW);
        st.pending.push_back(CommandKind::Select(Some("P".into())));
        st.drain_actions();
        let mut h = super::op_graph_edit::graph(st);
        let at = h.state().op_graph_layout.to_global.expect("a view") * h.get_by_role_and_label(Role::SpinButton, label).rect().center();
        assert!(h.ctx.content_rect().contains(at), "{label} at {at:?} is outside the window");
        super::op_graph_edit::type_into(&mut h, label, text);
        h.state_mut().drain_actions();
        assert_eq!(feeds(h.state(), "P"), want, "{label}: {}", *h.state().status);
        assert_eq!(fast(h.state_mut()), then, "{label}, then a faster tool");
    }
}

/// While another tool waits for Apply, the page has no suggestion of the one of before.
#[test]
fn a_tool_that_waits_for_apply_has_no_warning() {
    let mut st = document();
    let tool = model::find_by_name(&st.world, "MILL").and_then(|e| model::tool_of(&st.world, &e)).expect("tool");
    st.run(CommandKind::AddTool { name: "HSS".into(), tool: Tool { rpm: 1000.0, feed: 100.0, tool_material: Some(ToolMaterial::Hss), cutting: Vec::new(), ..tool } });
    let mut h = page(st);
    assert!(h.query_by_label_contains("\u{26a0}").is_some());
    h.state_mut().put_tool_in_draft("HSS");
    h.run_steps(3);
    assert!(h.query_by_label_contains("\u{26a0}").is_none() && h.query_by_label("Use suggestion").is_none(), "nothing speaks for HSS yet");
    assert!(h.state_mut().apply_open_page(""), "{}", *h.state().status);
    settle(&mut h);
    let s = camcraft_app::cutting::suggest(&h.state().world, "P").expect("a suggestion");
    assert!(h.query_by_label_contains(&format!("HSS has no values for mild steel. It runs S1000 F100. Suggested: S{:.0} F{:.0}.", s.rpm, s.feed)).is_some());
}

#[test]
fn the_page_warns_and_its_two_buttons_do_what_they_say() {
    for (button, tool_moves) in [("Use suggestion", false), ("Save in the tool", true)] {
        let mut h = page(document());
        let tool = |h: &Page| model::find_by_name(&h.state().world, "MILL").and_then(|e| model::tool_of(&h.state().world, &e)).expect("tool");
        let before = tool(&h);
        assert!(h.query_by_label("Mild steel \u{b7} general values of the tool").is_some());
        let s = camcraft_app::cutting::suggest(&h.state().world, "P").expect("a suggestion");
        let words = format!("\u{26a0} MILL has no values for mild steel. It runs S4000 F400. Suggested: S{:.0} F{:.0}.", s.rpm, s.feed);
        assert!(h.query_by_label(&words).is_some(), "{words}");
        assert_eq!(h.query_all_by_label(button).count(), 1, "{button}: one time on the page");
        h.get_by_role_and_label(Role::Button, button).click();
        h.run_steps(2);
        settle(&mut h);
        assert_eq!((feeds(h.state(), "P").1.0, tool(&h) != before), (s.feed, tool_moves), "{button}: {}", *h.state().status);
        // The other pocket has nothing of it, or the tool's own feed up to its start value.
        let other = if tool_moves { tool(&h).feed.min(1200.0) } else { 400.0 };
        assert_eq!((feeds(h.state(), "Q").0.0, feeds(h.state(), "Q").1.0), (1200.0, other), "{button}");
        assert!(h.get_by_role_and_label(Role::Button, button).accesskit_node().is_disabled(), "it runs the suggestion");
        let st = h.state_mut();
        assert!(st.history.undo(&st.world));
        assert_eq!((feeds(h.state(), "P"), tool(&h)), (NEW, before), "{button}: one undo step");
    }
}

#[test]
fn a_tool_with_a_row_for_the_material_has_no_warning_and_issues_has_one_row_for_a_tool() {
    let mut st = document();
    let rows = |st: &State| crate::egui_app::issues_card::rows::collect(st).into_iter().filter(|r| r.cause.contains("has no values for")).collect::<Vec<_>>();
    let found = rows(&st);
    assert_eq!(found.len(), 1, "one tool, two operations");
    assert!(found[0].cause.starts_with("MILL has no values for mild steel.\nOperations: ") && found[0].cause.matches("Pocket").count() + found[0].cause.matches(", ").count() >= 1, "{}", found[0].cause);
    mcp(&mut st, "set_stock_material", json!({ "material": "brass" }));
    assert!(rows(&st).is_empty());
    let h = page(st);
    assert!(h.query_by_label("Brass \u{b7} values from the tool").is_some());
    assert!(h.query_by_label_contains("\u{26a0}").is_none());
}

/// The list has the materials only. A material of the document shows in the field with that word,
/// and a pick of the same one is a pick for the stock. Nothing changes without a pick.
#[test]
fn the_list_has_materials_and_the_field_names_the_document() {
    use camcraft_app::commands::{SetStock, SetWorkMaterial};
    let mut h = shell_harness();
    let st = &mut h.state_mut().state;
    let stock = SetStock::new(&st.world, camcraft_app::stock::StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock");
    st.history.execute(&st.world, stock);
    st.ui_target = UiTarget::Stock;
    st.doc_version += 1;
    let field = |h: &Harness<'static, ShellUi>| h.get_by_role_and_label(Role::ComboBox, "Workpiece material").value().unwrap_or_default();
    let own = |h: &Harness<'static, ShellUi>| {
        let w = &h.state().state.world;
        camcraft_app::stock_material::of_setup(w, camcraft_app::setup::active(w).as_deref())
    };
    h.run_steps(3);
    assert_eq!((field(&h).as_str(), own(&h)), ("Not stated", None));
    let st = &mut h.state_mut().state;
    st.history.execute(&st.world, SetWorkMaterial::new(&st.world, Some(WorkMaterial::MildSteel)).expect("document"));
    st.doc_version += 1;
    h.run_steps(5);
    assert_eq!((field(&h).as_str(), own(&h)), ("Mild steel (document)", None));
    h.get_by_role_and_label(Role::ComboBox, "Workpiece material").click();
    h.run_steps(3);
    let entries = |h: &Harness<'static, ShellUi>, label: &str| h.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some(label)).count();
    assert_eq!((entries(&h, "Brass") > 0, entries(&h, "As the document"), entries(&h, "Not stated")), (true, 0, 0));
    h.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("Mild steel")).last().expect("the entry").click();
    h.run_steps(3);
    assert_eq!((field(&h).as_str(), own(&h)), ("Mild steel", Some(WorkMaterial::MildSteel)));
}
