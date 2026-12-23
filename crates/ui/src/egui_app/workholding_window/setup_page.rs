//! Workholding library slices 42b and 42e: the "This setup" page of the
//! Workholding window, on the shared library scaffold: the workholding that
//! the setup holds as a kit table at the left (name, kind, facts), the
//! selected item's detail card at the right, and in the footer "Add from
//! the library…" and "Save set-up…". It reads the document and queues
//! nothing; the items are edited on the setup's Workholding group.
//! Provenance: our own page over the shared library scaffold (flow v2 2.1,
//! workholding DESIGN 3); no HSMWorks material involved.

use egui::{Rect, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Column, Text, catalog_footer, scope, section, text, value_row};

use camcraft_app::fixture;
use camcraft_app::schema::FixtureDef;
use camcraft_app::units::Unit;

use super::Page;
use crate::egui_app::layout::{button, button_enabled};
use crate::egui_app::library_view::list::{self, ListGroup, ListRow, Marks};
use crate::egui_app::library_view::{self, Head};
use crate::state::State;

/// What the page says when the setup holds nothing.
pub(crate) const EMPTY: &str = "The setup holds no workholding yet.";
/// The words of the footer's way to the Library page.
pub(crate) const TO_LIBRARY: &str = "Add from the library…";

/// One item of the setup: its name, its kind and its facts.
#[derive(Clone, Debug)]
pub(super) struct Item {
    index: usize,
    cells: [String; 3],
}

impl ListRow for Item {
    fn index(&self) -> usize {
        self.index
    }
    fn key(&self) -> &str {
        &self.cells[0]
    }
    fn cell(&self, column: usize) -> &str {
        self.cells.get(column).map_or("", String::as_str)
    }
    fn id(&self) -> &str {
        &self.cells[0]
    }
    fn favorite(&self) -> bool {
        false
    }
    fn refused(&self) -> bool {
        false
    }
    fn hover(&self) -> &str {
        &self.cells[2]
    }
}

/// The kind and the facts of a placed fixture.
fn facts(d: Option<FixtureDef>, u: Unit) -> (String, String) {
    let shown = |v: f64| format!("{} {}", crate::egui_app::stock_info::shown_len(v, u), u.suffix());
    let Some(d) = d else { return ("Fixture".to_owned(), String::new()) };
    if let Some(v) = &d.vise {
        return ("Built-in vise".to_owned(), format!("{} · jaws {} apart", v.size, shown(v.opening)));
    }
    if let Some(p) = d.plate.plate.as_ref().and_then(|p| p.params.as_ref()) {
        return ("Fixture plate".to_owned(), p.size.clone());
    }
    if let Some(a) = &d.accessory {
        let main = a.dims().first().map(|(_, l, v)| format!("{l} {}", shown(*v))).unwrap_or_default();
        return (a.label().to_owned(), main);
    }
    ("Own shape".to_owned(), String::new())
}

/// The items of `setup`.
fn items(state: &State, setup: &str) -> Vec<Item> {
    let declared = (!setup.is_empty()).then_some(setup);
    let u = state.units();
    fixture::tagged(&state.world, declared)
        .into_iter()
        .enumerate()
        .map(|(index, (n, e))| {
            let (kind, facts) = facts(fixture::def_of(&state.world, &e), u);
            Item { index, cells: [n, kind, facts] }
        })
        .collect()
}

/// Draw the page for `setup` in the room `ui` has.
pub(super) fn draw(ui: &mut Ui, state: &mut State, setup: &str) {
    let items = items(state, setup);
    let room = ui.available_rect_before_wrap();
    let parts = library_view::split(ui, Rect::from_min_max(pos2(room.left(), room.top() + Tokens::get().space_4), room.max));
    let head = |number: usize, label: &'static str, column: Column<'static>| Head { number, label, column };
    let heads = vec![
        head(0, "Name", Column::new("Name", 1.0).flex().min_content_width(140.0)),
        head(1, "Kind", Column::new("Kind", 0.0).min_content_width(110.0)),
        head(2, "Facts", Column::new("Facts", 1.2).flex().min_content_width(140.0)),
    ];
    let title = if setup.is_empty() { "The setup".to_owned() } else { setup.to_owned() };
    let p = &mut state.workholding;
    let mut order = p.setup_browse.order;
    let selected = p.setup_selected.filter(|i| *i < items.len());
    let browse = &mut p.setup_browse;
    let mut hit = list::Hit::default();
    let marks = Marks { star: usize::MAX, name: 0, state: usize::MAX };
    library_view::place(ui, "workholding-setup-list", parts.list, |ui| {
        scope(ui, |ui| {
            library_view::table(ui, ("workholding-setup", parts.list), heads, &mut order, (!items.is_empty(), EMPTY), |ui, table| {
                let groups = std::iter::once(ListGroup { slot: 0, label: title.as_str(), rows: items.as_slice() });
                hit = list::rows(ui, table, groups, (browse, 0), (&[0, 1, 2], marks), (selected, None));
            });
        });
    });
    let p = &mut state.workholding;
    p.setup_browse.order = order;
    if let Some(i) = hit.chose.or(hit.assign) {
        p.setup_selected = Some(i);
    }
    let count = match items.len() {
        1 => "1 item".to_owned(),
        n => format!("{n} items"),
    };
    library_view::place(ui, "workholding-setup-count", parts.count, |ui| scope(ui, |ui| catalog_footer(ui, &count)));
    let picked = state.workholding.setup_selected.and_then(|i| items.get(i)).cloned();
    library_view::place(ui, "workholding-setup-detail", parts.detail, |ui| {
        scope(ui, |ui| {
            library_view::card::detail(ui, "workholding-setup-detail", None, |ui| match &picked {
                Some(it) => {
                    text(ui, &it.cells[0], Text::Heading("workholding-item"));
                    section(ui, ("workholding-item", "facts"), "In this setup", true, |ui| {
                        value_row(ui, "Kind", &it.cells[1]);
                        if !it.cells[2].is_empty() {
                            value_row(ui, "Facts", &it.cells[2]);
                        }
                    });
                    text(ui, "Its figures and place are edited on the setup's Workholding group.", Text::Note("workholding-item-note"));
                }
                None if items.is_empty() => {
                    text(ui, EMPTY, Text::Note("workholding-empty"));
                }
                None => {
                    text(ui, "Select an item to see its facts.", Text::Note("workholding-pick"));
                }
            });
        });
    });
}

