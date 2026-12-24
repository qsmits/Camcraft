//! The Issues card (#5503, revD slice 10): the bottom card under the view.
//! Its tab row has the Issues tab with the count of open issues, and the
//! Jobs and Checks tabs of #5504 (`jobs`, `checks`). The Issues
//! tab lists one row for each open issue (`rows`): the level as a glyph and
//! a word, the cause in one sentence, and one fix button that runs an
//! existing command or opens the page that fixes the cause. Folded, the
//! card is the Issues pill (`workspace::issues_fold`).
//! A row never softens a refusal: a post that the gate refuses shows as
//! "failed" in the error ink, and only the gate itself lifts it.
//! Provenance: our own code, specced from the revD mockups of 2026-11-29
//! (our design notes); no HSMWorks material involved.

pub(crate) mod check_class;
pub(crate) mod apply_reasons;
pub(crate) mod causes;
pub(crate) mod checks;
pub(crate) mod checks_cache;
mod counts;
mod edit_words;
mod entry_lines;
pub(crate) mod edm_reasons;
pub(crate) mod fixture_box_rows;
pub(crate) mod seat_rows;
pub(crate) mod wire_start_rows;
pub(crate) mod turning_unreleased; // owner's version only
pub(crate) mod fixture_cover;
pub(crate) mod jobs;
pub(crate) mod machine_reasons;
mod op_rows;
mod document_rows;
mod suppressed_rows;
mod say;
pub(crate) mod page_reasons;
pub(crate) mod refusal_field;
pub(crate) mod number_reasons;
pub(crate) mod prefs_reasons;
pub(crate) mod status_reasons;
pub(crate) mod stock_reasons;
pub(crate) mod stock_corner_row;
pub(crate) mod rows;
mod row_card;
pub(crate) mod same_offset;
mod of_setup;
pub(crate) mod separation_reason;
mod shank_out; mod places;
pub(crate) mod setup_refusals;
pub(crate) mod sim_rows; mod speed_rows;
pub(crate) mod stale_reason_cache;
pub(crate) mod stale_lines;
pub(crate) mod thread_fit_rows;
pub(crate) mod tool_library_reasons;

use egui::{Align, Layout, RichText, Ui};

use crate::actions;
use crate::egui_app::colorvision;
use crate::egui_app::layout::kit_button;
use crate::egui_app::theme::Tokens;
use crate::state::{CommandKind, SetupPage, State, UiTarget};
use rows::{Counts, Fix, IssueRow, Level};

/// The sections of the card (#5503 Issues, #5504 Jobs and Checks). Flow
/// slice 24 (D3): one list, no tab row; the sections stand one under the
/// other and their old tab words head them. `set_open` (a fix, a test)
/// still names the section it wants: the card scrolls it into view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardTab {
    Jobs,
    Checks,
}

impl CardTab {
    /// The section asked for last: view state, kept in egui's memory.
    fn asked(ctx: &egui::Context) -> Option<Self> {
        ctx.data(|d| d.get_temp(Self::key()))
    }

    pub(crate) fn set_open(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(Self::key(), self));
    }

    fn key() -> egui::Id {
        egui::Id::unique("issues-card-tab")
    }
}

/// A section's heading; a click on it, or a fix that asks for the section,
/// scrolls it into view.
fn heading(ui: &mut Ui, tab: CardTab, words: &str, pal: &Tokens) {
    let r = ui.add(egui::Label::new(RichText::new(words).color(pal.text_dim).strong()).sense(egui::Sense::click()));
    if r.clicked() {
        tab.set_open(ui.ctx());
    }
    if CardTab::asked(ui.ctx()) == Some(tab) {
        ui.scroll_to_rect(r.rect, Some(Align::TOP));
        ui.ctx().data_mut(|d| d.remove::<CardTab>(CardTab::key()));
    }
}

