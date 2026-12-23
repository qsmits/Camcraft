//! Add accessory keeps a draft until Place. Preview, matching, dimensions
//! and checks use the same vise as the Properties row.
//! Provenance: CamCraft's fixture dialog and vise fit.

use super::{
    Accessory, Pick, Preview, Set, State, Ui, Unit, fields, label, layout, menu, prop_row, seat_rows, size, suggestions, typed,
};
use crate::state::{AccessoryDraft, FixtureLibDialog, ParallelFit};

pub(crate) fn draft_preview(state: &mut State) -> Option<Result<Preview, String>> {
    let Some(FixtureLibDialog::Accessory(d)) = &state.fixture_lib else { return None };
    let vise = d.in_vise.as_deref()?;
    if !matches!(d.params, Accessory::Parallels { .. }) {
        return None;
    }
    let path = state.fixture_library_path();
    state.parallel_set.refresh(path);
    Some(seat_rows::parallels(state, (!d.setup.is_empty()).then_some(d.setup.as_str()), vise))
}

pub(crate) fn fit_rows(ui: &mut Ui, u: Unit, d: &mut AccessoryDraft, set: &mut Set, preview: Option<&Result<Preview, String>>) {
    let Some(preview) = preview else { return };
    let fit = match preview {
        Ok(fit) => fit,
        Err(why) => {
            layout::note(ui, why);
            return;
        }
    };
    let Some(p) = size(&d.params) else { return };
    let (shown, height) = match d.parallel_fit {
        ParallelFit::Above => match fit.typed(p, d.above) {
            Ok((h, _)) => (label(h, u), h),
            Err(_) => ("Check fit".into(), d.above - fit.above_floor),
        },
        ParallelFit::Fixed => (label(p.height, u), p.height),
        ParallelFit::Floor => ("None".into(), 0.0),
    };
    let mut pick = menu(ui, set, fit, u, &shown);
    if d.parallel_fit == ParallelFit::Fixed {
        d.above = fit.measure(p).map_or(fit.above_floor + p.height, |(above, _)| above);
    } else if d.parallel_fit == ParallelFit::Floor {
        d.above = fit.above_floor;
    }
    let edited = prop_row(ui, "Stock top over the jaws", |ui| fields::num_field(ui, u, &mut d.above)).changed();
    if edited {
        d.parallel_fit = ParallelFit::Above;
        pick = typed(set, fit, d.above).map(Pick::Pair);
    }
    if d.parallel_fit == ParallelFit::Above && pick.is_none() {
        pick = suggestions(ui, set, fit, u, height).map(Pick::Pair);
    }
    match pick {
        Some(Pick::Floor) => d.parallel_fit = ParallelFit::Floor,
        Some(Pick::Pair(p)) => {
            d.params = p.accessory();
            d.parallel_fit = ParallelFit::Fixed;
        }
        Some(Pick::Other) => d.parallel_fit = ParallelFit::Fixed,
        None => {}
    }
    if d.parallel_fit == ParallelFit::Floor {
        return;
    }
    let Some(p) = size(&d.params) else { return };
    let reading = if d.parallel_fit == ParallelFit::Above { fit.typed(p, d.above) } else { fit.measure(p) };
    let Accessory::Parallels { height, thickness, length, spacing } = &mut d.params else { return };
    if d.parallel_fit == ParallelFit::Above {
        *height = reading.as_ref().map_or(d.above - fit.above_floor, |&(h, _)| h);
        prop_row(ui, "Height (set by the fit)", |ui| {
            ui.add_enabled_ui(false, |ui| fields::num_row(ui, u, height));
        });
    } else {
        prop_row(ui, "Height", |ui| fields::num_row(ui, u, height));
        layout::note(ui, "Stock edits keep this pair and change the height above the jaws.");
    }
    prop_row(ui, "Thickness", |ui| fields::num_row(ui, u, thickness));
    prop_row(ui, "Length", |ui| fields::num_row(ui, u, length));
    match reading {
        Ok((_, gap)) => *spacing = gap,
        Err(why) => {
            layout::note(ui, why);
            return;
        }
    }
    prop_row(ui, "Gap between", |ui| {
        ui.add_enabled_ui(false, |ui| fields::num_row(ui, u, spacing));
    });
}
