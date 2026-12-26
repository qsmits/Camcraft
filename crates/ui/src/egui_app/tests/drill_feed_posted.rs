//! Coordinator check of 23 Dec: the one "Feed" the Drill card shows is the
//! F its cycle posts (the plunge feed), typed or taken from the
//! suggestion; each test prints the feeds and the F words posted.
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
    // Long enough to reach the hole's floor without its shank or holder in
    // the part: the post is not held, so its F words are read.
    // A stated tool material: the drill's suggestion needs one.
    let tool_material = t.tool_material.or(Some(camcraft_app::tools::ToolMaterial::Hss));
    let t = camcraft_app::tools::Tool { flute_len: t.flute_len.max(45.0), shank_len: t.shank_len.max(20.0), tool_material, ..t };
    st.history.execute(&st.world, AddTool::new(&st.world, tool, t).expect("tool"));
    let stock = SetStock::new(&st.world, StockShape::Box { dx: 200.0, dy: 200.0, dz: 15.0 }, Default::default()).expect("stock");
    st.history.execute(&st.world, stock);
    st
}

fn page_of(mut st: State, kind: &str, tool: &str) -> Harness<'static, State> {
    if kind == "Thread" {
        // A thread mill cuts a hole that a drill ahead of it opened.
        let d = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").map(|(_, t)| t).expect("drill");
        let d = camcraft_app::tools::Tool { flute_len: d.flute_len.max(45.0), shank_len: d.shank_len.max(20.0), ..d };
        st.history.execute(&st.world, AddTool::new(&st.world, "DR-0600", d).expect("drill"));
        let k = KindInfo::ALL.iter().position(|i| i.label == "Drill").expect("Drill");
        let mut dp = operation::seed_params(k);
        if let OpParams::Drill { break_through, .. } = &mut dp {
            // Past the thread mill's lowest point.
            *break_through = Some(3.0);
        }
        let op = CreateOperation::new(&st.world, "Drill0", "DR-0600", SrcRef::Entity("hole_on_pocket_wall".into()), dp).expect("drill op");
        st.history.execute(&st.world, op);
        st.detect_holes("Drill0");
        st.drain_actions();
        st.history.execute(&st.world, GenerateOperation::new(&st.world, "Drill0").expect("the drill generates"));
    }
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
        OpParams::Drill { feed, plunge_feed, .. } | OpParams::Bore { feed, plunge_feed, .. } | OpParams::Thread { feed, plunge_feed, .. } => (*feed, *plunge_feed),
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
    if kind == "Thread" {
        // The new operation moved the inputs of the drill ahead of it.
        st.history.execute(&st.world, GenerateOperation::new(&st.world, "Drill0").expect("the drill generates again"));
    }
    match GenerateOperation::new(&st.world, "Op") {
        Ok(g) => st.history.execute(&st.world, g),
        Err(e) => return Some(format!("{kind}: the fixture does not generate: {e}")),
    }
    let p = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("op").params;
    let fs = match posted_f(st) {
        Ok(fs) => fs,
        Err(e) => return Some(format!("{kind}: the fixture's post is held: {}", e.chars().take(160).collect::<String>())),
    };
    eprintln!("{kind}: (feed, plunge feed) {:?}, posted F {fs:?}", feeds(&p));
    if kind == "Drill" {
        return (!fs.iter().any(|f| (f - 137.0).abs() < 1e-6)).then(|| format!("{kind}: the Feed typed on the page (137) is not an F the post writes: {fs:?}"));
    }
    // Bore and Thread (coordinator, 23 Dec): each feed row the page shows
    // stands as F in the file on the moves its label names - Feed on the
    // turns, Plunge feed on the way down - and no F in the file is missing
    // on the page.
    let (feed, plunge) = match &p {
        OpParams::Bore { feed, plunge_feed, .. } | OpParams::Thread { feed, plunge_feed, .. } => (*feed, *plunge_feed),
        _ => (f64::NAN, f64::NAN),
    };
    let e = model::find_by_name(&st.world, "Op").expect("op");
    let tp = model::toolpath_of(&st.world, &e).expect("path");
    let on = |k: camcraft_app::cl::MoveKind| tp.path.moves.iter().filter(move |m| m.kind == k).filter_map(|m| m.feed).collect::<Vec<f64>>();
    let (turns, down) = (on(camcraft_app::cl::MoveKind::Feed), on(camcraft_app::cl::MoveKind::Plunge));
    eprintln!("{kind}: turns at {:?}, way down at {:?}", turns.iter().fold(Vec::<f64>::new(), |mut v, f| { if !v.contains(f) { v.push(*f) } v }), down.iter().fold(Vec::<f64>::new(), |mut v, f| { if !v.contains(f) { v.push(*f) } v }));
    let has = |f: f64| fs.iter().any(|x| (x - f).abs() < 1e-6);
    let mut faults = Vec::new();
    if turns.is_empty() || !turns.iter().all(|f| (f - feed).abs() < 1e-6) || !has(feed) {
        faults.push(format!("Feed {feed} is not the F of the turns"));
    }
    if !down.is_empty() && (!down.iter().all(|f| (f - plunge).abs() < 1e-6) || !has(plunge)) {
        faults.push(format!("Plunge feed {plunge} is not the F of the way down"));
    }
    if fs.iter().any(|f| (f - feed).abs() > 1e-6 && (f - plunge).abs() > 1e-6) {
        faults.push("an F in the file is not on the page".to_owned());
    }
    (!faults.is_empty()).then(|| format!("{kind}: {faults:?}; posted F {fs:?}"))
}

