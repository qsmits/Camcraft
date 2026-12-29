//! The stock page's workpiece material (#2015): the material the active
//! setup's stock is, which picks the tools' cutting-data rows its
//! operations are seeded from (the stock's, else the document's, else
//! each tool's Unknown row). A pick is one undoable `SetStockMaterial`,
//! queued like every page edit. The list has the materials only: where the
//! stock states none, the field shows the one of the document by its name.
//! Provenance: our own page law.

use egui::Ui;

use camcraft_app::tools::WorkMaterial;

use crate::state::{CommandKind, State};

use super::fields::combo_with_missing;

/// Draw the row; a hint while the setup has no stock to state it on.
pub(super) fn stock_material_row(ui: &mut Ui, state: &mut State) {
    let active = camcraft_app::setup::active(&state.world);
    if camcraft_app::setup::stock_entity(&state.world, active.as_deref()).is_none() {
        ui.label("Set a stock to state its workpiece material.");
        two_materials(ui, state, active.as_deref());
        return;
    }
    let now = camcraft_app::stock_material::of_setup(&state.world, active.as_deref());
    let names: Vec<&str> = WorkMaterial::ALL.iter().map(|m| m.label()).collect();
    // "Mild steel (document)" or "Not stated": what is in force is no entry of the list.
    let other = now.is_none().then(|| camcraft_app::stock_material::in_force_line(&state.world, active.as_deref()));
    let mut idx = now.and_then(|m| WorkMaterial::ALL.iter().position(|x| *x == m)).unwrap_or(names.len());
    super::layout::prop_row_hint(
        ui,
        "Workpiece material",
        "Picks each tool's cutting-data row for this setup's operations: the stock's material, else the document's, else the tool's Unknown row",
        |ui| combo_with_missing(ui, "stock.material", &mut idx, &names, other.as_deref()),
    );
    two_materials(ui, state, active.as_deref());
    if let Some(picked) = WorkMaterial::ALL.get(idx).copied().filter(|m| Some(*m) != now) {
        state.pending.push_back(CommandKind::SetStockMaterial(Some(picked)));
    }
}

/// #9632: the other material that the piece of the setup has, and that the post waits.
fn two_materials(ui: &mut Ui, state: &State, setup: Option<&str>) {
    if let Some(note) = super::issues_card::one_piece_rows::note(state, setup) {
        super::layout::note(ui, note);
    }
}
