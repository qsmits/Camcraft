//! The stock page's workpiece material (#2015): the material the active
//! setup's stock is, which picks the tools' cutting-data rows its
//! operations are seeded from (the stock's, else the document's, else
//! each tool's Unknown row). A pick is one undoable `SetStockMaterial`,
//! queued like every page edit.
//! Provenance: our own page law.

use egui::Ui;

use camcraft_app::tools::WorkMaterial;

use crate::state::{CommandKind, State};

use super::fields::combo_with_missing;

/// The picker's first entry: the stock states none.
pub(super) const DOCUMENT: &str = "As the document";

/// Draw the row; a hint while the setup has no stock to state it on.
pub(super) fn stock_material_row(ui: &mut Ui, state: &mut State) {
    let active = camcraft_app::setup::active(&state.world);
    let source = camcraft_app::stock_material::source_setup(&state.world, active.as_deref());
    if camcraft_app::setup::stock_entity(&state.world, source.as_deref()).is_none() {
        ui.label("Set a stock to state its workpiece material.");
        return;
    }
    let now = camcraft_app::stock_material::of_setup(&state.world, active.as_deref());
    let mut names: Vec<&str> = vec![DOCUMENT];
    names.extend(WorkMaterial::ALL.iter().map(|m| m.label()));
    let mut idx = now.and_then(|m| WorkMaterial::ALL.iter().position(|x| *x == m)).map_or(0, |i| i + 1);
    // #9632: a setup that keeps its own word shows it as no entry of the list, so a pick of that
    // one counts too: it gives both one material.
    let kept = camcraft_app::stock_material::keeps_its_own(&state.world, active.as_deref()).then(|| names[idx]);
    if kept.is_some() {
        idx = names.len();
    }
    super::layout::prop_row_hint(
        ui,
        "Workpiece material",
        "Picks each tool's cutting-data row for this setup's operations: the stock's material, else the document's, else the tool's Unknown row",
        |ui| combo_with_missing(ui, "stock.material", &mut idx, &names, kept),
    );
    // #9632: one block has one material, also for a setup that takes it over.
    if let Some(source) = source.filter(|s| Some(s) != active.as_ref()) {
        let words = if kept.is_some() {
            let its = camcraft_app::stock_material::of_setup(&state.world, Some(&source)).map_or(DOCUMENT, |m| m.label());
            format!("Saved with this setup. The stock of {source}, which it takes over: {its}. A pick here gives both one material.")
        } else {
            format!("The stock of {source}, which this setup takes over. A pick here is for both.")
        };
        super::layout::note(ui, &words);
    }
    let picked = idx.checked_sub(1).and_then(|i| WorkMaterial::ALL.get(i).copied());
    let picks = if kept.is_some() { idx < names.len() } else { picked != now };
    if picks {
        state.pending.push_back(CommandKind::SetStockMaterial(picked));
    }
}