/// Draw the card's body (flow slice 24, D3): the counts in words, then one
/// list - the jobs that run or wait (so a Cancel is in view), the issue
/// rows, then the checks.
pub(crate) fn draw(ui: &mut Ui, state: &mut State, pal: &Tokens) {
    let check_rows = crate::frame_cost::time("issues/checks", || state.check_rows());
    let rows = crate::frame_cost::time("issues/collect", || rows::collect(state));
    let counts = Counts::from_rows(&rows);
    let words = counts.text();
    ui.label(RichText::new(if words.is_empty() { "No open issues.".to_owned() } else { words }).color(pal.text_dim));
    ui.separator();
    // Only while work runs or waits: an ended job is a state of its row (D3).
    if live_jobs(state) > 0 {
        let job_rows = jobs::collect(state);
        heading(ui, CardTab::Jobs, &jobs::JobCounts::of(&job_rows).label(), pal);
        if let Some(ask) = jobs::draw_rows(ui, state, pal, &job_rows) {
            jobs::apply(state, ask);
        }
        ui.add_space(6.0);
    }
    crate::frame_cost::time("issues/paint", || issue_rows(ui, state, &rows));
    ui.add_space(6.0);
    heading(ui, CardTab::Checks, &checks::label(&check_rows), pal);
    checks::draw(ui, state, &check_rows, pal);
}

/// How many jobs run or wait now (the generation, the queue, a post).
pub(crate) fn live_jobs(state: &State) -> usize {
    // A folded card needs no standing refusals or ended jobs.
    state.gen_jobs.queued().len()
        + usize::from(state.gen_progress().is_some())
        + usize::from(state.post_progress().is_some())
}

/// The issue rows, the marked one scrolled to once, and the fix asked for.
fn issue_rows(ui: &mut Ui, state: &mut State, rows: &[IssueRow]) {
    let mut asked = None;
    // #5887: the row the card was opened at is marked, and scrolled to once.
    let marked = state.issues_view.selected.clone();
    let mut scrolled = false;
    for row in rows {
        // Flow slice 52f: a row of no operation is marked by its cause.
        let named = row.operation().is_some() && row.operation() == marked.as_deref();
        let mark = (named || (row.operation().is_none() && marked.as_deref() == Some(row.cause.as_str()))) && row.level == Level::Failed;
        let arrive = mark && state.issues_view.scroll;
        let (clicked, rect) = draw_row(ui, state, row, &mut asked);
        if arrive {
            ui.scroll_to_rect(rect, None);
            scrolled = true;
        }
        if clicked {
            asked = Some(row.fix.clone());
        }
    }
    if scrolled {
        state.issues_view.scroll = false;
    }
    if let Some(fix) = asked {
        run_fix(ui.ctx(), state, fix);
    }
}

/// Run a row's fix from any place that draws the row (the card, the Post
/// window's readiness list, flow slice 27): the view-state fixes here, the
/// rest through [`apply`].
pub(crate) fn run_fix(ctx: &egui::Context, state: &mut State, fix: Fix) {
    match fix {
        // #6238: the tab is view state in egui's memory, so the card opens it.
        Fix::ShowChecks => CardTab::Checks.set_open(ctx),
        // #6442: the field request is view state too, so the card runs it.
        Fix::Field(name, key) => refusal_field::open(state, ctx, &name, key),
        // The same button on a blocked row lands on the same field.
        Fix::ChooseTool(name) => refusal_field::open(state, ctx, &name, causes::TOOL_FIELD),
        // Flow slice 51a fix: the Stock group of the setup, at the field.
        Fix::SetupField(setup, key) => {
            apply(state, Fix::SetupField(setup.clone(), key));
            crate::egui_app::layout::field_find::request(ctx, key);
            crate::egui_app::layout::field_mark::set(ctx, &setup_page(&setup), key, 0, state.doc_version);
        }
        Fix::SetRetract(setup) => {
            apply(state, Fix::SetRetract(setup));
            super::post_dialog_tabs::retract_row::ask(ctx, state.doc_version);
        }
        Fix::ImportFiner(name) => {
            super::pages::show_import_detail(ctx, &name);
            apply(state, Fix::ImportFiner(name));
        }
        fix => apply(state, fix),
    }
}

