//! A built-in accessory's figures on its Fixtures-page row (#789): the
//! row's own size draft (one per accessory, so two rows never reset each
//! other); leaving an edited field queues one `SetAccessory` (card grammar G7).
//! A shank holder has rows of its own (slice 42k, `fixture_shank_rows`).
//! Provenance: our own layout over our own accessory commands.

use egui::Ui;

use camcraft_app::{fixture, model};

use crate::state::{CommandKind, State};

/// Draw accessory `name`'s figures, if it is a built-in accessory.
pub(super) fn sizes(ui: &mut Ui, state: &mut State, name: &str) {
    let Some(def) = model::find_by_name(&state.world, name).and_then(|e| fixture::def_of(&state.world, &e)) else { return };
    let Some(live) = def.accessory else { return };
    if def.fixed_parallels {
        // These dimensions can only change as part of a checked fit.
        let u = state.units();
        for (_, label, value) in live.dims() {
            let text = format!("{} {}", camcraft_app::units::len(value, u, 3), u.suffix());
            super::layout::grammar::value(ui, label, &text);
        }
        super::layout::hint(ui, "Change this pair on the vise’s Parallels row.");
        return;
    }
    if let Some(h) = camcraft_app::accessory::shank::of(&live) {
        super::fixture_shank_rows::rows(ui, state, name, h);
        return;
    }
    let u = state.units();
    // Card grammar (G7): the sizes land when a field is left; no Apply
    // button. The item line above says what the accessory is.
    let id = format!("accessory-sizes-{name}");
    super::fixture_accessory_dialog::dims_grid(ui, u, &id, state.accessory_size_draft(name, &live), None);
    let editing = ui.ctx().memory(|m| m.focused().is_some()) || ui.input(|i| i.pointer.any_down());
    let draft = state.accessory_size_draft(name, &live).clone();
    // One try for each draft: a refused one is said once, not every frame.
    let tried = ui.make_persistent_id(("accessory-sizes-tried", name));
    let last = ui.data(|d| d.get_temp::<camcraft_app::accessory::Accessory>(tried));
    if !editing && draft != live && last.as_ref() != Some(&draft) {
        ui.data_mut(|d| d.insert_temp(tried, draft.clone()));
        state.pending.push_back(CommandKind::SetAccessory { name: name.to_owned(), params: draft });
    }
}
