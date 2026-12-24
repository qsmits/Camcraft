//! The Simulation card (flow v1 2.9, flow v2 3.7 and 10.2, D28, D29):
//! while a simulation runs, the Properties card shows it in place of the
//! page of the selection. A header (the setup and the program's time), a
//! band ("Playing · Contour1 · 0:52 of 3:10"), Program (a table of the
//! runs: operation, tool, time; a click puts the playhead at the start of
//! that run), Stock (the calculation of the stock removal and its notes, and
//! one line that says what this machine does not simulate), Checks (the
//! three verdict lines of the Issues card's Checks rows, D28: never
//! "passed" for a check that did not run) and at the foot the accent
//! button "Close simulation". Esc closes it too (`esc`).
//! Everything here is view state: the playhead is immediate-mode
//! (AGENTS.md), closing is the ribbon's Simulate toggle, and no command is
//! queued. The rows of the table are built one time for each script
//! (`ProgramCache`, kept in `State::sim_readout_cache`); the check lines read
//! the Checks cache (`State::check_rows`).
//! Provenance: our own card, laid out from our flow-v1 mockup (frame 07);
//! no HSMWorks material involved.

pub(in crate::egui_app) mod esc;

use std::sync::{Arc, Weak};

use egui::{ScrollArea, Ui};
use solidcraft_ui_kit::{AssistantTone, CheckStatus, Text};

use camcraft_app::machine::Kind;
use camcraft_app::sim::{OpStarts, Script};
use camcraft_app::stock_play::Precalc;

use crate::state::State;

use super::issues_card::checks::{CheckRow, Verdict};
use super::kit_rows;
use super::playback_card::timeline::clock;
use super::playback_card::tools::CardTools;
use super::theme::Tokens;

/// The accent button at the foot, and its AccessKit name.
pub(crate) const CLOSE: &str = "Close simulation";
/// The kit table's id; the heads of its columns.
const TABLE: &str = "sim_card_program";
const HEADS: [&str; 3] = ["Operation", "Tool", "Time"];
/// Two starts closer than this are the same time (seconds), as in `OpStarts`.
const SAME_T: f64 = 1e-9;

/// One row of the Program table: one run of one operation on the timeline.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProgramRow {
    pub name: String,
    /// The T number the run posts as ("T1"), "T?" with no number, "-" with no tool.
    pub tool: String,
    pub start: f64,
    pub end: f64,
}

/// The rows of one script, kept until the shell builds a new script (the
/// frame-cost rule: the key is the script's `Arc`, which a change replaces).
#[derive(Debug, Default)]
pub(crate) struct ProgramCache {
    script: Weak<Script>,
    rows: Arc<Vec<ProgramRow>>,
    /// How many times the rows were built (counter tests).
    #[cfg(test)]
    pub(crate) built: usize,
}

impl ProgramCache {
    /// The rows of `sc`: built only when `sc` is a new script.
    pub(crate) fn of(&mut self, sc: &Arc<Script>, starts: &OpStarts, tools: &CardTools) -> Arc<Vec<ProgramRow>> {
        if !std::ptr::eq(self.script.as_ptr(), Arc::as_ptr(sc)) {
            self.rows = Arc::new(rows_of(sc, starts, tools));
            self.script = Arc::downgrade(sc);
            #[cfg(test)]
            {
                self.built += 1;
            }
        }
        Arc::clone(&self.rows)
    }
}

/// One row for each run of the timeline, in program order. Pure.
#[must_use]
pub(crate) fn rows_of(sc: &Script, starts: &OpStarts, tools: &CardTools) -> Vec<ProgramRow> {
    let s = starts.as_slice();
    s.iter()
        .enumerate()
        .map(|(i, &(op, start))| {
            let end = s.get(i + 1).map_or(sc.total, |n| n.1).max(start);
            let tool = match tools.tools.get(op).and_then(Option::as_ref) {
                Some(t) => t.number.map_or_else(|| "T?".to_owned(), |n| format!("T{n}")),
                None => "-".to_owned(),
            };
            ProgramRow { name: sc.op_name(op).unwrap_or("(none)").to_owned(), tool, start, end }
        })
        .collect()
}

/// The row under the playhead `t`: the last run that starts at or before
/// it. `None` with no rows.
#[must_use]
pub(crate) fn row_at(rows: &[ProgramRow], t: f64) -> Option<usize> {
    let t = if t.is_finite() { t } else { f64::MAX };
    rows.partition_point(|r| r.start <= t + SAME_T).checked_sub(1)
}

