//! The sizes of the holes on the Geometry tab of a Drill, a Bore or a Thread:
//! one button for each size, "All holes", and what the tool of the page does
//! not make, with the tool that does. The rows only ask; the page acts when
//! its fields are drawn. Provenance: our own hole sizes and library picker.

use std::sync::Arc;

use camcraft_app::operation::hole_proposal::{self, Size};
use camcraft_app::operation::OpType;
use camcraft_app::tools::{Tool, ToolKind};
use egui::Ui;

use super::super::fields::{SEC_GEO, small_button};
use super::super::layout;
use super::super::panes::{self, Cmd};
use crate::frame_cache::{
    hole_choices::{self, Choices, Offer},
    hole_marks::{self, Marks},
};
use crate::state::{State, ToolRow, ToolUse};

/// What the rows show, read one time for each frame before they are drawn.
pub(in crate::egui_app) struct Shown {
    marks: Arc<Marks>,
    choices: Arc<Choices>,
    message: Option<String>,
    drills: bool,
}

/// What a click on the rows asks for.
pub(in crate::egui_app) enum Ask {
    Size(Size),
    All,
    /// A tool of the document.
    Take(String),
    /// A tool of the shipped library.
    Add(Box<ToolRow>),
    Bore,
}

/// The rows of the open page, or `None` for a page without a hole list
/// (an external Thread lists bosses, which have no drill size).
pub(in crate::egui_app) fn read(ui: &Ui, state: &mut State, tab: usize, tool: Option<&Tool>) -> Option<Shown> {
    if tab != SEC_GEO || hole_proposal::list(&state.op_ui.params).is_none() {
        return None;
    }
    let marks = hole_marks::read(state);
    if marks.pending {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
    }
    let choices = hole_choices::read(state, &marks, tool);
    let message = state.hole_message().map(str::to_owned);
    Some(Shown { marks, choices, message, drills: tool.is_none_or(|t| t.kind == ToolKind::Drill) })
}

/// The buttons, the notes and the one line of an empty list.
pub(in crate::egui_app) fn rows(ui: &mut Ui, shown: Option<&Shown>, empty: bool, ask: &mut Option<Ask>) {
    let Some(Shown { marks, choices, message, drills }) = shown else { return };
    if marks.pending {
        layout::note(ui, "Reading hole sizes...");
    }
    ui.horizontal_wrapped(|ui| {
        // The row wraps between buttons, never inside a size or its count.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        ui.spacing_mut().item_spacing.x *= 0.5;
        for (index, label) in choices.labels.iter().enumerate() {
            if choice(ui, label, choices.taken == Some(index)) {
                *ask = marks.sizes.rows.get(index).cloned().map(Ask::Size);
            }
        }
        if choice(ui, "All holes", choices.all) {
            *ask = Some(Ask::All);
        }
    });
    if let Some(line) = message {
        layout::note(ui, line.as_str());
    }
    for line in &choices.notes {
        layout::note(ui, line.as_str());
    }
    match &choices.offer {
        Some(Offer::Document(name)) if small_button(ui, format!("Take {name}")).clicked() => *ask = Some(Ask::Take(name.clone())),
        Some(Offer::Catalog(row)) if small_button(ui, format!("Take {} from the library", row.name)).clicked() => {
            *ask = Some(Ask::Add(row.clone()));
        }
        Some(Offer::Bore) if small_button(ui, "Bore...").clicked() => *ask = Some(Ask::Bore),
        _ => {}
    }
    if empty && !marks.pending && message.is_none() {
        layout::note(ui, match marks.threads.as_deref().filter(|_| *drills) {
            Some(line) => line,
            None if marks.all_made => hole_proposal::ALL_MADE,
            None => "none yet - Detect holes reads them from the model",
        });
    }
}

fn choice(ui: &mut Ui, label: &str, taken: bool) -> bool {
    let words = if taken { format!("\u{2022} {label}") } else { label.to_owned() };
    let r = small_button(ui, words);
    ui.ctx().accesskit_node_builder(r.id, |b| {
        b.set_label(label.to_owned());
        b.set_selected(taken);
    });
    r.clicked()
}

/// Do what a click asked for, on the open page.
pub(in crate::egui_app) fn act(state: &mut State, name: &str, ask: Ask) {
    match ask {
        Ask::Size(row) => state.detect_size(name, &row),
        Ask::All => state.detect_all_holes(name),
        Ask::Take(tool) => state.put_tool_in_draft(&tool),
        Ask::Add(row) => {
            state.choose_tool_for(ToolUse::Operation(name.to_owned()));
            super::super::tool_library_dialog::pick::choose(state, *row);
        }
        Ask::Bore => {
            // The ribbon's own Bore button: with no cutter it opens the library.
            panes::run_cmd(Cmd::Create(OpType::Bore.ordinal()), state);
        }
    }
}
