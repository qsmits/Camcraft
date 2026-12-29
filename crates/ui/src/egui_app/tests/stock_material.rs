//! #2015: the Stock page states the stock's workpiece material - a
//! Material group after Size, and a pick is one undoable
//! `SetStockMaterial` through the shell's queue.
//! Provenance: our own page law.

use super::*;

use camcraft_app::stock::StockShape;
use camcraft_app::tools::WorkMaterial;

#[test]
fn the_stock_page_states_the_stock_material_through_one_undo_step() {
    let mut harness = shell_harness();
    {
        let st = &mut harness.state_mut().state;
        if camcraft_app::setup::stock_entity(&st.world, None).is_none() {
            let cmd = camcraft_app::commands::SetStock::new(
                &st.world,
                StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 },
                Default::default(),
            )
            .expect("stock");
            st.history.execute(&st.world, cmd);
        }
        st.ui_target = UiTarget::Stock;
    }
    harness.run();
    let top = |h: &Harness<'static, ShellUi>, l: &str| h.get_by_label(l).rect().top();
    let (size, material, more) = (top(&harness, "Size"), top(&harness, "Workpiece material"), top(&harness, "Position and rotation"));
    assert!(size < material && material < more, "the material sits under the size: {size} {material} {more}");
    let st = &mut harness.state_mut().state;
    let active = camcraft_app::setup::active(&st.world);
    st.pending.push_back(CommandKind::SetStockMaterial(Some(WorkMaterial::Brass)));
    st.drain_actions();
    assert_eq!(camcraft_app::stock_material::of_setup(&st.world, active.as_deref()), Some(WorkMaterial::Brass));
    assert!(st.history.undo(&st.world));
    assert_eq!(camcraft_app::stock_material::of_setup(&st.world, active.as_deref()), None);

    // #3262: Copper is in ALL at its discriminant index and selectable on stock.
    assert_eq!(WorkMaterial::ALL.get(WorkMaterial::Copper as usize), Some(&WorkMaterial::Copper));
    st.pending.push_back(CommandKind::SetStockMaterial(Some(WorkMaterial::Copper)));
    st.drain_actions();
    assert_eq!(camcraft_app::stock_material::of_setup(&st.world, active.as_deref()), Some(WorkMaterial::Copper));
    assert!(st.history.undo(&st.world));
    assert_eq!(camcraft_app::stock_material::of_setup(&st.world, active.as_deref()), None);
}

/// #9632: the page of a setup that takes over a stock shows the material of that stock, says
/// whose it is, and a pick there is one for both.
#[test]
fn the_page_of_a_taken_stock_shows_and_sets_its_material() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupStockSource, SetStock};
    let mut harness = shell_harness();
    let names = {
        let st = &mut harness.state_mut().state;
        while camcraft_app::setup::names(&st.world).len() < 2 {
            let from = camcraft_app::setup::names(&st.world).pop();
            st.history.execute(&st.world, CreateSetup::new(&st.world, None, from.as_deref()).expect("setup"));
        }
        let names = camcraft_app::setup::names(&st.world);
        st.history.execute(&st.world, ActivateSetup::new(&st.world, Some(&names[0])).expect("first"));
        st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock"));
        st.history.execute(&st.world, SetSetupStockSource::new(&st.world, &names[1], camcraft_app::setup_stock::StockSource::FromPrevious).expect("carry"));
        st.history.execute(&st.world, ActivateSetup::new(&st.world, Some(&names[1])).expect("second"));
        st.ui_target = UiTarget::Stock;
        st.doc_version += 1;
        names
    };
    harness.run_steps(3);
    let line = format!("The stock of {}, which this setup takes over. A pick here is for both.", names[0]);
    assert!(harness.query_by_label(&line).is_some());
    let st = &mut harness.state_mut().state;
    st.pending.push_back(CommandKind::SetStockMaterial(Some(WorkMaterial::Brass)));
    st.drain_actions();
    for name in &names {
        assert_eq!(camcraft_app::stock_material::of_setup(&st.world, Some(name)), Some(WorkMaterial::Brass), "{name}");
    }
}