/// The header's fact line: "3:10 in 3 operations".
#[must_use]
pub(crate) fn header_text(total: f64, runs: usize) -> String {
    let ops = if runs == 1 { "operation" } else { "operations" };
    format!("{} in {runs} {ops}", clock(total))
}

/// The band: one word and one fact line (flow v2 10.2). "Waiting" while
/// the stock calculation holds the playhead.
#[must_use]
pub(crate) fn band_text(playing: bool, held: bool, op: Option<&str>, t: f64, total: f64) -> String {
    if total <= 0.0 {
        return "Nothing to run".to_owned();
    }
    let word = match (playing, held) {
        (true, true) => "Waiting",
        (true, false) => "Playing",
        (false, _) => "Paused",
    };
    format!("{word} \u{b7} {} \u{b7} {} of {}", op.unwrap_or("(none)"), clock(t), clock(total))
}

/// A Checks row as its line and the kit status: the word always, so a
/// check that did not run or was partly checked never reads as passed (D28).
#[must_use]
pub(crate) fn check_line(row: &CheckRow) -> (String, CheckStatus) {
    let status = match row.verdict {
        Verdict::Passed => CheckStatus::Ok,
        Verdict::Failed => CheckStatus::Error,
        Verdict::DidNotRun | Verdict::Partial => CheckStatus::Warning,
    };
    (format!("{}: {} \u{b7} {}", row.check.title(), row.verdict.word(), row.cause), status)
}

/// The one line that says what the simulation does not show on this
/// machine (D29), or `None` when it shows the stock removal. A refusal of
/// the stock removal (a 4 or 5 axis program, a stock it cannot build) is
/// said with its reason; a machine kind with no stock simulation says so.
#[must_use]
pub(crate) fn missing_line(kind: Kind, refusal: Option<&str>) -> Option<String> {
    if let Some(why) = refusal {
        return Some(format!("The stock removal is not shown: {why}. The program and the checks are."));
    }
    match kind {
        Kind::Mill | Kind::Lathe | Kind::MillTurn => None,
        Kind::Plasma | Kind::Waterjet | Kind::Laser | Kind::WireEdm | Kind::SinkerEdm => Some(format!(
            "No stock simulation for {} yet: the card shows the program and the checks.",
            kind.label()
        )),
    }
}

/// The stock calculation's line: its progress, its end, or nothing. In the
/// card's own short words: the strip over the view says the long sentence
/// (`play_precalc`), and one sentence is never said twice on the screen.
#[must_use]
pub(crate) fn stock_line(p: &Precalc) -> Option<String> {
    let pct = |done: usize, total: usize| done.saturating_mul(100).checked_div(total).unwrap_or(100);
    match p {
        Precalc::Off => None,
        Precalc::Running { done, total } => Some(format!("Stock removal: {}% calculated", pct(*done, *total))),
        Precalc::Incomplete { done, total, why } => Some(format!("Stock removal incomplete at {}%: {why}", pct(*done, *total))),
        Precalc::Ready { .. } => Some("Stock removal calculated: the stock follows the playhead.".to_owned()),
    }
}

/// The short line when the active stock is hidden.
pub(crate) const HIDDEN: &str = "The stock is hidden: no removal is shown.";

/// Draw the card in the Properties pane.
pub(in crate::egui_app) fn draw(ui: &mut Ui, state: &mut State, _pal: &Tokens) {
    let _s = crate::frame_cost::span("ui/properties.sim_card");
    let sc = super::shell::cached_script(state);
    let starts = super::sim_steps::cached_op_starts(state);
    let tools = state.sim_readout_cache.tools.of(&state.world, &sc, &starts);
    let rows = state.sim_readout_cache.program.of(&sc, &starts, &tools);
    let held = crate::play_precalc::holds_playhead(state);
    let Some(sim) = state.sim else { return };
    let at = row_at(&rows, sim.t);
    // With more setups the card names the one that plays: the view shows it.
    let setup = match crate::play_setup::playing(state) {
        Some((op, of)) => format!("{of} \u{b7} {op}"),
        None => camcraft_app::setup::active(&state.world).unwrap_or_else(|| "Program".to_owned()),
    };
    solidcraft_ui_kit::text(ui, &setup, Text::Heading("sim_card_setup"));
    solidcraft_ui_kit::text(ui, &header_text(sc.total, rows.len()), Text::Note("sim_card_total"));
    let op = at.and_then(|i| rows.get(i)).map(|r| r.name.as_str());
    let band = band_text(sim.playing, held, op, sim.t, sc.total);
    let tone = if sim.playing && sc.total > 0.0 { AssistantTone::Working } else { AssistantTone::Neutral };
    solidcraft_ui_kit::banner(ui, tone, |ui| solidcraft_ui_kit::text(ui, &band, Text::Report("sim_card_band", false)));
    let reserve = super::layout::band_reserve(ui, "sim_card_close", 40.0);
    let height = (ui.available_height() - reserve).max(80.0);
    ScrollArea::vertical().id_salt("sim_card_scroll").auto_shrink([false, false]).max_height(height).show(ui, |ui| {
        program(ui, state, &rows, at);
        stock(ui, state);
        checks(ui, state);
    });
    let top = ui.cursor().min.y;
    let close = solidcraft_ui_kit::wide_primary_button(ui, CLOSE).on_hover_text("Leave the simulation (Esc)").clicked();
    super::layout::note_band(ui, "sim_card_close", ui.min_rect().bottom() - top + ui.spacing().item_spacing.y);
    if close {
        state.sim = None;
    }
}

