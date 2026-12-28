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

/// Setup2 keeps the brass of a project of before on the steel of Setup1. A pick of the steel that
/// the page of Setup1 shows already gives both one material, as the line in Setup2 says.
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
    st.history.execute(&st.world, ActivateSetup::new(&st.world, Some("Setup1")).expect("active"));
    st.ui_target = UiTarget::Stock;
    st.doc_version += 1;
    harness.run_steps(3);
    let reads = |h: &Harness<'static, ShellUi>| ["Setup1", "Setup2"].map(|s| camcraft_app::stock_material::of_setup(&h.state().state.world, Some(s)));
    assert_eq!(reads(&harness), [Some(WorkMaterial::MildSteel), Some(WorkMaterial::Brass)]);
    harness.run_steps(5);
    assert_eq!(reads(&harness), [Some(WorkMaterial::MildSteel), Some(WorkMaterial::Brass)], "no pick, no change");
    harness.get_by_role_and_label(Role::ComboBox, "Workpiece material").click();
    harness.run_steps(3);
    harness.query_all_by(|n| n.role() != Role::ComboBox && n.label().as_deref() == Some("Mild steel")).last().expect("the entry").click();
    harness.run_steps(3);
    assert_eq!(reads(&harness), [Some(WorkMaterial::MildSteel); 2]);
}

#[path = "chip_load_rows.rs"]
mod chip_load_rows; // #8143: the chip pair on the operation and in the Issues card
#[path = "no_values.rs"]
mod no_values;