/// The page key of a setup's Setup home for its field marks.
pub(crate) fn setup_page(setup: &str) -> String {
    format!("setup home {setup}")
}

/// One row (`row_card`, the walk of 22 Dec): the level and the cause, wrapped,
/// then the fix button first and Report, all inside the row's box. A
/// derived issue cannot be deleted, so the row has no delete. A row that
/// asks a question has its second answer beside the fix; it goes to `show`,
/// as the opened row's buttons do.
/// The opened row lists the findings of the operation, one line for each
/// cause, with a "Show move" that goes to `show`.
/// Returns whether the fix button was clicked, and the row's rectangle.
pub(crate) fn draw_row(ui: &mut Ui, state: &mut State, row: &IssueRow, show: &mut Option<Fix>) -> (bool, egui::Rect) {
    crate::egui_app::icons::ensure_kit_icons();
    let inks = colorvision::text_inks(ui, &state.session_prefs);
    let ink = match row.level {
        Level::Failed => inks.error,
        Level::Stale | Level::Waiting | Level::Review => inks.warn,
        Level::Note => ui.visuals().weak_text_color(),
    };
    let key = row.key();
    let open_id = ui.make_persistent_id(("issue-row-open", key.as_str()));
    let mut expanded = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    let was_open = expanded;
    let subject = row.subject().unwrap_or_default().to_owned();
    let subtitle = row.subtitle();
    let icon = if row.say.stops || row.level == Level::Failed { "error" } else { "warning" };
    let summary = row_card::Summary { title: row.title(), subtitle: &subtitle, icon, ink, cause: &row.cause };
    let name = (!subject.is_empty()).then_some("Copy the operation name");
    let mut clicked = false;
    let (asked, card) = row_card::draw(ui, &key, &summary, &mut expanded, name, |ui| {
        // Right to left: the second answer, then the fix, so the fix reads first.
        // Confirming model zero is only an option before placement.
        if let Some(other) = row.fix.or_else()
            && !matches!(&other, Fix::KeepModelOrigin(s) if camcraft_app::setup::wcs_entity(&state.world, (!s.is_empty()).then_some(s.as_str())).is_some())
            && kit_button(ui, true, false, other.label()).on_hover_ui(|ui| {
                ui.label(hover(&other));
            }).clicked()
        {
            *show = Some(other);
        }
        // The tooltip is built only while hovered: no text on a still frame.
        clicked = kit_button(ui, true, false, row.fix.label()).on_hover_ui(|ui| {
            ui.label(hover(&row.fix));
        }).clicked();
    });
    ui.data_mut(|d| d.insert_temp(open_id, expanded));
    // Flow v2 4.5: a click on a row selects its operation.
    if expanded && !was_open && let Some(op) = row.operation() {
        *show = Some(Fix::Open(op.to_owned()));
    }
    if expanded && let Some(op) = row.operation().filter(|_| !row.say.groups.is_empty()) {
        let top = ui.cursor().min;
        super::layout::visible_rows::draw(ui, row.say.groups.len(), 1, |ui, i| {
            let Some(g) = row.say.groups.get(i) else { return };
            let _span = crate::frame_cost::span("issues/group_row");
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if super::layout::visible_rows::reveal(kit_button(ui, true, false, "Show move")).clicked() {
                        *show = Some(Fix::ShowMove(op.to_owned(), g.first));
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(g.line()).truncate());
                    });
                });
            });
        });
        // The list stands below the card's details: bring it into view once.
        if !was_open {
            ui.scroll_to_rect(egui::Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().top())), None);
        }
    }
    if asked.report {
        state.report_open = true;
    }
    if asked.copy_name {
        ui.ctx().copy_text(subject);
    }
    (clicked, card)
}

