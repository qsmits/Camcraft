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
    ui.horizontal(|ui| {
        if button(ui, "Add from the library…").on_hover_text("Open the Library page").clicked() {
            state.workholding.page = Page::Library;
        }
        // Slice 42e: the stack of this setup as one library row.
        let why = camcraft_app::fixture_library::capture(&state.world, declared).err();
        let r = crate::egui_app::layout::button_enabled(ui, why.is_none(), SAVE)
            .on_hover_text("Save the vise, the parallels and the stock's seat as one set-up in My fixtures");
        let r = match &why {
            Some(w) => r.on_disabled_hover_text(w.as_str()),
            None => r,
        };
        if r.clicked() {
            save_setup(state, declared);
        }
    });
}

/// The words of the button that saves the stack.
pub(crate) const SAVE: &str = "Save set-up…";

/// Save the stack of `setup` as a set-up in My fixtures, starred, and show it
/// on the Library page.
fn save_setup(state: &mut State, setup: Option<&str>) {
    let stack = match camcraft_app::fixture_library::capture(&state.world, setup) {
        Ok(s) => s,
        Err(why) => return super::actions::finish(state, Err(why), None),
    };
    let taken = |n: &str| state.workholding.list.as_ref().is_some_and(|l| l.iter().any(|e| !e.shipped && e.name == n));
    let first = stack.name();
    let name = if taken(&first) { (2..1000).map(|k| format!("{first} {k}")).find(|n| !taken(n)).unwrap_or(first) } else { first };
    let item = camcraft_app::fixture_library::LibraryItem { name: name.clone(), note: None, kind: camcraft_app::fixture_library::ItemKind::Setup(Box::new(stack)) };
    let done = state.fixture_library_path().and_then(|p| camcraft_app::fixture_library::add_item(&p, item, false).map_err(|e| e.to_string()));
    if done.is_ok() {
        super::star_added(state, std::slice::from_ref(&name));
        state.workholding.page = Page::Library;
        state.workholding.browse.show_all();
    }
    super::actions::finish(state, done.map(|()| format!("Saved {name}")), Some(&name));
}
