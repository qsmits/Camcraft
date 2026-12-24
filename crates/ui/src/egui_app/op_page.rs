//! The operation page's frame (reorganised on the user's 2026-11-06
//! review: "interface is hard to read, badly organised"): a compact
//! label | control header for Tool, Source and Setup; ONE coloured status
//! banner that expands to the warning list on click; the section tab bar;
//! the open tab's content in its own scroll; and a fixed action bar at
//! the bottom, outside the scroll - Generate primary, Apply, Clear
//! toolpath and Close secondary, Delete operation apart and marked destructive.
//! Every change still rides `state.pending` / the command methods; tab
//! and banner state are view state, never commands.
//!
//! Provenance: our own port of the M-c operation page (no vendor
//! material, strings or layouts consulted).

use std::sync::Arc;
use super::issues_card::checks_cache::Key;
use egui::{RichText, ScrollArea, Ui};

use camcraft_app::model;
use camcraft_app::schema::Operation;
use crate::operation_state::{OperationState, Word};

use crate::operations::{fold_warnings_located, unresolved_note};
use crate::start_exit_pick::{self, StartExitAct, act_id, armed_id};
use crate::state::{CommandKind, State};

use super::colorvision::text_inks;
mod actions;
#[cfg(test)]
mod details_tests;
pub(super) mod advanced; // ops proposal 3.1
mod drill_card; // the card grammar
#[cfg(test)]
pub(super) use drill_card::SHOW_VC;
mod band;
mod bodies;
pub(super) mod groups;
mod header;
#[cfg(test)]
pub(crate) use header::CHOOSE;
pub(super) mod keys;
mod menu;
mod page_fit; mod plan_b;
mod summary;
pub(crate) mod table;
#[cfg(test)]
pub(crate) use band::{Band, band as band_of};
#[cfg(test)]
#[cfg(test)]
pub(crate) use menu::MENU_NAME;
#[cfg(test)]
pub(crate) use plan_b::{GONE, feeds_warn};
#[cfg(test)]
pub(crate) use table::{names_of, summary_of as group_summary};
use super::layout::{button, group, list_row, status_banner_located};
use super::op_tabs::{SEC_FEEDS, SEC_GEO, SEC_LEADS, SEC_MACHINE, SEC_PASSES};
use super::theme::Tokens;

/// The hover text of a refusal line that names its spot (#261 part 2);
/// the structural test finds the link by it.
pub(crate) const REFUSAL_LINK_HINT: &str = "show where the operation was refused in the viewport";

/// The label of the primary verb and of the rename editor's commit, shared
/// by both page forms (the guides name them).
const GENERATE: &str = "Generate";
const APPLY_NAME: &str = "Apply name";

/// Room the action bar (and the line above it) keeps under the scroll on
/// the first frame; then the bar's measured height (`layout::band_reserve`).
const BAR_RESERVE: f32 = 112.0;
/// The key of the action bar's measured height.
const BAND: &str = "op_page";

pub(super) fn operation_page(ui: &mut Ui, state: &mut State, name: &str, pal: &Tokens) {
    let pane = ui.available_rect_before_wrap();
    crate::frame_cost::time("op/sync", || state.sync_ops_ui());
    if camcraft_app::operation::hole_proposal::list(&state.op_ui.params).is_some()
        && crate::frame_cache::hole_marks::read(state).pending
    {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
    }
    super::issues_card::refusal_field::pump(ui.ctx(), state, name); // #6442: a Show field click
    keys::mark(ui.ctx(), state, name);
    crate::frame_cost::time("op/speed", || state.settle_draft_speed());
    draw_page(ui, state, name, pal);
    crate::frame_cost::time("op/speed", || state.settle_draft_speed()); // a speed typed in this frame
    keys::note(ui, state, pane);
}