/// What a fix button does, for its tooltip.
fn hover(fix: &Fix) -> String {
    match fix {
        Fix::Regenerate(n) => format!("Generate {n} again"),
        Fix::ChooseTool(n) => format!("Open {n} to choose its tool"),
        Fix::Open(n) => format!("Open {n}"),
        Fix::Field(n, _) => format!("Open {n} at the field to correct"),
        Fix::ShowMove(n, _) => format!("Show the move of {n} in the view"),
        Fix::ChooseMachine(_) => "Open the setup's Machine page".to_owned(),
        Fix::MoveToSetup(n, _) => format!("Choose the setup that gets {n}"),
        Fix::ChoosePost(_) => "Open the setup's Post page".to_owned(),
        Fix::ChooseOffset(_) => "Open the setup's WCS page, where its work offset is picked".to_owned(),
        Fix::ShowRefusal => "Show the Post refused details".to_owned(),
        Fix::ShowFixture(n) => format!("Open {n} to see how its steel is judged"),
        Fix::ImportFiner(n) => format!("Open {n} at its import detail, where the STEP facet budget of the next import is"),
        Fix::ShowImportFailure => "Show the Import failed details".to_owned(),
        Fix::ToolLibrary(_) => "Open the tool library window".to_owned(),
        Fix::SetSeparation(_) => "Open the setup's Post page".to_owned(),
        Fix::ShowChecks => "Open the Checks tab, where the stock simulation's verdict is".to_owned(),
        Fix::ShowModel(n) => format!("Open {n}, where its alignment pick is"),
        Fix::OpenSettings => "Open the Settings window, where a pick or Apply writes the file again".to_owned(),
        Fix::Dismiss(_) => "Remove this row from Issues".to_owned(),
        Fix::Reselect(n) => format!("Open {n} to choose its geometry again"),
        Fix::ShowStockSource(_) => "Open the setup's Settings page, where its stock source is set".to_owned(),
        Fix::SetWorkZero(_) => "Open the Work zero group of the setup".to_owned(),
        Fix::KeepModelOrigin(_) => "Use the current program zero as the work zero".to_owned(),
        Fix::RegenerateSetup(n) => format!("Generate the stale operations of {n} again"),
        Fix::CheckNumber(tool, _) => format!("Open {tool}, where its number on each machine is"),
        Fix::NumberIsRight(..) => "The tool stands at the new number in the control: this row goes".to_owned(),
        Fix::CheckStock(_) => "Open the stock of the setup, to use it or to set it".to_owned(),
        Fix::SeatFixture(n, _) => format!("Move {n} to the stock that reaches this setup and close its jaws on it (one undo step)"),
        Fix::ConfirmSeat(n) => format!("You compared the model with the machine: {n} stands as drawn, and the part lies right on it. A change of the stock, a part or a fixture asks again"),
        Fix::ConfirmHang(n) => format!("Nothing carries the part in {n}: its jaws hold it at this height. A change of the stock or of {n} asks again"),
        Fix::ConfirmHeld(n) => format!("Something that is not in the model holds the part over {n}. The post says it with each program. A change of the stock or of {n} asks again"),
        Fix::SetRetract(_) => "Open the Post window at the retract of the post".to_owned(),
        Fix::SetupField(_, key) => format!("Open the setup's Stock group at {key}"),
    }
}

