//! Workholding library slice 42b: the Library page of the Workholding
//! window on the shared scaffold: search and sources, Refresh, the entries
//! in a kit table grouped by kind (Set-ups, Vises, Pallets and plates,
//! Accessories, Own shapes), the count line and the detail card (or the
//! editor). A double click is the primary, "Add to <setup>".
//! Provenance: our own page over the shared library scaffold (flow v2 2.1,
//! workholding DESIGN 3); no HSMWorks material involved.

use egui::{Rect, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Column, StatusTone, catalog_footer, icon_label_button, scope, status_line};

use camcraft_app::fixture;

use super::rows::{self, FIT, GROUPS, JAW, NAME, OPENS, SOURCES, STAR, STATE, View};
use super::{add, detail, editor};
use crate::egui_app::library_view::list::{self, ListGroup, Marks};
use crate::egui_app::library_view::{self, Head};
use crate::state::State;

/// The search box's hint, and its accessible name.
pub(crate) const SEARCH: &str = "Search workholding";
const HOST: &str = "workholding";

/// The keys of the fixtures that the document holds (`rows::Entry::key`).
fn used(state: &State) -> Vec<String> {
    let w = &state.world;
    let mut keys: Vec<String> = Vec::new();
    for setup in std::iter::once(None).chain(camcraft_app::setup::names(w).into_iter().map(Some)) {
        for (name, e) in fixture::tagged(w, setup.as_deref()) {
            let key = rows::fixture_key(&name, fixture::def_of(w, &e).as_ref());
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    keys
}

/// Slice 42d: the stock box of the window's setup, if it has a stock.
pub(super) fn stock_of(state: &State) -> Option<camcraft_app::geometry::Aabb> {
    let setup = state.workholding.window.as_deref()?;
    crate::egui_app::issues_card::seat_rows::box_of(state, (!setup.is_empty()).then_some(setup))
}

/// The check "Fits the stock 130 × 180" at the right of the header, or
/// "No stock yet" (slice 42d). Drawn right to left.
fn fits_check(ui: &mut Ui, state: &mut State) {
    let Some(b) = stock_of(state) else {
        solidcraft_ui_kit::text(ui, "No stock yet", solidcraft_ui_kit::Text::Inline);
        return;
    };
    let u = state.units();
    // The stock's sides as the Stock page shows them (rounded to 0.01 mm).
    let shown = |v: f64| crate::egui_app::stock_info::shown_len(v, u);
    let words = format!("Fits the stock {} × {}", shown(b.max.x - b.min.x), shown(b.max.y - b.min.y));
    solidcraft_ui_kit::checkbox(ui, &words, &mut state.workholding.fits)
        .on_hover_text("Show only the vises that open to the stock, as it stands or with the part turned 90°");
}

/// The view for the catalogue and what the user browses by now.
pub(crate) fn view(state: &mut State) -> std::sync::Arc<View> {
    let Some(list) = state.workholding.list.clone() else { return Default::default() };
    let stars = state.session_prefs.library.favorite_fixtures.clone();
    let stock = stock_of(state).map(|b| [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z]);
    let fits = state.workholding.fits && stock.is_some();
    let inputs = rows::Inputs { used: used(state), unit: state.units(), stars, stock, fits };
    let p = &mut state.workholding;
    p.rows.view(&list, inputs, &p.browse)
}

/// Draw the page in the room that `ui` has left.
pub(crate) fn page(ui: &mut Ui, state: &mut State, setup: &str) {
    let _s = crate::frame_cost::span("ui/workholding.library");
    crate::egui_app::icons::ensure_kit_icons();
    let mut refresh = false;
    let mut browse = std::mem::take(&mut state.workholding.browse);
    scope(ui, |ui| {
        library_view::header(ui, HOST, SEARCH, &SOURCES, &mut browse, |ui| {
            refresh = icon_label_button(ui, "Refresh", "refresh", true, false).on_hover_text("Read the library file again").clicked();
            fits_check(ui, state);
        });
        if let Some(words) = &state.workholding.left_out {
            status_line(ui, words, StatusTone::Warning);
        }
        if let Some(why) = &state.workholding.read_error {
            crate::egui_app::unread_file::line(ui, "My fixtures", state.fixture_library_path().ok().as_deref(), why);
        } else if let Some(note) = &state.workholding.note {
            status_line(ui, note, StatusTone::Dim);
        }
    });
    state.workholding.browse = browse;
    let top = ui.cursor().top() + Tokens::get().space_4;
    let room = ui.available_rect_before_wrap();
    let parts = library_view::split(ui, Rect::from_min_max(pos2(room.left(), top), pos2(room.right(), room.bottom().max(top))));
    let view = view(state);
    drop_hidden(state, &view);
    library_view::place(ui, "workholding-list", parts.list, |ui| scope(ui, |ui| list(ui, state, setup, &view, &parts)));
    library_view::place(ui, "workholding-count", parts.count, |ui| scope(ui, |ui| catalog_footer(ui, &view.count)));
    if state.workholding.editor.is_some() {
        library_view::place(ui, "workholding-editor", parts.detail, |ui| scope(ui, |ui| editor::draw(ui, state)));
    } else {
        library_view::place(ui, "workholding-detail", parts.detail, |ui| scope(ui, |ui| card(ui, state, setup)));
    }
    if refresh {
        super::reread(state, None);
    }
}

/// A selection that no row shows is dropped, so no hidden entry stays the
/// target of Add, Duplicate or Edit.
fn drop_hidden(state: &mut State, view: &View) {
    let p = &mut state.workholding;
    if let Some(i) = p.selected
        && !view.row(i).is_some_and(|(slot, _)| p.browse.is_open(slot, 1))
    {
        p.selected = None;
    }
}

fn list(ui: &mut Ui, state: &mut State, setup: &str, view: &View, parts: &library_view::Split) {
    let head = |number: usize, label: &'static str, column: Column<'static>| Head { number, label, column };
    let name = head(NAME, "Name", Column::new("Name", 1.5).flex().min_content_width(150.0));
    let status = head(STATE, "State", Column::new("State", 0.0).min_content_width(78.0));
    let star = head(STAR, "Fav", Column::new("Fav", 0.0).min_content_width(40.0));
    let heads = if parts.wide {
        let jaw = head(JAW, "Jaw", Column::new("Jaw", 0.0).min_content_width(64.0));
        let opens = head(OPENS, "Opens", Column::new("Opens", 0.0).min_content_width(64.0));
        let fit = head(FIT, "Fit", Column::new("Fit", 1.0).flex().min_content_width(90.0));
        vec![star, name, jaw, opens, fit, status]
    } else {
        vec![star, name, status]
    };
    let shown: &[usize] = if parts.wide { &[STAR, NAME, JAW, OPENS, FIT, STATE] } else { &[STAR, NAME, STATE] };
    let p = &mut state.workholding;
    let (selected, reveal) = (p.selected, p.reveal.take());
    let mut order = p.browse.order;
    let browse = &mut p.browse;
    let mut hit = list::Hit::default();
    let empty = (!view.groups.is_empty(), "No item matches.", view.more);
    let marks = Marks { star: STAR, name: NAME, state: STATE };
    let lift = library_view::table_or_more(ui, (HOST, parts.list), heads, &mut order, empty, |ui, table| {
        let groups = view.groups.iter().map(|g| ListGroup { slot: g.slot, label: GROUPS.get(g.slot).copied().unwrap_or(""), rows: g.rows.as_slice() });
        hit = list::rows(ui, table, groups, (browse, rows::VISES), (shown, marks), (selected, reveal));
    });
    state.workholding.browse.order = order;
    if lift {
        state.workholding.fits = false;
    }
    if let Some(id) = hit.star.take() {
        toggle(state, &id);
    }
    let p = &mut state.workholding;
    if let Some(i) = hit.chose.or(hit.assign) {
        p.selected = Some(i);
        p.note = None;
    }
    if hit.assign.is_some() && add::add(state, setup) {
        state.workholding.window = None;
    }
}

/// Star or unstar item `id` (slice 42c): a line of the preferences, not a
/// command.
pub(super) fn toggle(state: &mut State, id: &str) {
    state.session_prefs.library.toggle_fixture(id);
    state.persist_prefs();
}

/// The detail card of the selected entry, with its star button.
fn card(ui: &mut Ui, state: &mut State, setup: &str) {
    let id = add::selected(state).map(rows::Entry::id);
    let star = id.as_ref().map(|id| state.session_prefs.library.fixture_is_favorite(id));
    if library_view::card::detail(ui, "workholding-detail", star, |ui| detail::draw(ui, state, setup)) && let Some(id) = id {
        toggle(state, &id);
    }
}
