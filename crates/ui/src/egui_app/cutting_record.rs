//! Flow v2 slice 40 (design 2.6): the operation page names the record of the
//! tool's cutting data that matches the stock material, and says for the feed
//! and the speed if they are the record's. "Change ›" opens the tool's cutting
//! data in the tool library. It reads the same row that the seeds take
//! (`cutting_rows::row_in`) and writes nothing. It compares values: a number
//! that is not the record's can be typed or come from another tool, so the
//! line does not say which.
//! Provenance: our own row over our own tool table; no HSMWorks material
//! involved.

use egui::Ui;

use camcraft_app::schema::Operation;
use camcraft_app::tool_cutting_rows::material_label;
use camcraft_app::tools::{Tool, WorkMaterial};
use camcraft_app::units::{self, Unit};
use camcraft_app::cutting_law::{At, Source, Sources};
use camcraft_app::{cutting, cutting_rows};

use super::layout::grammar;
use super::tool_library_dialog::recipes_fill::rotating;
use crate::state::{State, ToolSection};

/// The row's label (in the group "Cutting data"), and its link. Shop
/// words (coordinator, 23 Dec, from the walk of the join): where the
/// values come from, not "Data row: Unknown".
pub(crate) const RECORD: &str = "Values from";
pub(crate) const CHANGE: &str = "Change";
/// What the row says of a tool without values for the material.
pub(crate) const NO_RECORD: &str = "the tool's general values";

/// The record in force, in words: the material, and why it is not the stock's.
#[must_use]
pub(crate) fn record_words(tool: &Tool, material: Option<WorkMaterial>) -> String {
    match (cutting_rows::row_in(tool, material), material) {
        (None, _) => NO_RECORD.to_owned(),
        (Some(r), Some(m)) if r.material.is_none() => format!("{} (no row for {})", material_label(None), m.label()),
        (Some(r), _) => material_label(r.material).to_owned(),
    }
}

/// How the numbers of the operation stand to the record. A number of the
/// suggestion has no record: it says so.
#[must_use]
pub(crate) fn value_words(op: &Operation, tool: &Tool, material: Option<WorkMaterial>, u: Unit, from_law: Option<Sources>) -> Option<String> {
    let r = cutting_rows::row_in(tool, material)?;
    let from = format!("the {} row", material_label(r.material));
    let unit = u.feed_suffix();
    let rpm = posted_rpm(op, tool, material);
    let suggested = |s: Option<Source>| s.filter(|s| matches!(s, Source::Suggestion(_))).map(Source::words);
    let speed = match suggested(from_law.map(|f| f.speed)) {
        Some(words) => format!("Speed: {rpm:.0} rpm, {words}"),
        None if same(rpm, r.rpm) => format!("Speed: value from {from}"),
        None => format!("Speed: {rpm:.0} rpm, {from} has {:.0}", r.rpm),
    };
    let feed = cutting::feed_of(&op.params)?;
    let feed = match suggested(from_law.map(|f| f.feed)) {
        Some(words) => format!("Feed: {} {unit}, {words}", units::feed(feed, u)),
        None if same(feed, r.feed) => format!("Feed: value from {from}"),
        None => format!("Feed: {} {unit}, {from} has {}", units::feed(feed, u), units::feed(r.feed, u)),
    };
    Some(format!("{speed} · {feed}"))
}

/// Where the speed and the feed come from, by the law that wrote them
/// (`cutting_law::Sources`): "Mild steel (this tool)", "the suggestion for mild
/// steel", or one for each where they differ.
#[must_use]
pub(crate) fn source_words(sources: Sources, tool: &Tool) -> String {
    sources.phrase(|s| match s {
        Source::Row(m) => format!("{} (this tool)", m.label()),
        // What the general values were picked for, when the tool says
        // ("aluminum"): the user sees why they differ from the suggestion.
        Source::General if !tool.material_group.trim().is_empty() => format!("{NO_RECORD} ({})", group_words(&tool.material_group)),
        s => s.words(),
    })
}

/// The speed that posts (#8143): the operation's own, else that of the tool's
/// row for the material in force, as `cutting_rows::rpm_in` reads it.
fn posted_rpm(op: &Operation, tool: &Tool, material: Option<WorkMaterial>) -> f64 {
    let row = || cutting_rows::row_in(tool, material).map(|r| r.rpm).filter(|v| v.is_finite() && *v > 0.0);
    op.spindle_rpm.or_else(row).unwrap_or(tool.rpm)
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// A tool's free-text material group in the words of the material list
/// ("aluminum" reads "Aluminium", as the list spells it); a text the list
/// does not know stays as it is.
#[must_use]
pub(crate) fn group_words(group: &str) -> String {
    let g = group.trim().to_lowercase().replace("aluminum", "aluminium");
    let known = WorkMaterial::ALL.iter().any(|m| m.label().to_lowercase().starts_with(&g));
    match g.chars().next() {
        Some(first) if known => first.to_uppercase().chain(g.chars().skip(1)).collect(),
        _ => group.trim().to_owned(),
    }
}

/// The row under "Material" of the operation page (card grammar R7: the value
/// as text, the link to the place where it is edited at the right; then one
/// line of facts, with the whole comparison on hover).
pub(super) fn row(ui: &mut Ui, state: &mut State, op: &Operation, tool: &Tool, material: Option<WorkMaterial>) {
    if !rotating(tool.kind) {
        return;
    }
    let u = state.units();
    let row = cutting_rows::row_in(tool, material);
    let sources = Sources::of(op, &At::with(&state.world, op, tool.clone()));
    let change = grammar::value_link(ui, RECORD, &source_words(sources, tool), CHANGE);
    // The whole comparison stays on hover; the line says only what is missing.
    let whole = [(!sources.has_suggestion()).then(|| record_words(tool, material)), value_words(op, tool, material, u, Some(sources))].into_iter().flatten().collect::<Vec<_>>().join("\n");
    // Under the suggestion the value says it: these are no general values.
    if let Some(m) = material.filter(|_| row.as_ref().is_none_or(|r| r.material.is_none()) && !sources.has_suggestion()) {
        ui.scope(|ui| grammar::fact(ui, &format!("This tool has no values for {}", m.label().to_lowercase()))).response.on_hover_text(whole);
    }
    if change {
        crate::egui_app::tool_library_dialog::leave::open_tool(state, &op.tool);
        if let Some(e) = state.tool_library.as_mut().and_then(|v| v.editor.as_mut()).filter(|e| e.draft.name == op.tool) {
            for of in [ToolSection::Tool, ToolSection::Geometry, ToolSection::Holder] {
                e.face.set_open(of, false);
            }
            e.face.set_open(ToolSection::Cutting, true);
        }
    }
}
