//! Workholding library slice 42b: the Workholding window. The library
//! scaffold of flow v2 slice 31 (`library_view`) with two pages: "This
//! setup" lists the workholding that the setup holds; "Library" lists the
//! shipped vises, plates and accessories and the user's own fixtures, with
//! the detail card and the five item actions. "Add to <setup>" queues the
//! command the old dialogs queue (`InsertBuiltinVise`, `InsertFixturePlate`,
//! `InsertAccessory`, `InsertFixtureFromLibrary`): one undo step. The window
//! itself is view state, never saved, never undoable; library file edits
//! (Duplicate, Remove, the editor's Save) are file edits, as before.
//! Provenance: our own window over the shared library frame (flow v2 2.1,
//! workholding DESIGN 3); no HSMWorks material involved.

use std::sync::Arc;

use egui::{Id, Rect, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::Action;

use super::library_view::frame::{self, Frame};
use super::library_view::{Browse, place};
use crate::state::State;

pub(crate) mod actions;
pub(crate) mod add;
mod detail;
pub(crate) mod editor;
pub(crate) mod library;
pub(crate) mod rows;
pub(crate) mod setup_page;
pub(crate) mod system;
mod top_view;

/// The window's pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The workholding of the window's setup.
    Setup,
    /// The library.
    #[default]
    Library,
}

/// The pages' names, in the order of [`Page`].
pub(crate) const PAGES: [&str; 2] = ["This setup", "Library"];
/// The window's title.
pub(crate) const TITLE: &str = "Workholding";
/// What the window's ids are salted with.
const HOST: &str = "workholding-window";

/// The window's view state (never saved, never a command).
#[derive(Debug, Default)]
pub struct Pane {
    /// `Some(setup)` while the window is open (`""`: the implicit setup).
    pub window: Option<String>,
    pub page: Page,
    /// The catalogue as last read; `None`: read it on the next draw.
    pub list: Option<Arc<Vec<rows::Entry>>>,
    /// Why the library file did not read, if it did not (the shipped
    /// entries still show).
    pub read_error: Option<String>,
    /// The entries of the file that this version cannot read, in one line.
    pub left_out: Option<String>,
    /// The selected row, an index into `list`.
    pub selected: Option<usize>,
    /// The row that the next frame scrolls into view.
    pub reveal: Option<usize>,
    pub browse: Browse,
    pub rows: rows::Cache,
    /// The last file edit's outcome, in words.
    pub note: Option<String>,
    /// The entry open in the editor (in the detail card's place).
    pub editor: Option<editor::Draft>,
    /// The entry that the Remove question asks about.
    pub remove: Option<Arc<rows::Entry>>,
    /// The next read of the catalogue picks the starting source (42c).
    pub start: bool,
    /// Slice 42d: the check "Fits the stock" is on.
    pub fits: bool,
    /// The "This setup" page's selected item and its table's view state.
    pub setup_selected: Option<usize>,
    pub setup_browse: Browse,
}

impl State {
    /// Open the Workholding window for setup `name`: on "This setup" when the
    /// setup holds workholding, else on "Library". A second call retargets
    /// the open window and keeps its page.
    pub(crate) fn open_workholding_window(&mut self, name: String) {
        if self.workholding.window.is_none() {
            let declared = (!name.is_empty()).then_some(name.as_str());
            let holds = !camcraft_app::fixture::tagged(&self.world, declared).is_empty();
            self.workholding.page = if holds { Page::Setup } else { Page::Library };
            self.workholding.list = None;
            self.workholding.start = true;
            // Slice 42d: "Fits the stock" is on when the setup has a stock.
            self.workholding.fits = camcraft_app::vise_fit::has_stock(&self.world, declared);
        }
        self.workholding.window = Some(name);
    }

    /// The same window on its Library page: "From the library…" of the Setup
    /// page, also on a setup that holds workholding.
    pub(crate) fn open_workholding_library(&mut self, name: String) {
        self.open_workholding_window(name);
        self.workholding.page = Page::Library;
    }
}

