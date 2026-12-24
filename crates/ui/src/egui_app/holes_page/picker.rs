//! Hole selection on the Geometry group, shared by axial operations.
//! Provenance: CamCraft's hole sizes, operation drafts and library picker.

use camcraft_app::model;
use camcraft_app::operation::{OpParams, OpType, hole_proposal};
use camcraft_app::tools::{Tool, ToolKind};
use egui::Ui;

use super::super::{
    fields::{SEC_GEO, button, check_row, field, hint, small_button},
    layout,
};
use super::{axial, summary};
use crate::frame_cache::{
    hole_choices::{self, Choices, Offer},
    hole_marks,
};
use crate::state::{State, ToolUse};

pub(in crate::egui_app) fn geometry(ui: &mut Ui, state: &mut State, setup: Option<&str>, tool: Option<&Tool>) {
    let _span = crate::frame_cost::span("ui/properties.op.hole_sizes");
    let name = state.op_ui.name.clone();
    let unit = state.units();
    if let OpParams::Thread { holes, external, .. } = &mut state.op_ui.params {
        let was = *external;
        check_row(ui, "External thread (on a boss)", external);
        if *external != was {
            holes.clear();
            state.op_page.hole_message = None;
        }
        if *external {
            field(ui, "Bosses");
            if holes.is_empty() {
                hint(ui, "none yet - Detect bosses reads them from the model");
            }
            let remove = axial::rows(ui, unit, holes, &[], true);
            let detect = button(ui, "Detect bosses").clicked();
            hint(
                ui,
                "each boss's diameter is the thread's MAJOR diameter (the nominal size CAD draws); the stock around it must be machined away first",
            );
            if detect {
                state.detect_holes(&name);
            }
            if let Some(i) = remove {
                crate::hole_pick::remove_at(state, &name, i);
            }
            return;
        }
    }

    let tip = summary::cached(state, SEC_GEO, setup, tool, unit);
    let marks = hole_marks::read(state);
    let choices = hole_choices::read(state, &marks, tool);
    let count = hole_proposal::list(&state.op_ui.params).map_or(0, <[_]>::len)
        + match &state.op_ui.params {
            OpParams::Drill { cross, .. } => cross.len(),
            _ => 0,
        };
    let detect = summary::head(ui, count);
    if marks.pending {
        layout::note(ui, "Reading hole sizes…");
    }
    let mut wanted = None;
    let all = ui
        .horizontal_wrapped(|ui| {
            // Wrap the row between buttons, never inside a size or its count.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.spacing_mut().item_spacing.x *= 0.5;
            for (index, label) in choices.labels.iter().enumerate() {
                if choice(ui, label, choices.taken == Some(index)) {
                    wanted = marks.sizes.rows.get(index);
                }
            }
            choice(ui, "All holes", choices.all)
        })
        .inner;
    explain(ui, state, &choices);
    summary::rows(ui, tip.as_deref());
    if count == 0 && !marks.pending && state.hole_message().is_none() {
        let drills = tool.is_none_or(|t| t.kind == ToolKind::Drill);
        let line = if let Some(line) = marks.threads.as_deref().filter(|_| drills) {
            line
        } else if marks.all_made {
            hole_proposal::ALL_MADE
        } else {
            "none yet - Detect holes reads them from the model"
        };
        layout::note(ui, line);
    }
    let Some(holes) = hole_proposal::list(&state.op_ui.params) else {
        return;
    };
    let cross = match &state.op_ui.params {
        OpParams::Drill { cross, .. } => cross.as_slice(),
        _ => &[],
    };
    let remove = if expanded(ui, &name, count) {
        axial::rows(ui, unit, holes, cross, false)
    } else {
        None
    };
    if detect {
        state.detect_holes(&name);
    } else if all {
        state.detect_all_holes(&name);
    } else if let Some(row) = wanted {
        state.detect_size(&name, row);
    } else if let Some(i) = remove {
        crate::hole_pick::remove_at(state, &name, i);
    }
    if matches!(state.op_ui.params, OpParams::Bore { .. }) {
        hint(
            ui,
            "a stepped hole is declined by name at generate - this ride wants one finished wall per hole",
        );
    } else if matches!(state.op_ui.params, OpParams::Thread { .. }) {
        hint(
            ui,
            "each hole's diameter is the thread's MINOR diameter (the tap-drill size CAD draws)",
        );
    }
}

fn choice(ui: &mut Ui, label: &str, taken: bool) -> bool {
    let words = if taken { format!("• {label}") } else { label.to_owned() };
    let r = small_button(ui, words);
    ui.ctx().accesskit_node_builder(r.id, |b| {
        b.set_label(label.to_owned());
        b.set_selected(taken);
    });
    r.clicked()
}

fn expanded(ui: &mut Ui, name: &str, count: usize) -> bool {
    if count <= 8 {
        return true;
    }
    let id = ui.scope_id().with(("show_all_holes", name, count));
    let mut shown = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or_default();
    if small_button(ui, if shown { "Fold list" } else { "Show all" }).clicked() {
        shown = !shown;
        ui.data_mut(|d| d.insert_temp(id, shown));
    }
    shown
}

/// Keep the offer in Tool as well when Geometry is folded.
pub(in crate::egui_app) fn tool_group(ui: &mut Ui, state: &mut State) {
    if state.section_shown(SEC_GEO) || hole_proposal::list(&state.op_ui.params).is_none() {
        return;
    }
    let tool = model::find_by_name(&state.world, &state.op_ui.tool).and_then(|e| model::tool_of(&state.world, &e));
    let marks = hole_marks::read(state);
    let choices = hole_choices::read(state, &marks, tool.as_ref());
    explain(ui, state, &choices);
}

fn explain(ui: &mut Ui, state: &mut State, choices: &Choices) {
    if let Some(line) = state.hole_message() {
        layout::note(ui, line);
    }
    for line in &choices.notes {
        layout::note(ui, line);
    }
    match &choices.offer {
        Some(Offer::Document(name)) => {
            if small_button(ui, format!("Take {name}")).clicked() {
                state.put_tool_in_draft(name);
            }
        }
        Some(Offer::Catalog(index)) => {
            if let Some(row) = state.tool_list.rows.get(*index)
                && small_button(ui, format!("Take {} from the library", row.name)).clicked()
            {
                let row = row.clone();
                state.choose_tool_for(ToolUse::Operation(state.op_ui.name.clone()));
                super::super::tool_library_dialog::pick::choose(state, row);
            }
        }
        Some(Offer::Bore) if small_button(ui, "Bore…").clicked() => {
            let kind = OpType::Bore.ordinal();
            if !crate::egui_app::follow_create_gate(state, kind) {
                crate::actions::add_operation(state, kind);
            }
        }
        _ => {}
    }
}
