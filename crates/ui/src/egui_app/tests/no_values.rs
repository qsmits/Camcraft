//! A tool without values for the material of the stock: one row in Issues for each tool, and
//! the warning on the operation page with the button that helps. The stock page of a setup that
//! takes over a stock reads its material.
//! Provenance: our own tests; no vendor material.

use egui::accesskit::Role;

use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, SetSetupStockSource, SetStock};
use camcraft_app::operation::{OpType, SrcRef, seed_for_tool, seed_params};
use camcraft_app::setup_stock::StockSource;
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};

use super::super::super::dialog_tests::page;
use crate::egui_app::theme;
use camcraft_ui_kit::contrast;
use super::*;

const STEEL: Option<WorkMaterial> = Some(WorkMaterial::MildSteel);

/// Setup1 with a pocket for each of `tools`, on steel.
fn doc(tools: &[(&str, Tool)], ops: &[(&str, &str)]) -> State {
    let mut st = State::new();
    st.history.execute(&st.world, CreateSetup::new(&st.world, None, None).expect("setup"));
    st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
    for (name, t) in tools {
        st.history.execute(&st.world, AddTool::new(&st.world, name, t.clone()).expect("tool"));
    }
    for (name, tool) in ops {
        let mut p = seed_params(OpType::Pocket.ordinal());
        let t = &tools.iter().find(|(n, _)| n == tool).expect("tool").1;
        seed_for_tool(&st.world, &mut p, t);
        st.history.execute(&st.world, CreateOperation::new(&st.world, name, tool, SrcRef::Stock, p).expect("op"));
    }
    st.pending.push_back(CommandKind::SetStockMaterial(STEEL));
    st.drain_actions();
    st
}

fn mill() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool")
}

fn click(h: &mut Harness<'static, State>, button: &str) {
    h.get_by_role_and_label(Role::Button, button).click();
    h.run_steps(3);
    h.state_mut().drain_actions();
    h.state_mut().sync_ops_ui();
    h.run_steps(3);
}

fn open(st: State, name: &str) -> Harness<'static, State> {
    let mut st = st;
    st.ui_target = UiTarget::Operation(name.into());
    st.sync_ops_ui();
    st.op_groups.show_only(st.op_ui.params().kind(), crate::egui_app::op_tabs::SEC_FEEDS);
    let mut h = page(st);
    h.run_steps(3);
    h
}

#[test]
fn issues_has_one_row_for_each_tool_without_values() {
    let own = Tool { feed: 2000.0, ..mill() };
    let st = doc(&[("Mine", own), ("EM", mill())], &[("A", "Mine"), ("B", "Mine"), ("C", "EM")]);
    assert_eq!(*st.status, "Stock is now mild steel. 1 operation has a new speed and feed.");
    let rows = crate::egui_app::issues_card::rows::collect(&st);
    let said: Vec<&str> = rows.iter().filter_map(|r| r.say.title.as_deref()).filter(|t| t.contains("has no values")).collect();
    assert_eq!(said, ["Mine has no values for mild steel.", "EM has no values for mild steel. The suggestion runs: S5889 F1413."]);
    let of_mine = rows.iter().find(|r| r.cause.starts_with("Mine has")).expect("a row");
    assert!(of_mine.cause.ends_with("Operations: A, B") && !of_mine.say.stops, "{}", of_mine.cause);
}

/// Each button does what its warning says.
#[test]
fn the_button_of_the_warning_helps() {
    for (tool, button, line, speed) in [
        (Tool { feed: 2000.0, ..mill() }, "Use suggestion", "Mild steel \u{b7} suggested values", Some(5889.0)),
        (mill(), "Save in the tool", "Mild steel \u{b7} values from the tool", None),
    ] {
        let mut h = open(doc(&[("T", tool)], &[("A", "T")]), "A");
        assert!(h.query_by_label_contains("T has no values for mild steel").is_some(), "{button}");
        click(&mut h, button);
        // The tool still has none for the other operations, so the warning says what runs.
        let still = h.query_by_label_contains("T has no values for mild steel. The suggestion runs: S5889 F1413.").is_some();
        assert!(still == speed.is_some() && h.query_by_label(line).is_some(), "{button}: {}", *h.state().status);
        let op = model::find_by_name(&h.state().world, "A").and_then(|e| model::operation_of(&h.state().world, &e)).expect("op");
        assert_eq!((op.spindle_rpm, camcraft_app::cutting::feed_of(&op.params)), (speed, Some(1413.0)), "{button}");
    }
    let mut h = open(doc(&[("T", Tool { tool_material: None, ..mill() })], &[("A", "T")]), "A");
    assert!(h.query_by_label_contains("there is no suggestion: the tool does not say HSS or carbide").is_some());
    click(&mut h, "Open the tool");
    assert_eq!(h.state().tool_library.as_ref().and_then(|v| v.open_tool()), Some("T"));
}

