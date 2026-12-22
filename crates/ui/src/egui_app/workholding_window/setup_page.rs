//! Workholding library slice 42b: the "This setup" page of the Workholding
//! window: the workholding that the setup holds, one kit value row each
//! (its name and its kind), and the way to the library. It reads the
//! document and queues nothing; the items are edited on the setup's
//! Workholding group, as before.
//! Provenance: our own page over the SolidCraft kit's sections and value
//! rows (flow v2 2.1, workholding DESIGN 3); no HSMWorks material involved.

use egui::Ui;
use solidcraft_ui_kit::{Text, section, text, value_row};

use camcraft_app::fixture;

use super::Page;
use crate::egui_app::layout::button;
use crate::state::State;

/// What the page says when the setup holds nothing.
pub(crate) const EMPTY: &str = "The setup holds no workholding yet.";

/// What a placed fixture is, with its main facts.
fn facts(world: &flecs_ecs::prelude::World, e: &flecs_ecs::prelude::Entity, u: camcraft_app::units::Unit) -> String {
    let mm = |v: f64| format!("{} {}", camcraft_app::units::len(v, u, 3), u.suffix());
    let Some(d) = fixture::def_of(world, e) else { return "Fixture".to_owned() };
    if let Some(v) = &d.vise {
        return format!("Built-in vise {} · jaws {} apart", v.size, mm(v.opening));
    }
    if let Some(p) = d.plate.plate.as_ref().and_then(|p| p.params.as_ref()) {
        return format!("Fixture plate {}", p.size);
    }
    if let Some(a) = &d.accessory {
        return a.label().to_owned();
    }
    "Own shape".to_owned()
}

/// Draw the page for `setup`.
pub(super) fn draw(ui: &mut Ui, state: &mut State, setup: &str) {
    let declared = (!setup.is_empty()).then_some(setup);
    let u = state.units();
    let items: Vec<(String, String)> = fixture::tagged(&state.world, declared).into_iter().map(|(n, e)| {
        let kind = facts(&state.world, &e, u);
        (n, kind)
    }).collect();
    let title = if setup.is_empty() { "The setup".to_owned() } else { setup.to_owned() };
    section(ui, ("workholding-this-setup", "items"), &title, true, |ui| {
        if items.is_empty() {
            text(ui, EMPTY, Text::Note("workholding-empty"));
        }
        for (name, kind) in &items {
            value_row(ui, name, kind);
        }
    });
    if button(ui, "Add from the library…").on_hover_text("Open the Library page").clicked() {
        state.workholding.page = Page::Library;
    }
}
