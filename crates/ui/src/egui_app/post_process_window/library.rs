//! #6571, flow v2 slice 33: the Library page of the Post process window on
//! the shared library scaffold: search and sources, the posts in a kit table
//! grouped by the machine kind that they serve, and the selected post's
//! detail card. Every document change is a command that the old picker
//! queued: "Use for <setup>", a double click and Enter queue
//! `SelectPostNamed` (a shipped post) or `SelectPostFile` (a file) and close
//! the window. The star is a mark in the user's preferences: no command.
//! The list shows the posts that match the mounted machine; "Show all posts"
//! under it shows the others, which stay usable (#6077, `post_pick`).
//! Provenance: our own page over the SolidCraft kit's public controls; no
//! HSMWorks material involved.

use std::path::PathBuf;

use egui::{Align, Rect, Ui};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Column, StatusTone, Text, catalog_footer, icon_label_button, scope, status_line, text};

use camcraft_app::post_library::{PostEntry, PostSource};
use camcraft_app::{machine, posting, setup};

use super::detail;
use super::rows::{self, GROUPS, NAME, Row, SOURCES, STAR, STATE, UNITS, USED, View, WRITES};
use crate::egui_app::layout::{checkbox, kit_menu};
use crate::egui_app::library_view::list::{self, Hit, ListGroup, Marks};
use crate::egui_app::library_view::{self, Head};
use crate::egui_app::post_pick::{Mismatch, SHOW_ALL_LABEL};
use crate::shortcut_keys::chord;
use crate::state::{CommandKind, State};

/// The search box's hint, and its accessible name.
pub(crate) const SEARCH: &str = "Search posts";
/// The accessible name of the list of setups.
pub(crate) const USE_FOR: &str = "Use for";
/// The primary action's hover words with no post picked.
pub(crate) const PICK_FIRST: &str = "Select a post first";
/// The primary action's label with no setup.
const USE_FOR_SETUP: &str = "Use for this setup";

/// What the primary action says, and why it cannot run, if it cannot.
#[derive(Default)]
pub(crate) struct Gate {
    pub label: String,
    pub why: Option<String>,
}

impl Gate {
    pub(crate) fn hint(&self) -> String {
        match &self.why {
            Some(why) => why.clone(),
            None => format!("Make this the setup's post ({} undoes it)", chord("Z")),
        }
    }
}

/// The id of the post that the active setup posts with now.
fn current_id(state: &State) -> Option<String> {
    rows::id_of(&posting::post_of(&state.world))
}

/// Why `e` cannot be made the setup's post, in words that name the cause.
fn blocked(e: &PostEntry, row: &Row, state: &State) -> Option<String> {
    if row.missing {
        return Some("The file of this post is not in the post folder".to_owned());
    }
    if e.problem.is_some() {
        return Some("This post refused to load".to_owned());
    }
    let uses = current_id(state).as_deref() == Some(e.id.as_str());
    uses.then(|| format!("{} uses this post", setup::active(&state.world).as_deref().unwrap_or("The setup")))
}

/// Why `e` does not match the mounted machine, in words. It does not shut the
/// action (#6077: every post is in reach); the post gate judges the program.
fn mismatch(e: &PostEntry, row: &Row, state: &State) -> Option<String> {
    if let Some(why) = row.why {
        return Some(why.words());
    }
    let kind = machine::kind_of(&state.world);
    (e.serves_kind(kind, posting::post_serves) == Some(false)).then(|| Mismatch::Kind(kind).words())
}

/// The row of the selected post in `view`, with its entry.
fn picked<'a>(state: &'a State, view: &'a View) -> Option<(&'a PostEntry, &'a Row)> {
    let e = state.post_pane.selected_entry()?;
    view.row(&e.id).map(|(_, r)| (e, r))
}

/// The primary action now.
pub(crate) fn gate(state: &mut State) -> Gate {
    let label = setup::active(&state.world).map_or_else(|| USE_FOR_SETUP.to_owned(), |s| format!("{USE_FOR} {s}"));
    let view = rows::view(state);
    let why = match picked(state, &view) {
        Some((e, row)) => blocked(e, row, state),
        None => Some(PICK_FIRST.to_owned()),
    };
    Gate { label, why }
}

/// The command that makes `e` the setup's post: the one that the picker queued.
fn command(e: &PostEntry) -> CommandKind {
    match &e.source {
        PostSource::Builtin => CommandKind::SelectPostNamed(e.id.clone()),
        PostSource::File(p) => CommandKind::SelectPostFile(p.clone()),
        PostSource::Session => CommandKind::SelectPostFile(PathBuf::from(&e.id)),
    }
}