/// Program: one row for each run; a click puts the playhead at its start
/// and pauses there, as the op steps do (`sim_steps`).
fn program(ui: &mut Ui, state: &mut State, rows: &[ProgramRow], at: Option<usize>) {
    let section = kit_rows::Section::plain(
        rows.iter()
            .enumerate()
            .map(|(i, r)| kit_rows::Row { id: i.to_string(), cells: vec![r.name.clone(), r.tool.clone(), clock(r.end - r.start)] })
            .collect(),
    );
    let selected = at.map(|i| i.to_string());
    let spec = kit_rows::Spec {
        id: TABLE,
        heads: &HEADS,
        selected: selected.as_deref(),
        hint: "Go to the start of this operation",
        empty: "No operation has a toolpath to play.",
    };
    let picked = solidcraft_ui_kit::section(ui, "sim_card_program_section", "Program", true, |ui| kit_rows::rows(ui, &spec, std::slice::from_ref(&section)));
    let start = picked.flatten().and_then(|id| id.parse::<usize>().ok()).and_then(|i| rows.get(i)).map(|r| r.start);
    if let (Some(t), Some(sim)) = (start, state.sim.as_mut()) {
        sim.t = t;
        sim.playing = false;
    }
}

/// Stock: what this machine does not show (D29), the calculation, and the
/// notes of the run (a hidden stock, an early stop).
fn stock(ui: &mut Ui, state: &mut State) {
    let refusal = match &state.field_view {
        Some(Err(why)) => Some(why.clone()),
        _ => None,
    };
    let playing = crate::play_setup::playing(state);
    let uncut = crate::play_setup::uncut_note(state);
    let refusal = refusal.filter(|_| uncut.is_none());
    let kind = playing.map_or_else(|| camcraft_app::machine::kind_of(&state.world), |(_, of)| camcraft_app::setup_mount::kind_of_setup(&state.world, Some(&of)));
    // A setup that plays without its cuts: said in shop words.
    let missing = uncut.or_else(|| missing_line(kind, refusal.as_deref()));
    let border = crate::play_setup::calculating_line(state).is_some(); // said above
    let calc = state.field_play.as_ref().filter(|_| !border).and_then(|p| stock_line(&p.precalc()));
    let stop = state.field_play.as_ref().and_then(|p| p.index().stop().map(|op| format!("Stops before {op}: it has no current toolpath.")));
    let hidden = crate::play_precalc::stock_hidden_note(state).map(|_| HIDDEN);
    let colours = crate::play_setup::colours_note(state);
    solidcraft_ui_kit::section(ui, "sim_card_stock_section", "Stock", true, |ui| {
        let lines = [("sim_card_missing", missing.as_deref()), ("sim_card_colours", colours.as_deref()), ("sim_card_calc", calc.as_deref()), ("sim_card_stop", stop.as_deref()), ("sim_card_hidden", hidden)];
        let mut any = false;
        for (key, line) in lines {
            if let Some(line) = line {
                solidcraft_ui_kit::text(ui, line, Text::Note(key));
                any = true;
            }
        }
        if !any {
            solidcraft_ui_kit::text(ui, "The stock follows the playhead.", Text::Note("sim_card_stock"));
        }
    });
}

/// Checks: the three verdict lines, from the Checks cache.
fn checks(ui: &mut Ui, state: &mut State) {
    let rows = state.check_rows();
    solidcraft_ui_kit::section(ui, "sim_card_checks_section", "Checks", true, |ui| {
        for row in &rows {
            let (line, status) = check_line(row);
            solidcraft_ui_kit::check_status_line(ui, &format!("sim_card_check_{}", row.check.title()), &line, status);
        }
    });
}
