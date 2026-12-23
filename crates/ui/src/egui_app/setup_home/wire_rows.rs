//! The rows of the wire Setup home that act (flow slice 51c, flow v2 3.3).
//! Pick under the Start holes row (the row itself is slice 50's
//! `start_hole_row`); Pick arms the view (`start_hole_pick`), Esc or the
//! button ends it. The Wire row is a
//! dropdown of the document's wires that fit the machine. A new wire is not
//! put on at once: a short confirm lists what changes on each Wire Contour
//! (the wire and the offset of its main cut) and Apply runs
//! `RetoolSetupWire`, one undo step; a contour whose condition states
//! another wire is refused by its name. The choice that waits for Apply is
//! view state (egui memory), never a document edit.
//!
//! Provenance: our own page design over this repo's commands; no vendor
//! material.

use egui::{Id, Key, Modifiers, Ui};

use camcraft_app::commands::setup_wire::{self, WireChange};
use camcraft_app::machine::WIRE_MATCH_MM;
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::{model, setup_mount, units};

use crate::setup_wire_edit::SetupWireEdit;
use crate::start_hole_pick;
use crate::state::{CommandKind, State};

use super::super::fields;
use super::super::layout::{self, grammar};
use super::wire::WIRE;

/// The accessible names of the confirm's buttons.
pub(in crate::egui_app) const APPLY_WIRE: &str = "Apply the wire";
pub(in crate::egui_app) const CANCEL_WIRE: &str = "Keep the wire";
/// The accessible name of the Wire dropdown.
pub(in crate::egui_app) const WIRE_CHOICE: &str = "Wire of the setup";

/// The document's wires that fit the setup's machine: an EDM wire with a
/// sound record, of a diameter the machine file names (any, when it names
/// none). In the document's order.
pub(in crate::egui_app) fn fitting(state: &State, ctx: Option<&str>) -> Vec<(String, Tool)> {
    let w = &state.world;
    let sizes = setup_mount::machine_of(w, ctx).1.and_then(|m| m.edm).map(|e| e.wire_diameters).unwrap_or_default();
    model::named_entities(w)
        .into_iter()
        .filter_map(|(n, e)| model::tool_of(w, &e).map(|t| (n, t)))
        .filter(|(_, t)| t.kind == ToolKind::Wire && camcraft_app::wire_tools::refusal(t).is_none())
        .filter(|(_, t)| sizes.is_empty() || sizes.iter().any(|d| (d - t.diameter).abs() <= WIRE_MATCH_MM))
        .collect()
}

/// The wire chosen in the dropdown that waits for Apply.
fn pending_id(ctx: Option<&str>) -> Id {
    Id::unique(("camcraft.setup_wire.pending", ctx.unwrap_or_default().to_owned()))
}

/// The wire that waits for Apply on the setup `ctx`, if any.
pub(in crate::egui_app) fn pending(ui: &Ui, ctx: Option<&str>) -> Option<String> {
    ui.data(|d| d.get_temp::<String>(pending_id(ctx)))
}

fn set_pending(ui: &Ui, ctx: Option<&str>, wire: Option<String>) {
    ui.data_mut(|d| {
        if let Some(w) = wire {
            d.insert_temp(pending_id(ctx), w);
        } else {
            d.remove::<String>(pending_id(ctx));
        }
    });
}

/// An offset for the confirm: "0.165", or "not stated".
fn offset_words(v: Option<f64>, u: units::Unit) -> String {
    v.map_or_else(|| "not stated".to_owned(), |v| units::len(v, u, 3))
}

/// One line of the confirm: "Wire Contour1: EDM-W025 → EDM-W030 · offset 0.165 → 0.190".
pub(in crate::egui_app) fn change_line(c: &WireChange, u: units::Unit) -> String {
    format!(
        "{}: {} \u{2192} {} \u{b7} offset {} \u{2192} {}",
        c.op,
        c.from,
        c.to,
        offset_words(c.offset_from, u),
        offset_words(c.offset_to, u)
    )
}