#[test]
fn the_stock_page_of_a_taken_stock_reads_its_material() {
    let mut st = doc(&[("T", mill())], &[]);
    let first = camcraft_app::setup::active(&st.world).expect("setup");
    st.history.execute(&st.world, CreateSetup::new(&st.world, None, Some(&first)).expect("second"));
    let second = camcraft_app::setup::names(&st.world).pop().expect("second");
    st.history.execute(&st.world, SetSetupStockSource::new(&st.world, &second, StockSource::FromPrevious).expect("carry"));
    let picks = |st: State| {
        let mut h = page(st);
        h.run_steps(3);
        let combos = h.query_all_by(|n| n.role() == Role::ComboBox && n.label().is_some_and(|l| l == "Workpiece material")).count();
        (combos, h.query_by_label_contains(&format!("Mild steel (stock of {first})")).is_some())
    };
    st.ui_target = UiTarget::Stock;
    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some(&second)).expect("active"));
    st.doc_version += 1;
    assert_eq!(picks(st), (0, true));
    let mut st = doc(&[("T", mill())], &[]);
    st.ui_target = UiTarget::Stock;
    assert_eq!(picks(st).0, 1, "the stock itself states it");
}

/// The warning is body text: it reads at 4.5:1 or more on the panel, dark and light. The orange
/// of the marks is 2:1 on the light panel.
#[test]
fn the_warning_reads_in_both_themes() {
    for (name, t) in [("dark", theme::Tokens::DARK), ("light", theme::Tokens::LIGHT)] {
        theme::set_current(&t);
        let mut h = open(doc(&[("T", Tool { feed: 2000.0, ..mill() })], &[("A", "T")]), "A");
        theme::apply(&h.ctx);
        h.run_steps(3);
        let ink = super::super::theme_strong_ink::texts(&h).into_iter().find(|(s, _, _)| s.contains("T has no values")).map(|(_, _, ink)| ink);
        theme::set_current(&theme::Tokens::DARK);
        let ink = ink.unwrap_or_else(|| panic!("{name}: the warning is painted"));
        let r = [t.ink, t.ink_alt].map(|ground| contrast::ratio(ink, ground));
        eprintln!("{name}: the warning {ink:?} reads {:.2}:1 and {:.2}:1; the mark ink {:.2}:1", r[0], r[1], contrast::ratio(t.warn_ink, t.ink));
        assert!(r.iter().all(|r| *r >= contrast::BODY), "{name}: {r:?}");
    }
}

/// "Use suggestion" leaves the other operation of the tool alone, and "Save in the tool" beside
/// it moves both.
#[test]
fn use_suggestion_and_save_in_the_tool_stand_beside_each_other() {
    let mut h = open(doc(&[("T", Tool { feed: 2000.0, ..mill() })], &[("A", "T"), ("B", "T")]), "A");
    let feed = |h: &Harness<'static, State>, name: &str| {
        let w = &h.state().world;
        model::find_by_name(w, name).and_then(|e| model::operation_of(w, &e)).and_then(|op| camcraft_app::cutting::feed_of(&op.params))
    };
    click(&mut h, "Use suggestion");
    assert_eq!((feed(&h, "A"), feed(&h, "B")), (Some(1413.0), Some(2000.0)));
    assert_eq!(*h.state().status, "A runs the suggestion S5889 F1413. T keeps its values");
    h.get_by_label("Save in the tool").click();
    h.run_steps(3);
    h.state_mut().drain_actions();
    assert_eq!((feed(&h, "A"), feed(&h, "B")), (Some(1413.0), Some(1413.0)));
    assert_eq!(*h.state().status, "S5889 F1413 saved in T: B S5800 F2000 to S5889 F1413");
}
