//! The stock page's workpiece material (#2015): the material the active
//! setup's stock is, which picks the tools' cutting-data rows its
//! operations run. The stock is the one place that states it. A pick is one undoable `SetStockMaterial`,
//! queued like every page edit.
//! Provenance: our own page law.

use egui::Ui;

use camcraft_app::tools::WorkMaterial;

use crate::state::{CommandKind, State};

use super::fields::combo_with_missing;

/// The picker's first entry, while the stock has no material.
pub(super) const NOT_STATED: &str = "Not stated";

/// Draw the row; a hint while the setup has no stock to state it on.
pub(super) fn stock_material_row(ui: &mut Ui, state: &mut State) {
    let active = camcraft_app::setup::active(&state.world);
    if camcraft_app::setup::stock_entity(&state.world, active.as_deref()).is_none() {
        ui.label("Set a stock to state its workpiece material.");
        return;
    }
    // A material that a project of before stated for the document reads as that of the stock.
    let now = camcraft_app::stock_material::in_force(&state.world, active.as_deref());
    // One block has one material: the setup that the stock comes from states it.
    if let Some(source) = camcraft_app::stock_material::source_setup(&state.world, active.as_deref()).filter(|s| Some(s) != active.as_ref()) {
        if camcraft_app::stock_material::keeps_its_own(&state.world, active.as_deref()) {
            let its = camcraft_app::stock_material::in_force(&state.world, Some(&source)).map_or(NOT_STATED, |m| m.label());
            super::layout::prop_row_hint(ui, "Workpiece material", "a pick on the stock there gives both one material", |ui| {
                super::layout::list_row_wrapped(ui, format!("{} (saved with this setup; the stock of {source}: {its})", now.map_or(NOT_STATED, |m| m.label())))
            });
            return;
        }
        super::layout::prop_row_hint(ui, "Workpiece material", &format!("this setup takes over the stock of {source}: its material is set on the stock there"), |ui| {
            super::layout::list_row_wrapped(ui, format!("{} (stock of {source})", now.map_or(NOT_STATED, |m| m.label())))
        });
        return;
    }
    let first = usize::from(now.is_none());
    let mut names: Vec<&str> = [NOT_STATED][..first].to_vec();
    names.extend(WorkMaterial::ALL.iter().map(|m| m.label()));
    let mut idx = now.and_then(|m| WorkMaterial::ALL.iter().position(|x| *x == m)).map_or(0, |i| i + first);
    // While a setup on this stock keeps its own word, a pick of the material that is shown counts
    // too: it gives them one material.
    let stock = camcraft_app::stock_material::block_of(&state.world, active.as_deref());
    let joins = camcraft_app::setup::names(&state.world).iter().map(|s| Some(s.as_str())).any(|s| {
        camcraft_app::stock_material::keeps_its_own(&state.world, s) && camcraft_app::stock_material::block_of(&state.world, s) == stock
    });
    let shown = joins.then(|| names[idx]);
    if joins {
        idx = names.len();
    }
    ui.horizontal(|ui| {
        // #1119: the label names the combo.
        let lab = ui.label("Workpiece material");
        super::layout::named_by(ui, lab.id, |ui| combo_with_missing(ui, "stock.material", &mut idx, &names, shown));
    })
    .response
    .on_hover_text("The operations on this stock take the values of their tools for this material");
    let picked = idx.checked_sub(first).and_then(|i| WorkMaterial::ALL.get(i).copied());
    if idx < names.len() && (joins || picked != now) {
        state.pending.push_back(CommandKind::SetStockMaterial(picked));
    }
}
