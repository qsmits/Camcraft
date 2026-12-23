//! "Use suggestion" on an operation page (owner's rule, 22 Dec: an
//! operation page does not edit the tool; the joiner's walk of 23 Dec): the
//! suggestion becomes THIS operation's own speed and feeds, in the page's
//! draft (one undo step at Apply). Every feed that posts follows it - the
//! cutting feed takes the suggested F, and a plunge, ramp or helix feed
//! above it comes down to it - so our own suggestion never trips our own
//! chip check. "Save in the tool" stays the quiet second way: main's
//! `ApplyCuttingData`, which writes the tool's row for the material and so
//! moves every operation on that tool without a speed of its own.
//! Provenance: our own page law over `camcraft_app::cutting::suggest_for`.

use egui::Ui;

use camcraft_app::commands::ApplyCuttingData;
use camcraft_app::cutting::{self, Suggestion};
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::schema::Operation;
use camcraft_app::tools::Tool;
use camcraft_app::units;

use crate::state::{ErrorScope, State};

/// The button: the suggestion for this operation only.
pub(crate) const USE: &str = "Use suggestion";
/// The quiet link: the suggestion into the tool's row.
pub(crate) const SAVE: &str = "Save in the tool";

/// `params` with the suggestion as the operation's own feeds: every feed
/// that posts, by the app's one law (`suggestion_feeds::with_suggestion`,
/// the same that "Save in the tool" and MCP write).
#[must_use]
pub(crate) fn own_params(params: &OpParams, s: &Suggestion) -> OpParams {
    camcraft_app::suggestion_feeds::with_suggestion(params, s).unwrap_or_else(|| params.clone())
}

/// Operations other than `name` on `tool` without a speed of their own: the
/// ones a write to the tool's row moves.
fn others_on(state: &State, name: &str, tool: &str) -> usize {
    camcraft_app::setup::operation_order(&state.world)
        .into_iter()
        .filter(|(n, _)| n != name)
        .filter_map(|(_, e)| model::operation_of(&state.world, &e))
        .filter(|op| op.tool == tool && op.spindle_rpm.is_none())
        .count()
}

/// Tapping speed and feed are set on the tool as a synchronised pair.
pub(super) fn for_page(world: &flecs_ecs::prelude::World, op: &Operation) -> Result<Suggestion, String> {
    let kind = model::find_by_name(world, &op.tool).and_then(|e| model::tool_of(world, &e)).map(|t| t.kind);
    if camcraft_app::posting::feed_depends_on_spindle(&op.params, kind) {
        return Err("tapping feed follows the tool's pitch and speed".to_owned());
    }
    cutting::suggest_for(world, op)
}

/// The suggestion's pair of numbers, in the document units, on both the
/// group header and the suggestion itself.
pub(super) fn speed_feed_words(s: &Suggestion, u: units::Unit) -> String {
    format!("S{:.0} · F{} {}", s.rpm, units::feed(s.feed, u), u.feed_suffix())
}

/// The suggestion line (G5), "Use suggestion" (G6) and "Save in the tool".
/// `op` is the page's drafted operation; `id` the status line's id.
pub(crate) fn row(ui: &mut Ui, state: &mut State, name: &str, op: &Operation, tool: &Tool, id: &str) {
    let dirty = state.has_page_edits();
    let u = state.units();
    let s = match for_page(&state.world, op) {
        Ok(s) => s,
        Err(why) => {
            // Shop words (#8143; coordinator, 23 Dec): what is missing.
            let in_force = camcraft_app::stock_material::in_force(&state.world, op.setup.as_deref());
            let words = match in_force {
                Some(m) if why.to_string().starts_with("no workpiece material is stated") => format!("No suggestion for {}", m.label().to_lowercase()),
                _ => format!("No suggestion: {why}"),
            };
            solidcraft_ui_kit::check_status_line(ui, id, &words, solidcraft_ui_kit::CheckStatus::Warning);
            return;
        }
    };
    let own = own_params(&op.params, &s);
    let rpm_now = camcraft_app::posting::posted_rpm_in(&state.world, op, tool);
    let turning = s.turning.is_some();
    let same = own == op.params && (turning || (rpm_now - s.rpm).abs() < 1e-9);
    let words = format!("Suggested {} ({})", speed_feed_words(&s, u), s.material.label());
    let status = if same { solidcraft_ui_kit::CheckStatus::Ok } else { solidcraft_ui_kit::CheckStatus::Warning };
    solidcraft_ui_kit::check_status_line(ui, id, &words, status);
    let why = same.then_some("the operation already runs the suggestion");
    let mut ok = super::layout::kit_button(ui, why.is_none(), false, USE)
        .on_hover_text("this operation's own speed and feeds; Apply writes them (one undo step) - the tool and its other operations keep theirs");
    if let Some(w) = why {
        ok = ok.on_disabled_hover_text(w);
    }
    if ok.clicked() {
        state.op_ui.params = own_params(&state.op_ui.params, &s);
        if !turning {
            state.op_ui.spindle_rpm = Some(s.rpm);
        }
    }
    // The quiet second way: the tool's row for this material.
    let n = others_on(state, name, &op.tool);
    let moves = match n {
        0 => "no other operation runs it".to_owned(),
        1 => "1 other operation without its own speed runs it too".to_owned(),
        n => format!("{n} other operations without their own speed run it too"),
    };
    let hover = format!("writes S{:.0} · F{} into tool '{}' for {}: {moves}", s.rpm, units::feed(s.feed, u), op.tool, s.material.label());
    let link = ui.add_enabled(!dirty, egui::Link::new(egui::RichText::new(SAVE).small())).on_hover_text(&hover);
    let link = link.on_disabled_hover_text("apply or revert the page's own edits first");
    if link.clicked() {
        save(state, name, &op.tool);
    }
}

/// The suggestion into the tool's row, one undo step - also when the
/// operation itself runs it already as its own speed (walk of 23 Dec).
fn save(state: &mut State, name: &str, tool: &str) {
    match ApplyCuttingData::in_tool(&state.world, name) {
        Ok(c) => {
            let s = c.suggestion();
            let said = format!("saved in tool '{tool}' for {}: S{:.0} · F{}", s.material.label(), s.rpm, units::feed(s.feed, state.units()));
            state.execute_edit(c);
            *state.status = said;
        }
        Err(why) => state.refuse(ErrorScope::Operation, format!("not saved in the tool: {why}")),
    }
}