fn draw_page(ui: &mut Ui, state: &mut State, name: &str, pal: &Tokens) {
    // #7202: this page answers an open field search; a field that never
    // took the focus is named.
    if let Some(field) = super::layout::field_find::on_page(ui.ctx(), name) {
        *state.status = format!("Field search: {field} did not take the focus");
    }
    let target = name.to_owned();
    let saved = details_of(state, &target);
    let live = saved.operation.as_ref();
    let label = model::find_by_name(&state.world, &target)
        .map(|e| model::operation_label(&state.world, &target, &e))
        .unwrap_or_else(|| target.clone());
    let exists = live.is_some();
    // The heights' context is the operation's declared setup, never the
    // active cursor: what the page echoes is what that operation's
    // generate will see.
    let live_setup = live.and_then(|o| o.setup.clone());
    // #5502: the Contour pilot draws the plan-B page (fold groups).
    if crate::op_groups::plan_b(state.op_ui.params.kind()) {
        plan_b::page(ui, state, &target, &label, live, live_setup.as_deref(), pal);
        return;
    }
    // Everything but the action bar scrolls; the scroll's own viewport is
    // also what bounds the page's width (the dock body may scroll
    // sideways), so the bar takes the same width under it.
    let max_h = (ui.available_height() - super::layout::band_reserve(ui, BAND, BAR_RESERVE)).max(80.0);
    let out = ScrollArea::vertical().id_salt("op_page_scroll").max_height(max_h).auto_shrink([false, false]).show(ui, |ui| {
        // egui draws the vertical scrollbar over the viewport's right
        // edge. A control flush right in the control column - the box of
        // a check_row is 18 px - then sits under the bar and the bar
        // takes clicks meant for it. Stop the content short of that zone.
        super::layout::keep_scroll_gutter(ui, 120.0);
        menu::header(ui, state, &target, &label, live, pal);
        if let Some(op) = live {
            list_row(ui, format!("Type: {}", op.params.kind()));
        }
        menu::rename_editor(ui, state, &target);
        crate::frame_cost::time("ui/properties.op.header", || header::header_rows(ui, state, &target, live, exists));
        super::engrave_text::text_group(ui, state, &target, live);
        if exists {
            crate::frame_cost::time("ui/properties.op.status", || status(ui, state, &target));
            needs_review_banner(ui, state, &target);
        }
        ui.separator();
        // The named sections (M1.4's tabs): a kind shows only the sections
        // it has fields for. The open tab is transient pane state
        // (`State::op_tab`), never a command, never saved.
        let kind = state.op_ui.params.kind();
        let tab = super::op_tabs::tab_bar(ui, kind, &mut state.op_tab);
        if start_exit_pick::pick_tab(&state.op_ui.params) != Some(tab) {
            start_exit_pick::disarm(state);
        }
        if tab == SEC_GEO
            && let Some(note) = live.and_then(|op| crate::height_memo::pocket_fit::advice(&state.world, &target, op))
        {
            super::layout::consequence_wide(ui, &note);
        }
        if let Some(role) = state.op_ui.start_exit_pick.filter(|_| start_exit_pick::collecting(state)) {
            list_row(ui, 
                RichText::new(format!("Picking {} - click on the part or stock in the viewport", role.label()))
                    .strong(),
            );
        } else {
            super::geo_page::pick_mode_line(ui, state);
        }
        if tab == SEC_GEO {
            crate::frame_cost::time("ui/properties.op.picks", || super::geo_page::pick_block(ui, state, &target, live_setup.as_deref(), pal));
        }
        // The single-concept tabs ride one titled group; Heights draws
        // one group per height and Lead in / Lead out its own groups.
        let title = match tab {
            SEC_PASSES => Some("Cutting passes"),
            SEC_FEEDS => Some("Feed rates"),
            SEC_MACHINE => Some("Bar feeder"),
            _ => None,
        };
        ui.ctx().data_mut(|d| {
            d.insert_temp(armed_id(), state.op_ui.start_exit_pick);
            d.insert_temp(act_id(), None::<StartExitAct>);
        });
        let fields = crate::frame_cost::span("ui/properties.op.fields");
        match title {
            Some(t) => {
                group(ui, t, None, |ui| super::params_page::params_fields(ui, state, tab));
            }
            None => super::params_page::params_fields(ui, state, tab),
        }
        drop(fields);
        // #3324: a kind that does not take a start or exit pick says so
        // by name, on the tab where the contour's rows sit (else Geometry).
        let picks_tab = if super::op_tabs::has_section(kind, SEC_LEADS) { SEC_LEADS } else { SEC_GEO };
        if tab == picks_tab {
            bodies::pick_groups(ui, state);
        }
        // #4674: the Pick buttons of the Face and the hole groups sit in
        // the groups above, so the act is read after them.
        if let Some(act) = ui.ctx().data(|d| d.get_temp::<Option<StartExitAct>>(act_id())).flatten() {
            match act {
                StartExitAct::Toggle(role) => start_exit_pick::toggle(state, role),
                StartExitAct::ClearIf(role) => {
                    if state.op_ui.start_exit_pick == Some(role) {
                        start_exit_pick::disarm(state);
                    }
                }
            }
            ui.ctx().request_repaint();
        }
        if tab == SEC_FEEDS {
            // M13.2: material, edge, flutes and the suggestion.
            super::feeds_page::cutting_group(ui, state, &target);
        }
        if tab == SEC_GEO {
            // The Boundary group (M11.5): how far the area reaches, under
            // the picks that say where it is.
            crate::frame_cost::time("ui/properties.op.boundary", || super::boundary::boundary_group(ui, state));
        }
        if let Some(note) = crate::frame_cost::time("ui/properties.op.unresolved", || {
            unresolved_note(&state.world, live_setup.as_deref(), Some(&state.op_ui.src()), &state.op_ui.params)
        }) {
            ui.colored_label(text_inks(ui, &state.session_prefs).warn, note);
        }
    });
    ui.set_max_width((out.inner_rect.width() - 12.0).max(120.0));
    let top = ui.cursor().min.y;
    crate::frame_cost::time("ui/properties.op.actions", || actions::actions(ui, state, &target, live));
    super::layout::note_band(ui, BAND, ui.min_rect().bottom() - top + ui.spacing().item_spacing.y);
}