/// The Wire row: the dropdown, the facts of the wire, and the confirm of a
/// new choice. `wires` are the wires the setup's Wire Contours use now.
pub(super) fn wire_row(ui: &mut Ui, state: &mut State, ctx: Option<&str>, wires: &[(String, Option<Tool>)]) {
    let u = state.units();
    let mut names: Vec<String> = Vec::new();
    if wires.len() > 1 {
        names.push(format!("{} wires", wires.len()));
    }
    names.extend(wires.iter().take(usize::from(wires.len() == 1)).map(|(n, _)| n.clone()));
    for (n, _) in fitting(state, ctx) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let waiting = pending(ui, ctx);
    let mut idx = waiting.as_ref().and_then(|w| names.iter().position(|n| n == w)).unwrap_or(0);
    let before = idx;
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    layout::prop_row(ui, WIRE, |ui| {
        let r = layout::kit_dropdown(ui, "setup_wire_choice", &mut idx, &refs, ui.available_width());
        fields::named(r, WIRE_CHOICE)
    });
    if idx != before
        && let Some(chosen) = names.get(idx)
    {
        // The wire in use now, or the "2 wires" line, is no change.
        let now = wires.len() == 1 && wires.first().is_some_and(|(n, _)| n == chosen);
        let mixed = wires.len() > 1 && idx == 0;
        set_pending(ui, ctx, (!now && !mixed).then(|| chosen.clone()));
    }
    // The facts of the wire the dropdown shows: the chosen one while it waits.
    let chosen = pending(ui, ctx).and_then(|w| model::find_by_name(&state.world, &w).and_then(|e| model::tool_of(&state.world, &e)));
    match (chosen, wires) {
        (Some(t), _) => grammar::result(ui, &super::wire::wire_facts(&t, u)),
        (None, [(_, Some(t))]) => grammar::result(ui, &super::wire::wire_facts(t, u)),
        (None, [_, _, ..]) => {
            for (name, tool) in wires {
                let facts = tool.as_ref().map(|t| format!(" \u{b7} {}", super::wire::wire_facts(t, u))).unwrap_or_default();
                grammar::result(ui, &format!("{name}{facts}"));
            }
        }
        _ => {}
    }
    if let Some(wire) = pending(ui, ctx) {
        confirm(ui, state, ctx, &wire);
    }
}

/// The confirm of a new wire: what changes on each Wire Contour, then
/// Apply and Keep; a refusal by name, then Keep only.
fn confirm(ui: &mut Ui, state: &mut State, ctx: Option<&str>, wire: &str) {
    use solidcraft_ui_kit::{StatusTone, status_line};
    let u = state.units();
    let plan = setup_wire::plan(&state.world, ctx, wire);
    let ok = match &plan {
        Ok(changes) => {
            status_line(ui, &format!("Put {wire} on {}:", super::super::browser_tree::count(changes.len(), "Wire Contour")), StatusTone::Dim);
            for c in changes {
                status_line(ui, &change_line(c, u), StatusTone::Dim);
            }
            true
        }
        Err(why) => {
            status_line(ui, &format!("{wire} cannot go on: {why}"), StatusTone::Warning);
            false
        }
    };
    let (mut apply, mut keep) = (false, false);
    ui.horizontal(|ui| {
        if ok {
            apply = fields::named(layout::kit_primary(ui, true, "Apply"), APPLY_WIRE).clicked();
        }
        keep = fields::named(layout::button(ui, "Cancel"), CANCEL_WIRE).clicked();
    });
    if apply {
        state.pending.push_back(CommandKind::SetupWire(SetupWireEdit::Wire { setup: ctx.map(str::to_owned), wire: wire.to_owned() }));
    }
    if apply || keep {
        set_pending(ui, ctx, None);
    }
}

/// The rows of the next start hole.
const HOLE_D: &str = "Hole \u{d8}";
const HOLE_XY: &str = "Hole X, Y";
/// The accessible names of the typed place and its button.
pub(in crate::egui_app) const HOLE_X: &str = "Start hole X";
pub(in crate::egui_app) const HOLE_Y: &str = "Start hole Y";
pub(in crate::egui_app) const ADD_HOLE: &str = "Add the start hole";

/// The next start hole (flow slice 52h): the diameter that it is judged with
/// against the walls of the part, and its X and Y. The typed values are view
/// state; "Add X Y" stores the hole as one undo step.
fn typed_hole(ui: &mut Ui, state: &mut State) {
    let u = state.units();
    layout::prop_row(ui, HOLE_D, |ui| fields::num(ui, u, &mut state.stock_ui.hole_d));
    grammar::plain_row(ui, HOLE_XY, |ui| {
        let [x, y] = &mut state.stock_ui.hole_xy;
        fields::named(fields::num_narrow(ui, u, x), HOLE_X);
        fields::named(fields::num_narrow(ui, u, y), HOLE_Y);
    });
}

/// The typed place, then "Add X Y" and Pick at the right, under the Start
/// holes row; while it picks, Esc ends it and one hint line says what a click
/// takes (G4).
pub(super) fn start_holes_row(ui: &mut Ui, state: &mut State, _ctx: Option<&str>) {
    typed_hole(ui, state);
    let picking = state.stock_ui.hole_pick;
    // On its own line under the row of slice 50 (a row is one line high).
    let (clicked, add) = ui
        .with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            let (text, name) = if picking { (start_hole_pick::STOP, "Stop picking start holes") } else { (start_hole_pick::PICK, "Pick start holes") };
            let pick = fields::named(layout::button(ui, text), name).clicked();
            (pick, fields::named(layout::button(ui, "Add X Y"), ADD_HOLE).clicked())
        })
        .inner;
    if add {
        start_hole_pick::add_typed(state);
    }
    if clicked {
        start_hole_pick::toggle(state);
    }
    if state.stock_ui.hole_pick && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        start_hole_pick::disarm(state);
        *state.status = "Stopped picking start holes".into();
    }
    if state.stock_ui.hole_pick {
        grammar::fact(ui, "Click in an opening or on a flat face \u{b7} Esc ends");
    }
}