/// Run a row's fix: an existing command, or the page of the cause.
pub(crate) fn apply(state: &mut State, fix: Fix) {
    match fix {
        Fix::Regenerate(name) => state.generate_operation(&name),
        // #6442: `draw` adds the field request, as it holds the context.
        Fix::ChooseTool(name) | Fix::Open(name) | Fix::Field(name, _) => {
            of_setup::follow(state, &name);
            actions::target(state, UiTarget::Operation(name.clone()));
            state.pending.push_back(CommandKind::Select(Some(name)));
        }
        Fix::ShowMove(name, at) => {
            let spot = camcraft_app::model::find_by_name(&state.world, &name)
                .and_then(|e| camcraft_app::model::with_toolpath(&state.world, &e, |tp| camcraft_app::warned_moves::move_focus(&tp.path.moves, at)))
                .flatten();
            if let Some(p) = spot {
                actions::frame_at(state, [p.x, p.y, p.z]);
            }
            apply(state, Fix::Open(name));
        }
        Fix::ChooseMachine(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Machine)),
        Fix::MoveToSetup(name, _) => crate::op_elsewhere::ask_move(state, &name),
        Fix::ChoosePost(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Post)),
        Fix::ShowStockSource(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Settings)),
        Fix::RegenerateSetup(setup) => crate::regenerate_actions::regenerate_stale_of_setup(state, Some(&setup)),
        Fix::SetWorkZero(setup) => {
            super::browser_pane::focus(state, &setup);
            actions::target(state, UiTarget::Wcs);
        }
        Fix::KeepModelOrigin(setup) => {
            // The command sets the zero of the active setup.
            super::browser_pane::focus(state, &setup);
            state.pending.push_back(CommandKind::SetWcs { pos: [0.0; 3], roll_deg: 0.0, pitch_deg: 0.0, yaw_deg: 0.0 });
        }
        Fix::SetRetract(setup) => {
            super::browser_pane::focus(state, &setup);
            // An open window keeps its draft: the row is in it.
            if state.post_dialog.is_none() {
                state.pending.push_back(CommandKind::PostProgramDialog);
            }
        }
        Fix::SetupField(setup, _) => {
            super::browser_pane::focus(state, &setup);
            state.setup_groups.set_open(crate::setup_groups::HomeGroup::Stock, true);
            state.layout_request = Some(crate::state::LayoutRequest::Show(crate::state::Panel::Properties));
            actions::target(state, UiTarget::Stock);
        }
        Fix::CheckStock(setup) => {
            super::browser_pane::focus(state, &setup);
            actions::target(state, UiTarget::Stock);
        }
        // #6385: the WCS page belongs to the active setup, so it becomes active first.
        Fix::ChooseOffset(setup) => {
            state.pending.push_back(CommandKind::ActivateSetup(Some(setup)));
            actions::target(state, UiTarget::Wcs);
        }
        Fix::ToolLibrary(_) => state.open_tool_library(),
        Fix::CheckNumber(tool, _) => crate::egui_app::tool_library_dialog::leave::open_tool(state, &tool),
        Fix::NumberIsRight(tool, setup) => state.confirm_tool_number(&tool, &setup),
        Fix::SeatFixture(name, _) => state.seat_fixture(&name),
        Fix::ConfirmHang(name) | Fix::ConfirmHeld(name) => state.confirm_hang(&name, false), Fix::ConfirmSeat(name) => state.confirm_hang(&name, true),
        Fix::ShowFixture(name) | Fix::ShowModel(name) | Fix::ImportFiner(name) => actions::target(state, UiTarget::Model(name)),
        Fix::ShowRefusal => {
            if let Some(refusal) = state.post_refusal.as_mut() {
                refusal.recall();
            }
        }
        Fix::ShowImportFailure => {
            if let Some(failure) = state.import_failure_mut().as_mut() {
                failure.notice_open = true;
            }
        }
        Fix::SetSeparation(setup) => actions::target(state, UiTarget::SetupNode(setup, SetupPage::Post)),
        // The open tab is view state: `draw` opens it, as it holds the context.
        Fix::ShowChecks => {}
        // #6303: the Settings window is the place a pick or Apply retries.
        Fix::OpenSettings => super::settings_window::open(state),
        Fix::Dismiss(id) => state.dismiss_reason(id),
        // #6387: the same page as Open; the geometry is chosen there.
        Fix::Reselect(name) => apply(state, Fix::Open(name)),
    }
}

#[cfg(test)]
#[path = "issues_card/group_keys_tests.rs"]
mod group_keys;