/// The footer's left slot on this page: the way to the library and "Save
/// set-up…" (the stack of the setup as one library row, 42e).
pub(super) fn actions(ui: &mut Ui, state: &mut State, setup: &str) {
    let declared = (!setup.is_empty()).then_some(setup);
    if button(ui, TO_LIBRARY).on_hover_text("Open the Library page").clicked() {
        state.workholding.page = Page::Library;
    }
    let why = camcraft_app::fixture_library::capture(&state.world, declared).err();
    let r = button_enabled(ui, why.is_none(), SAVE).on_hover_text(SAVE_HELP);
    let r = match &why {
        Some(w) => r.on_disabled_hover_text(w.as_str()),
        None => r,
    };
    if r.clicked() {
        let _said = save_setup(state, declared);
    }
}

/// The words of the button that saves the stack.
pub(crate) const SAVE: &str = "Save set-up…";
const SAVE_HELP: &str = "Save the vise, the parallels and the stock's seat as one set-up in My fixtures";

/// Save the stack of `setup` as a set-up in My fixtures, starred, and show it
/// on the Library page.
fn save_setup(state: &mut State, setup: Option<&str>) -> Result<String, String> {
    let stack = match camcraft_app::fixture_library::capture(&state.world, setup) {
        Ok(s) => s,
        Err(why) => {
            super::actions::finish(state, Err(why.clone()), None);
            return Err(why);
        }
    };
    let taken = |n: &str| state.workholding.list.as_ref().is_some_and(|l| l.iter().any(|e| !e.shipped && e.name == n));
    let first = stack.name();
    let name = if taken(&first) { (2..1000).map(|k| format!("{first} {k}")).find(|n| !taken(n)).unwrap_or(first) } else { first };
    let item = camcraft_app::fixture_library::LibraryItem { name: name.clone(), note: None, kind: camcraft_app::fixture_library::ItemKind::Setup(Box::new(stack)), fits: None };
    let done = state.fixture_library_path().and_then(|p| camcraft_app::fixture_library::add_item(&p, item, false).map_err(|e| e.to_string()));
    if done.is_ok() {
        super::star_added(state, std::slice::from_ref(&name));
        state.workholding.page = Page::Library;
        state.workholding.browse.show_all();
    }
    let said = done.map(|()| format!("Saved {name}"));
    super::actions::finish(state, said.clone(), Some(&name));
    said
}

/// The same save from the Workholding group of the Setup page: the window
/// stays closed, and the status line says where the set-up went.
fn save_from_page(state: &mut State, setup: Option<&str>) {
    super::refresh(state);
    *state.status = match save_setup(state, setup) {
        Ok(said) => format!("{said} in the Workholding library"),
        Err(why) => format!("Set-up not saved: {why}"),
    };
}

/// "Save set-up…" in the button row of the Setup page's Workholding group
/// (workholding DESIGN 6); greyed with its reason while there is no stack.
pub(crate) fn save_button(ui: &mut Ui, state: &mut State, setup: Option<&str>) {
    let why = camcraft_app::fixture_library::capture(&state.world, setup).err();
    let r = button_enabled(ui, why.is_none(), SAVE).on_hover_text(SAVE_HELP);
    let r = match &why {
        Some(w) => r.on_disabled_hover_text(w.as_str()),
        None => r,
    };
    if r.clicked() {
        save_from_page(state, setup);
    }
}