/// Keep the move links with the warning lines they describe. Only the
/// open operation page needs a slot. The busy word and verdict stay live.
#[derive(Default)]
pub(crate) struct Details {
    pub(super) operation: Option<Operation>,
    lines: Arc<Vec<String>>,
    links: Vec<bool>,
    focus: Vec<Option<[f64; 3]>>,
}

pub(crate) type PageDetails = camcraft_app::fixture_view::VersionCache<(Key, String), Details>;

pub(super) fn details_of(state: &State, target: &str) -> Arc<Details> {
    state.checks_cache.page_details.get_or((Key::of(state), target.to_owned()), || {
        let _span = crate::frame_cost::span("op/details.build");
        let Some(e) = model::find_by_name(&state.world, target) else { return Details::default() };
        let warnings = camcraft_app::operation::first_traverse_entity_warnings_cached(&state.world, &e);
        let groups = fold_warnings_located(&warnings);
        let focus = model::with_toolpath(&state.world, &e, |tp| crate::path_lines::group_focus(tp, &groups)).unwrap_or_default();
        let mut lines: Vec<_> = groups.into_iter().map(|(line, _)| line).collect();
        lines.extend(crate::path_notes::page_lines(&state.world, &e));
        lines.extend(state.struck_lines(target));
        let links = focus.iter().map(Option::is_some).collect();
        Details { operation: model::operation_of(&state.world, &e), lines: Arc::new(lines), links, focus }
    })
}

/// Owned lines for the stale-row reader and its tests.
pub(super) fn status_text(state: &State, target: &str) -> (String, super::layout::Tone, Vec<String>) {
    let (line, tone, details) = page_status(state, target);
    (line, tone, details.lines.as_ref().clone())
}