#[test]
fn the_feed_a_hole_page_shows_is_the_f_its_cycle_posts() {
    let faults: Vec<String> = [("Drill", "DR-0600"), ("Bore", "EM-0400-2FL"), ("Thread", "TM-0600-P125")].into_iter().filter_map(|(k, t)| shown_feed_posts(k, t)).collect();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The suggestion path ("Use suggestion", `ApplyCuttingData`): the Feed the
/// Drill card shows after it is the F the cycle posts.
#[test]
fn after_use_suggestion_the_drill_card_shows_the_f_its_cycle_posts() {
    let mut st = job("DR-0600");
    st.history.execute(&st.world, camcraft_app::commands::SetStockMaterial::new(&st.world, Some(camcraft_app::tools::WorkMaterial::Aluminium6061)).expect("material"));
    let mut h = page_of(st, "Drill", "DR-0600");
    h.get_by_role_and_label(Role::Button, "Apply suggestion").click();
    h.run_steps(3);
    let st = h.state_mut();
    st.drain_actions();
    st.sync_ops_ui();
    h.run_steps(3);
    let shown = h.get_by_role_and_label(Role::SpinButton, "Feed").value().unwrap_or_default();
    let shown: f64 = shown.split_whitespace().next().and_then(|n| n.parse().ok()).unwrap_or(f64::NAN);
    let st = h.state_mut();
    st.history.execute(&st.world, GenerateOperation::new(&st.world, "Op").expect("generate"));
    let p = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("op").params;
    let fs = posted_f(st).expect("the post");
    eprintln!("after the suggestion: shown {shown}, (feed, plunge feed) {:?}, posted F {fs:?}", feeds(&p));
    assert!(fs.iter().any(|f| (f - shown).abs() < 0.5), "the shown Feed {shown} is the F posted: {fs:?}");
}

/// A tap that holds other feeds, as a file or an agent can state them: the header and
/// the row show its pitch at its speed, which no typed feed moves.
#[test]
fn a_tap_with_a_stored_feed_shows_the_feed_of_its_pitch() {
    use super::super::op_page::table::summary_of;
    use super::super::op_tabs::SEC_FEEDS;
    let (name, tap) = camcraft_app::tools::catalog().into_iter().find(|(_, t)| t.kind == camcraft_app::tools::ToolKind::Tap).expect("a tap");
    let mut st = job(name);
    let mut params = operation::seed_params(KindInfo::ALL.iter().position(|i| i.label == "Drill").expect("Drill"));
    let OpParams::Drill { cycle, feed, plunge_feed, .. } = &mut params else { panic!("a drill") };
    (*cycle, *feed, *plunge_feed) = (camcraft_app::drilling::CycleChoice::Tap, 777.0, 777.0);
    let op = CreateOperation::new(&st.world, "Tap", name, SrcRef::Entity("hole_on_pocket_wall".into()), params).expect("operation");
    st.history.execute(&st.world, op);
    st.pending.push_back(CommandKind::Select(Some("Tap".into())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation("Tap".into());
    st.sync_ops_ui();
    st.op_tab = SEC_FEEDS;
    st.op_groups.show_only(st.op_ui.params.kind(), SEC_FEEDS);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = super::super::dialog_tests::page(st);
    h.run();
    assert_eq!(feeds(&h.state().op_ui.params), (777.0, 777.0), "the input state");
    let want = camcraft_app::units::feed(tap.pitch * tap.rpm, h.state().units());
    assert_ne!(want, camcraft_app::units::feed(777.0, h.state().units()));
    let head = summary_of(h.state(), SEC_FEEDS);
    assert!(head.contains(&want) && !head.contains("777"), "the header: {head}, not {want}");
    assert!(h.query_by_label_contains(&want).is_some() && h.query_by_label_contains("777").is_none(), "the row shows {want}");
}