/// A setup keeps the brass of a project of before on a block of steel. A pick of the brass that
/// the row shows already gives both one material, as the line says.
#[test]
fn a_pick_of_the_shown_material_joins_the_setup_and_its_block() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, History, SetSetupStockSource, SetStock, SetStockMaterial};
    use egui::accesskit::Role;
    let (w, mut h) = (camcraft_app::world::new_world(), History::default());
    for (name, m) in [("Setup1", WorkMaterial::MildSteel), ("Setup2", WorkMaterial::Brass)] {
        h.execute(&w, CreateSetup::new(&w, Some(name), None).expect("setup"));
        h.execute(&w, ActivateSetup::new(&w, Some(name)).expect("active"));
        h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock"));
        h.execute(&w, SetStockMaterial::new(&w, Some(m)).expect("material"));
    }
    h.execute(&w, SetSetupStockSource::new(&w, "Setup2", camcraft_app::setup_stock::StockSource::FromPrevious).expect("carry"));
    let text = camcraft_app::project::save_text(&w).expect("save").replace("\"block_material\": true", "\"block_material\": false");
    let mut harness = shell_harness();
    let st = &mut harness.state_mut().state;
    camcraft_app::project::open(&st.world, &text).expect("open");
    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some("Setup2")).expect("active"));
    st.ui_target = UiTarget::Stock;
    st.doc_version += 1;
    harness.run_steps(3);
    let reads = |h: &Harness<'static, ShellUi>| ["Setup1", "Setup2"].map(|s| camcraft_app::stock_material::of_setup(&h.state().state.world, Some(s)));
    assert_eq!(reads(&harness), [Some(WorkMaterial::MildSteel), Some(WorkMaterial::Brass)]);
    harness.run_steps(5);
    assert_eq!(reads(&harness), [Some(WorkMaterial::MildSteel), Some(WorkMaterial::Brass)], "no pick, no change");
    harness.get_by_role_and_label(Role::ComboBox, "Workpiece material").click();
    harness.run_steps(3);
    harness.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("Brass")).last().expect("the entry").click();
    harness.run_steps(3);
    assert_eq!(reads(&harness), [Some(WorkMaterial::Brass); 2]);
}

/// Setup1 is mild steel, and Setup2 with a Face has its own brass. The tool has a row for steel.
fn steel_and_brass(source: Option<camcraft_app::setup_stock::StockSource>) -> crate::state::State {
    use camcraft_app::commands::{ActivateSetup, AddTool, CreateOperation, CreateSetup, SetSetupStockSource, SetStock, SetStockMaterial};
    let mut st = crate::state::State::new();
    let tool = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    let row = camcraft_app::tool_cutting_rows::CuttingRow::plain(Some(WorkMaterial::MildSteel), 1500.0, 120.0);
    let tool = camcraft_app::tools::Tool { rpm: 4000.0, feed: 800.0, cutting: vec![row], ..tool };
    st.history.execute(&st.world, AddTool::new(&st.world, "T", tool).expect("tool"));
    for (name, m) in [("Setup1", WorkMaterial::MildSteel), ("Setup2", WorkMaterial::Brass)] {
        st.history.execute(&st.world, CreateSetup::new(&st.world, Some(name), None).expect("setup"));
        st.history.execute(&st.world, ActivateSetup::new(&st.world, Some(name)).expect("active"));
        st.history.execute(&st.world, SetStock::new(&st.world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 40.0 }, Default::default()).expect("stock"));
        st.history.execute(&st.world, SetStockMaterial::new(&st.world, Some(m)).expect("material"));
    }
    let face = (0..camcraft_app::operation::KindInfo::ALL.len()).map(camcraft_app::operation::seed_params).find(|p| matches!(p, camcraft_app::operation::OpParams::Face { .. })).expect("a Face");
    st.history.execute(&st.world, CreateOperation::new(&st.world, "Op2", "T", camcraft_app::operation::SrcRef::Stock, face).expect("operation"));
    if let Some(source) = source {
        st.history.execute(&st.world, SetSetupStockSource::new(&st.world, "Setup2", source).expect("source"));
    }
    st.doc_version += 1;
    st
}

/// The status line says that a command lowered feeds beside what it is for.
#[test]
fn the_status_line_says_that_feeds_went_down() {
    let mut st = steel_and_brass(Some(camcraft_app::setup_stock::StockSource::FromPrevious));
    *st.status = "Setup2: the stock".to_owned();
    st.say_applied_edits();
    assert_eq!(st.status.as_str(), "Setup2: the stock - 1 operation: lower feeds for Mild steel");
    st.say_applied_edits();
    assert_eq!(st.status.matches("lower feeds").count(), 1, "one time");
}

/// A setup that keeps the material of a project of before has a note in Issues, which stops nothing.
#[test]
fn a_kept_material_is_a_note_in_issues() {
    use crate::egui_app::issues_card::rows::{self, Level};
    let about = |st: &crate::state::State| rows::collect(st).into_iter().filter(|r| r.cause.contains("runs the speeds and feeds for Brass")).collect::<Vec<_>>();
    let st = steel_and_brass(None);
    assert!(about(&st).is_empty());
    let mut file: serde_json::Value = serde_json::from_str(&camcraft_app::project::save_text(&st.world).expect("save")).expect("json");
    let setup = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2").expect("Setup2");
    setup["setup"]["stock_source"] = serde_json::json!("from_previous");
    let st = crate::state::State::new();
    camcraft_app::project::open(&st.world, &file.to_string()).expect("open");
    let found = about(&st);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].level == Level::Note && !found[0].say.stops && found[0].cause.contains("the stock of 'Setup1'") && found[0].cause.contains("Mild steel"), "{found:?}");
}

#[path = "chip_load_rows.rs"]
mod chip_load_rows; // #8143: the chip pair on the operation and in the Issues card
