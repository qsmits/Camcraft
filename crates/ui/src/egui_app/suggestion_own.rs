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

use camcraft_app::cutting::{self, Suggestion};
use camcraft_app::model;
use camcraft_app::operation::OpParams;
use camcraft_app::schema::Operation;
use camcraft_app::tools::Tool;
use camcraft_app::units;

use crate::state::{CommandKind, State};

/// The button: the suggestion for this operation only.
pub(crate) const USE: &str = "Use suggestion";
/// The quiet link: the suggestion into the tool's row.
pub(crate) const SAVE: &str = "Save in the tool";

/// The table's feed without the raise for a thin chip: what a cut at full
/// engagement (a helix, a ramp, a plunge) may run. F itself without a raise.
#[must_use]
pub(crate) fn table_feed(s: &Suggestion) -> f64 {
    s.thinning.map_or(s.feed, |f| (s.feed * f).round().min(s.feed))
}

/// `params` with the suggestion as the operation's own feeds: a hole cycle
/// posts its plunge feed, so both its feeds take F; a milling kind's cutting
/// feed takes F (raised for a thin chip at a low load), and its plunge, ramp
/// and helix feeds - which cut at full engagement - take at most the table's
/// feed without that raise; an Auto ramp or helix feed (it would follow the
/// raised F) is stated at the table's feed (coordinator, 23 Dec).
#[must_use]
pub(crate) fn own_params(params: &OpParams, s: &Suggestion) -> OpParams {
    let mut p = params.clone();
    if let Some((feed, plunge)) = camcraft_app::cutting_hole::hole_feeds_mut(&mut p) {
        (*feed, *plunge) = (s.feed, s.feed);
        return p;
    }
    if let Some(feed) = cutting::feed_mut(&mut p) {
        *feed = s.feed;
    }
    let table = table_feed(s);
    let cap = |v: &mut f64| {
        if v.is_finite() && *v > table {
            *v = table;
        }
    };
    match &mut p {
        OpParams::Face { plunge_feed, .. }
        | OpParams::Contour { plunge_feed, .. }
        | OpParams::Pocket { plunge_feed, .. }
        | OpParams::Adaptive2D { plunge_feed, .. }
        | OpParams::Offset2D { plunge_feed, .. }
        | OpParams::Circular { plunge_feed, .. }
        | OpParams::Slot { plunge_feed, .. }
        | OpParams::TrochoidalSlot { plunge_feed, .. }
        | OpParams::Pocket3D { plunge_feed, .. }
        | OpParams::Bore { plunge_feed, .. } => cap(plunge_feed),
        _ => {}
    }
    if let Some(links) = p.links_mut() {
        // The ramp / helix / arc feed's 0 is "Auto, the cutting feed": under
        // a raised F it is stated at the table's feed. The entry plunge's 0
        // follows the plunge feed, capped above.
        if links.approach.ramp_feed == 0.0 && table < s.feed {
            links.approach.ramp_feed = table;
        }
        cap(&mut links.approach.ramp_feed);
        cap(&mut links.approach.plunge_feed);
    }
    p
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

/// The suggestion line (G5), "Use suggestion" (G6) and "Save in the tool".
/// `op` is the page's drafted operation; `id` the status line's id.
pub(crate) fn row(ui: &mut Ui, state: &mut State, name: &str, op: &Operation, tool: &Tool, id: &str) {
    let dirty = state.has_page_edits();
    let u = state.units();
    let s = match cutting::suggest_for(&state.world, op) {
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
    let words = format!("Suggested S{:.0} · F{} ({})", s.rpm, units::feed(s.feed, u), s.material.label());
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
        state.pending.push_back(CommandKind::ApplyCuttingData(name.to_owned()));
    }
}