/// Read the catalogue when it is not read yet: the shipped entries, then
/// the library file. A file that does not read leaves its reason.
pub(crate) fn refresh(state: &mut State) {
    if state.workholding.list.is_some() {
        return;
    }
    let read = state.fixture_library_path().and_then(|p| camcraft_app::fixture_library::load_library(&p).map_err(|e| e.to_string()));
    let (lib, error) = match read {
        Ok(lib) => (lib, None),
        Err(why) => (Default::default(), Some(why)),
    };
    let left_out = lib.left_out();
    let list = rows::catalogue(lib);
    let p = &mut state.workholding;
    if std::mem::take(&mut p.start) {
        // Slice 42c: the window starts on Favourites when a star exists.
        p.browse.source = rows::start_source(&list, &state.session_prefs.library.favorite_fixtures);
    }
    p.read_error = error;
    p.left_out = left_out;
    p.list = Some(Arc::new(list));
}

/// Slice 42c: star each of the user's items `names` (an item the user adds
/// is starred, as a machine file is).
pub(crate) fn star_added(state: &mut State, names: &[String]) {
    let mut changed = false;
    for n in names {
        changed |= state.session_prefs.library.star_fixture(&format!("mine:{n}"));
    }
    if changed {
        state.persist_prefs();
    }
}

/// Read the catalogue again (after a file edit) and select the entry named
/// `select`, if it is listed.
pub(crate) fn reread(state: &mut State, select: Option<&str>) {
    state.workholding.list = None;
    refresh(state);
    let p = &mut state.workholding;
    p.selected = select.and_then(|n| p.list.as_ref()?.iter().position(|e| !e.shipped && e.name == n));
    p.reveal = p.selected;
    // Its group opens, so the row shows (a closed group would drop it).
    if let Some(slot) = p.selected.and_then(|i| p.list.as_ref()?.get(i)).map(rows::Entry::slot) {
        p.browse.set_open(slot, true);
    }
}

fn window_id() -> Id {
    Id::unique(HOST)
}

/// Draw the window when it is open. Close, the title row's close or Escape
/// (while it is the top window) close it; the primary adds the selected
/// entry to the setup and closes it.
pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    let Some(setup) = state.workholding.window.clone() else { return };
    refresh(state);
    let title = if setup.is_empty() { TITLE.to_owned() } else { format!("{TITLE} - {setup}") };
    let on_library = state.workholding.page == Page::Library;
    let gate = add::gate(state, &setup);
    let frame = Frame { id: window_id(), icon: "folder", title: &title, primary: &gate.label, ready: on_library && gate.why.is_none(), close: "Close", third: None, large: false };
    let (closed, action) = frame::window(
        ctx,
        &frame,
        state,
        |ui, s, height| body(ui, s, &setup, height),
        |ui, s| {
            if on_library {
                super::kit_window::primary_hint(ui, || gate.hint());
                actions::item_actions(ui, s, &setup);
            } else {
                setup_page::actions(ui, s, &setup);
            }
        },
    );
    actions::confirms(ctx, state);
    let added = action == Action::Ok && on_library && add::add(state, &setup);
    if closed || action == Action::Cancel || added {
        state.workholding.window = None;
    }
}

/// The page switch, then the page, in a block `height` tall.
fn body(ui: &mut Ui, state: &mut State, setup: &str, height: f32) {
    let t = Tokens::get();
    let mut page = state.workholding.page as usize;
    let (changed, under) = frame::pages(ui, ("workholding-pages", "workholding_page"), &PAGES, &mut page, height);
    if changed {
        state.workholding.page = if page == 0 { Page::Setup } else { Page::Library };
    }
    let below = Rect::from_min_max(pos2(under.left(), under.top() + t.space_12), under.max);
    match state.workholding.page {
        Page::Library => place(ui, "workholding-library", below, |ui| library::page(ui, state, setup)),
        Page::Setup => place(ui, "workholding-setup", below, |ui| setup_page::draw(ui, state, setup)),
    }
}
