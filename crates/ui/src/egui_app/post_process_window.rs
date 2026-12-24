//! #6571: the post of a setup. It is two pages of the Post window: "Post
//! process" (`post_dialog_tabs::process`, flow slice 27b: the own / document
//! choice, the post in use, the output and program options, the post's own
//! options) and "Library" (flow v2 slice 33: the posts on the library
//! scaffold, `library`). The Library needs the size of a library window, so
//! it stands in the Post window's place while it is open; its page switch
//! and "Use for" bring the Post window back. `State::post_window` names the
//! setup that both pages edit. Every change is the command that the
//! Properties page queued before; the window itself is view state, never
//! saved, never undoable. The Browser's Post node, the Browser's View menu
//! and the Issues card open it through `actions::target` /
//! `open_post_window`; "Change..." of the setup's post opens the Library.
//! Provenance: our own window over the shared library frame (flow v2 2.1);
//! no HSMWorks material involved.

use egui::{Id, Rect, Ui, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::Action;

use super::library_view::frame::{self, Frame};
use super::library_view::place;
use super::machines_window::{PAGES, Page};
use super::post_dialog::{PostDialogState, PostDialogTab};
use super::post_dialog_tabs::process;
use crate::state::{SetupPage, State, UiTarget};

pub(crate) mod actions;
mod detail;
pub(crate) mod library;
pub(crate) mod pane;
pub(crate) mod rows;

/// The title of the pair of pages.
pub(crate) const TITLE: &str = process::PAGE;
/// What the window's ids are salted with.
const HOST: &str = "post-window";

impl State {
    /// Open the Post window at its Post process page for setup `name` (`""`:
    /// the implicit context). A second call retargets the open window.
    pub(crate) fn open_post_window(&mut self, name: &str) {
        self.post_window = Some(name.to_owned());
        self.post_pane.page = Page::Setup;
        let mut dlg = match self.post_dialog.take() {
            Some(d) => d,
            None => {
                self.post_jobs.hold.forget();
                PostDialogState::open(self)
            }
        };
        dlg.tab = PostDialogTab::Process;
        self.post_dialog = Some(dlg);
    }

    /// Open the Library page for setup `name`, with the cursor in the search
    /// box ("Change..." of the setup's post). An open Post window waits
    /// behind it and keeps its draft.
    pub(crate) fn open_post_library(&mut self, name: &str) {
        self.post_window = Some(name.to_owned());
        self.post_pane.page = Page::Library;
        // The library opens on the post in use, not on an older
        // pick or search.
        self.post_pane.selected = None;
        self.post_pane.browse.show_all();
        library::show(self);
        self.post_pane.browse.focus = true;
    }

    /// The Library page is open: the Post window is not drawn under it.
    pub(crate) fn post_library_open(&self) -> bool {
        self.post_window.is_some() && self.post_pane.page == Page::Library
    }

    /// The door of `actions::target`: a setup's Post node opens the window
    /// for that setup (and nothing else changes). `false` for each other target.
    pub(crate) fn post_node_opens_window(&mut self, t: &UiTarget) -> bool {
        let UiTarget::SetupNode(name, SetupPage::Post) = t else { return false };
        self.open_post_window(name);
        true
    }
}

fn window_id() -> Id {
    Id::unique(HOST)
}

/// Draw the Library page when it is open. The title row's close, the
/// footer's Close, or Escape while it is the top window, leaves it; nothing is
/// queued then. The footer holds the item actions, and "Use for" queues the
/// post and leaves the page (flow v2 slice 33).
pub(crate) fn window(ctx: &egui::Context, state: &mut State) {
    if !state.post_library_open() {
        // The setup lives only while the Post window is open: a closed
        // window (Post, Cancel, Escape, a new document) forgets it.
        if state.post_dialog.is_none() {
            state.post_window = None;
        }
        return;
    }
    let setup = state.post_window.clone().unwrap_or_default();
    let title = if setup.is_empty() { TITLE.to_owned() } else { format!("{TITLE} - {setup}") };
    let queued = state.pending.len();
    let gate = library::gate(state);
    let frame = Frame { id: window_id(), icon: "settings", title: &title, primary: &gate.label, ready: gate.why.is_none(), close: "Close", third: None, large: false };
    let (closed, action) = frame::window(
        ctx,
        &frame,
        state,
        |ui, s, height| body(ui, s, &setup, height),
        |ui, s| {
            super::kit_window::primary_hint(ui, || gate.hint());
            actions::item_actions(ui, s, HOST);
            super::library_view::item_menu::reason(ui, gate.why.as_deref());
        },
    );
    actions::confirms(ctx, state);
    let used = action == Action::Ok && library::assign(state);
    if state.pending.len() > queued {
        process::expect_change(state);
    }
    if closed || action == Action::Cancel || used {
        leave(state);
    }
}

/// Leave the Library page: back to the Post window when it waits behind it.
fn leave(state: &mut State) {
    state.post_pane.page = Page::Setup;
    if state.post_dialog.is_none() {
        state.post_window = None;
    }
}

/// The page switch, then the Library page, in a block `height` tall.
fn body(ui: &mut Ui, state: &mut State, setup: &str, height: f32) {
    let t = Tokens::get();
    let mut page = Page::Library as usize;
    let (changed, under) = frame::pages(ui, ("post-pages", "post_page"), &PAGES, &mut page, height);
    if changed && page == 0 {
        state.open_post_window(setup);
        return;
    }
    let below = Rect::from_min_max(pos2(under.left(), under.top() + t.space_12), under.max);
    place(ui, "post-library", below, |ui| library::page(ui, state, HOST));
}