/// The primary action: the post that is selected now, judged now. Returns
/// whether its command was queued; the window closes then.
pub(crate) fn assign(state: &mut State) -> bool {
    let view = rows::view(state);
    let pick = picked(state, &view).filter(|(e, row)| blocked(e, row, state).is_none()).map(|(e, _)| command(e));
    let Some(cmd) = pick else { return false };
    state.pending.push_back(cmd);
    true
}

/// The page comes to the front: the list is read, its source starts on the
/// starred posts, and the setup's post is the selection when there is none.
pub(crate) fn show(state: &mut State) {
    state.post_pane.browse.source = rows::start_source(state);
    state.post_pane.note = None;
    if state.post_pane.selected.is_none() {
        state.post_pane.selected = current_id(state);
    }
    state.post_pane.reveal = state.post_pane.selected.clone();
    if let Some(id) = state.post_pane.selected.clone() {
        open_group_of(state, &id);
    }
}

/// Open the group that holds post `id`, so its row shows.
pub(super) fn open_group_of(state: &mut State, id: &str) {
    let view = rows::view(state);
    if let Some((slot, _)) = view.row(id) {
        state.post_pane.browse.set_open(slot, true);
        if slot == rows::OTHERS {
            // The post does not match the machine: show the ones that do, too.
            view.groups.iter().for_each(|g| state.post_pane.browse.set_open(g.slot, true));
        }
    }
}

/// Draw the page in the room that `ui` has left. `host` salts its ids.
pub(crate) fn page(ui: &mut Ui, state: &mut State, host: &str) {
    let _s = crate::frame_cost::span("ui/posts.library");
    crate::egui_app::icons::ensure_kit_icons();
    let mut refresh = false;
    let mut browse = std::mem::take(&mut state.post_pane.browse);
    scope(ui, |ui| {
        library_view::header(ui, host, SEARCH, &SOURCES, &mut browse, |ui| refresh = setup_and_refresh(ui, state, host));
        if let Some(name) = other_setup(state) {
            crate::egui_app::setup_pages::not_active_warning(ui, &name);
        }
        if let Some(note) = &state.post_pane.note {
            status_line(ui, note, StatusTone::Dim);
        }
    });
    state.post_pane.browse = browse;
    let top = ui.cursor().top() + Tokens::get().space_4;
    let room = ui.available_rect_before_wrap();
    let parts = library_view::split(ui, Rect::from_min_max(egui::pos2(room.left(), top), room.max.max(egui::pos2(room.left(), top))));
    let view = rows::view(state);
    drop_hidden(state, &view);
    library_view::place(ui, "posts-list", parts.list, |ui| scope(ui, |ui| list(ui, state, host, &view, &parts)));
    library_view::place(ui, "posts-count", parts.count, |ui| scope(ui, |ui| count(ui, state, &view.count)));
    library_view::place(ui, "posts-detail", parts.detail, |ui| scope(ui, |ui| card(ui, state, &view)));
    if refresh {
        // #2380: read the shipped folders again, then the list.
        state.post_pane.reread();
        state.post_pane.note = None;
    }
}

/// The setup that the window names when it is not the active one.
fn other_setup(state: &State) -> Option<String> {
    let name = state.post_window.as_deref().filter(|n| !n.is_empty())?;
    (setup::active(&state.world).as_deref() != Some(name)).then(|| name.to_owned())
}

/// A selection that no row shows is dropped, so no hidden post stays the
/// target of "Use for".
fn drop_hidden(state: &mut State, view: &View) {
    let p = &mut state.post_pane;
    if let Some(id) = p.selected.as_deref()
        && !view.row(id).is_some_and(|(slot, _)| p.browse.is_open(slot, view.first))
    {
        p.selected = None;
    }
}

/// Refresh, and the setup that "Use for" writes: the active one. Drawn right
/// to left. Returns whether Refresh was clicked.
fn setup_and_refresh(ui: &mut Ui, state: &mut State, host: &str) -> bool {
    let clicked = icon_label_button(ui, "Refresh", "refresh", true, false).on_hover_text("Read the post folders again").clicked();
    if let Some(active) = setup::active(&state.world) {
        let mut pick = None;
        let r = kit_menu(ui, (host, "use-for"), &active, 150.0, |ui| {
            for name in setup::names(&state.world) {
                if ui.selectable_label(name == active, &name).clicked() && name != active {
                    pick = Some(name);
                }
            }
        });
        crate::egui_app::fields::named(r, USE_FOR);
        text(ui, USE_FOR, Text::Inline);
        if let Some(name) = pick {
            if state.post_window.is_some() {
                state.post_window = Some(name.clone());
            }
            state.pending.push_back(CommandKind::ActivateSetup(Some(name)));
        }
    }
    clicked
}

