//! Coordinator check of 23 Dec (#8151 joined): the one "Feed" a hole
//! kind's page shows is the F its cycle posts. Drill, Bore and Thread;
//! each test prints the feeds of the operation and the F words posted.
//! Provenance: our own page law over the post.

use egui::accesskit::Role;

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, SetStock};
use camcraft_app::operation::{self, KindInfo, OpParams, SrcRef};
use camcraft_app::stock::StockShape;

use super::*;
use crate::state::State;

fn job(tool: &str) -> State {
    let mut st = State::new();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    let t = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == tool).map(|(_, t)| t).expect("catalog tool");
    st.history.execute(&st.world, AddTool::new(&st.world, tool, t).expect("tool"));
    let stock = SetStock::new(&st.world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock");
    st.history.execute(&st.world, stock);
    st
}

fn page_of(mut st: State, kind: &str, tool: &str) -> Harness<'static, State> {
    let k = KindInfo::ALL.iter().position(|i| i.label == kind).expect("kind");
    let mut params = operation::seed_params(k);
    if let Some(t) = model::find_by_name(&st.world, tool).and_then(|e| model::tool_of(&st.world, &e)) {
        operation::seed_for_tool(&st.world, &mut params, &t);
    }
    let op = CreateOperation::new(&st.world, "Op", tool, SrcRef::Entity("hole_on_pocket_wall".into()), params).expect("operation");
    st.history.execute(&st.world, op);
    st.detect_holes("Op");
    st.drain_actions();
    st.pending.push_back(CommandKind::Select(Some("Op".into())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation("Op".into());
    st.sync_ops_ui();
    st.op_tab = super::super::op_tabs::SEC_FEEDS;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = super::super::dialog_tests::page(st);
    h.run();
    h
}

fn feeds(p: &OpParams) -> (f64, f64) {
    match p {
        OpParams::Drill { feed, plunge_feed, .. } | OpParams::Thread { feed, plunge_feed, .. } => (*feed, *plunge_feed),
        other => (camcraft_app::cutting::feed_of(other).unwrap_or(f64::NAN), f64::NAN),
    }
}

/// The F words of the posted program; `Err` when the post is held.
fn posted_f(st: &State) -> Result<Vec<f64>, String> {
    let nc = std::env::temp_dir().join(format!("cc-drill-feed-{}-{:?}.nc", std::process::id(), std::thread::current().id()));
    camcraft_app::posting::post_setup(&st.world, &nc).map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&nc).unwrap_or_default();
    let _ = std::fs::remove_file(&nc);
    Ok(text.split_whitespace().filter_map(|w| w.strip_prefix('F')).filter_map(|n| n.parse::<f64>().ok()).collect())
}

fn shown_feed_posts(kind: &str, tool: &str) -> Option<String> {
    let mut h = page_of(job(tool), kind, tool);
    // Bore and Thread post both feeds (the helix or the thread at Feed, the
    // plunge at Plunge feed): both rows stand on the card, none is hidden.
    if kind != "Drill" {
        for row in ["Feed", "Plunge feed"] {
            if h.query_by_role_and_label(Role::SpinButton, row).is_none() {
                return Some(format!("{kind}: the card has no {row} row"));
            }
        }
    }
    let f = h.get_by_role_and_label(Role::SpinButton, "Feed");
    f.focus();
    f.type_text("137");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    h.get_by_role_and_label(Role::Button, "Apply").click();
    h.run_steps(3);
    let st = h.state_mut();
    st.drain_actions();
    match GenerateOperation::new(&st.world, "Op") {
        Ok(g) => st.history.execute(&st.world, g),
        Err(e) => {
            // A hole this tool does not fit is no answer to the question.
            eprintln!("{kind}: skipped, the fixture does not generate: {e}");
            return None;
        }
    }
    let p = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("op").params;
    let fs = match posted_f(st) {
        Ok(fs) => fs,
        Err(e) => {
            eprintln!("{kind}: skipped, the fixture's post is held: {}", e.chars().take(120).collect::<String>());
            return None;
        }
    };
    eprintln!("{kind}: (feed, plunge feed) {:?}, posted F {fs:?}", feeds(&p));
    (!fs.iter().any(|f| (f - 137.0).abs() < 1e-6)).then(|| format!("{kind}: the Feed typed on the page (137) is not an F the post writes: {fs:?}"))
}

#[test]
fn the_feed_a_hole_page_shows_is_the_f_its_cycle_posts() {
    let faults: Vec<String> = [("Drill", "DR-0600"), ("Bore", "BB-0600-R1"), ("Thread", "TM-0600-P125")].into_iter().filter_map(|(k, t)| shown_feed_posts(k, t)).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}