/// The status banner's line and details, from the world (pure; the
/// tests read it). M10.1 C: the tool law's verdict outranks the stamp.
pub(super) fn page_status(state: &State, target: &str) -> (String, super::layout::Tone, Arc<Details>) {
    use super::layout::Tone;
    let ent = model::find_by_name(&state.world, target);
    let _detail = crate::frame_cost::span("op/status_text");
    // #5488: the one operation state; the count and the word are shared
    // with the pills, the Browser row and the status line.
    let os = ent.as_ref().map(|e| OperationState::read(state, e));
    let moves = os.as_ref().map_or(0, |o| o.moves);
    let details = details_of(state, target);
    let tail = os
        .as_ref()
        .map(OperationState::warning_count_text)
        .filter(|t| !t.is_empty())
        .map_or_else(String::new, |t| format!(" \u{b7} {t}"));
    let word = os.as_ref().map_or(Word::Never.text(), OperationState::headline);
    let (line, tone) = match os.as_ref().map(|o| o.word) {
        // #6006: the reason is in the Issues card, once.
        Some(Word::Blocked) => (format!("{word} \u{b7} see Issues \u{b7} {moves} moves cached"), Tone::Error),
        None | Some(Word::Never | Word::Suppressed) => (word.to_owned(), Tone::Quiet),
        // #4480: the reason, and that an old path is kept but not current.
        Some(Word::Failed) => {
            // #5887: the reason is in the Issues card, once.
            let kept = if moves > 0 { format!(" \u{b7} {moves} moves from an earlier run, not current") } else { String::new() };
            (format!("{word} \u{b7} see Issues{kept}"), Tone::Error)
        }
        // Flow slice 43w: a wait is attention, not an error; the pick button is in Issues.
        Some(Word::Waiting) => (format!("{word} \u{b7} see Issues"), Tone::Warn),
        Some(Word::PostRefused) => (format!("{word} \u{b7} {moves} moves{tail}"), Tone::Error),
        Some(Word::Incomplete) => {
            let line = os.as_ref().and_then(OperationState::incomplete_line).unwrap_or_default();
            (format!("{line} \u{b7} {moves} moves{tail}"), Tone::Warn)
        }
        Some(Word::CheckAgain) => {
            let why = state.fixture_not_run().map_or_else(String::new, |why| format!(" · {why}"));
            (format!("{word} · {moves} moves{tail}{why}"), Tone::Warn)
        }
        Some(Word::Review) => (format!("{word} \u{b7} {moves} moves{tail}"), Tone::Warn),
        Some(Word::UpToDate) => (format!("{word} \u{b7} {moves} moves{tail}"), Tone::Ok),
        // #6185: the facts and the reason are in the Issues card, once.
        Some(Word::Stale) => (word.to_owned(), Tone::Warn),
    };
    // #4444: a generation in work says so first; the cached state follows.
    let line = match state.generation_word(target) { Some(b) => format!("{b} \u{b7} {line}"), None => line };
    (line, tone, details)
}

fn status(ui: &mut Ui, state: &mut State, target: &str) {
    let (line, tone, details) = page_status(state, target);
    if let Some(p) = status_banner_located(ui, "op_status", &line, tone, &details.lines, &details.links)
        .and_then(|i| details.focus.get(i).copied().flatten())
    {
        // View state, like every camera move: no command (AGENTS.md).
        crate::actions::frame_at(state, p);
    }
}

/// Migration warning banner for un-carriable parameters dropped on open (#1517).
pub(super) fn needs_review_banner(ui: &mut Ui, state: &mut State, target: &str) {
    let notes = model::find_by_name(&state.world, target)
        .map(|e| camcraft_app::commands::turn_places::review_notes(&state.world, &e))
        .unwrap_or_default();
    if notes.is_empty() {
        return;
    }
    let warn = text_inks(ui, &state.session_prefs).warn;
    ui.group(|ui| {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(warn, format!("Needs review: {}", notes.join("; ")));
            if !notes.iter().any(|n| n == camcraft_app::commands::turn_places::REPICK) && button(ui, "Mark reviewed")
                .on_hover_text("Confirm that you checked these places and review notes")
                .clicked()
            {
                state.pending.push_back(CommandKind::MarkOperationReviewed(target.to_owned()));
            }
        });
    });
}

#[cfg(test)]
#[path = "agie_inspection_tests.rs"]
mod agie_inspection_tests;