/// The line under the list: how many posts it shows and what the machine
/// filter hides, and "Show all posts", which lifts it.
fn count(ui: &mut Ui, state: &mut State, words: &str) {
    let room = catalog_footer(ui, words).rect;
    library_view::place(ui, "posts-show-all", room, |ui| {
        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
            let r = checkbox(ui, &mut state.post_pane.show_all, SHOW_ALL_LABEL)
                .on_hover_text("Show every post even when it does not match the mounted machine");
            if r.changed() && state.post_pane.show_all {
                state.post_pane.browse.set_open(rows::OTHERS, true);
            }
        });
    });
}

fn list(ui: &mut Ui, state: &mut State, host: &str, view: &View, parts: &library_view::Split) {
    let head = |number: usize, label: &'static str, column: Column<'static>| Head { number, label, column };
    let star = head(STAR, "Fav", Column::new("Fav", 0.0).min_content_width(40.0));
    let name = head(NAME, "Name", Column::new("Name", 1.5).flex().min_content_width(170.0));
    let status = head(STATE, "State", Column::new("State", 0.0).min_content_width(78.0));
    let heads = if parts.wide {
        vec![
            star,
            name,
            head(WRITES, "Writes", Column::new("Writes", 0.0).min_content_width(76.0)),
            head(UNITS, "Units", Column::new("Units", 0.0).min_content_width(62.0)),
            head(USED, "Used by", Column::new("Used by", 0.0).min_content_width(76.0)),
            status,
        ]
    } else {
        vec![star, name, status]
    };
    let shown: &[usize] = if parts.wide { &[STAR, NAME, WRITES, UNITS, USED, STATE] } else { &[STAR, NAME, STATE] };
    let index = |id: Option<&str>| id.and_then(|id| view.row(id)).map(|(_, r)| r.index);
    let p = &mut state.post_pane;
    let (selected, reveal) = (index(p.selected.as_deref()), index(p.reveal.take().as_deref()));
    let mut order = p.browse.order;
    let browse = &mut p.browse;
    let mut hit = Hit::default();
    let empty = (!view.groups.is_empty(), "No post matches.", view.more);
    let marks = Marks { star: STAR, name: NAME, state: STATE };
    let lift = library_view::table_or_more(ui, (host, parts.list), heads, &mut order, empty, |ui, table| {
        let groups = view.groups.iter().map(|g| ListGroup { slot: g.slot, label: GROUPS.get(g.slot).copied().unwrap_or(""), rows: g.rows.as_slice() });
        hit = list::rows(ui, table, groups, (browse, view.first), (shown, marks), (selected, reveal));
    });
    p.browse.order = order;
    if lift {
        p.show_all = true;
        p.browse.set_open(rows::OTHERS, true);
    }
    if let Some(id) = hit.star.take() {
        toggle(state, &id);
    }
    if let Some(id) = hit.chose.or(hit.assign).and_then(|i| view.id_at(i)) {
        let p = &mut state.post_pane;
        p.selected = Some(id.to_owned());
        p.note = None;
        if let Some((slot, _)) = view.row(id) {
            p.browse.set_open(slot, true);
        }
    }
    if hit.assign.is_some() && assign(state) {
        state.post_window = None;
    }
}

/// Star or unstar post `id` and write the preferences.
fn toggle(state: &mut State, id: &str) {
    state.session_prefs.library.toggle_post(id);
    state.persist_prefs();
}

/// The detail card: the selected post, read after the list took its click.
fn card(ui: &mut Ui, state: &mut State, view: &View) {
    let id = picked(state, view).map(|(e, _)| e.id.clone());
    let star = id.as_ref().map(|id| state.session_prefs.library.post_is_favorite(id));
    let clicked = library_view::card::detail(ui, "posts-detail", star, |ui| match picked(state, view) {
        Some((e, row)) => detail::draw(ui, e, row, mismatch(e, row, state).as_deref()),
        None => {
            text(ui, detail::NOTHING, Text::Note("posts-nothing"));
        }
    });
    if clicked && let Some(id) = id {
        toggle(state, &id);
    }
}
