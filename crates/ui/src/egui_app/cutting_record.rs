//! Flow v2 slice 40 (design 2.6): the operation page names the record of the
//! tool's cutting data that matches the stock material, and says for the feed
//! and the speed if they are the record's. "Change…" opens the tool's cutting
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
use camcraft_app::{cutting, cutting_rows};

use super::layout::{list_row_wrapped, note, prop_row_hint, small_button};
use super::tool_library_dialog::recipes_fill::rotating;
use crate::state::{State, ToolSection};

/// The row's label, and its button.
pub(crate) const RECORD: &str = "Cutting data from";
pub(crate) const CHANGE: &str = "Change\u{2026}";
/// What the row says of a tool without a table.
pub(crate) const NO_RECORD: &str = "no row in the tool";

/// The record in force, in words: the material, and why it is not the stock's.
#[must_use]
pub(crate) fn record_words(tool: &Tool, material: Option<WorkMaterial>) -> String {
    match (cutting_rows::row_in(tool, material), material) {
        (None, _) => NO_RECORD.to_owned(),
        (Some(r), Some(m)) if r.material.is_none() => format!("{} (no row for {})", material_label(None), m.label()),
        (Some(r), _) => material_label(r.material).to_owned(),
    }
}

/// How the numbers of the operation stand to the record.
#[must_use]
pub(crate) fn value_words(op: &Operation, tool: &Tool, material: Option<WorkMaterial>, u: Unit) -> Option<String> {
    let r = cutting_rows::row_in(tool, material)?;
    let from = format!("the {} row", material_label(r.material));
    let unit = u.feed_suffix();
    let rpm = op.spindle_rpm.unwrap_or(tool.rpm);
    let speed = if same(rpm, r.rpm) { format!("Speed: value from {from}") } else { format!("Speed: {rpm:.0} rpm, {from} has {:.0}", r.rpm) };
    let feed = cutting::feed_of(&op.params)?;
    let feed = if same(feed, r.feed) { format!("Feed: value from {from}") } else { format!("Feed: {} {unit}, {from} has {}", units::feed(feed, u), units::feed(r.feed, u)) };
    Some(format!("{speed} · {feed}"))
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// The row under "Material" of the operation page.
pub(super) fn row(ui: &mut Ui, state: &mut State, op: &Operation, tool: &Tool, material: Option<WorkMaterial>) {
    if !rotating(tool.kind) {
        return;
    }
    let u = state.units();
    let words = record_words(tool, material);
    prop_row_hint(ui, RECORD, "the row of the tool's cutting data that matches the stock material", |ui| {
        list_row_wrapped(ui, &words)
    });
    if let Some(line) = value_words(op, tool, material, u) {
        note(ui, line);
    }
    if small_button(ui, CHANGE).on_hover_text("Open the cutting data of this tool in the tool library").clicked() {
        state.open_tool_in_library(&op.tool);
        if let Some(e) = state.tool_library.as_mut().and_then(|v| v.editor.as_mut()) {
            for of in [ToolSection::Tool, ToolSection::Geometry, ToolSection::Holder] {
                e.face.set_open(of, false);
            }
            e.face.set_open(ToolSection::Cutting, true);
        }
    }
}
