//! What the Stock page of a wire EDM setup holds beside the stock (#3183): the
//! start holes (how many, which drilled holes of an earlier setup make them, a
//! button that takes those over, and the pick in the view) and the wire of the
//! setup's Wire Contours. Another kind of machine draws nothing here.
//!
//! A new wire is not put on at once: the page lists what changes on each Wire
//! Contour (the wire and the offset of its main cut), and Apply runs
//! `RetoolSetupWire`, one undo step. The choice that waits for Apply is view
//! state (egui memory), never a document edit.
//! Provenance: our own page design over this repo's commands; no vendor
//! material.

use egui::{Id, Key, Modifiers, Ui};
use solidcraft_ui_kit::{CheckStatus, StatusTone, check_status_line, status_line};

use camcraft_app::commands::setup_wire::{self, WireChange};
use camcraft_app::machine::{Kind, WIRE_MATCH_MM};
use camcraft_app::setup_start_holes::{self as store, HoleTie, StartHole};
use camcraft_app::start_hole_tie::{DrilledHole, SAME_HOLE};
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::{model, setup, setup_mount, units};

use crate::pick_collectors::Collector;
use crate::setup_wire_edit::SetupWireEdit;
use crate::start_hole_pick;
use crate::state::{CommandKind, State};

use super::issues_card::wire_start_rows::{Facts, facts};
use super::layout::{self, kit_button, kit_dropdown, kit_primary, prop_row};
use super::pick_button::collect_button;

pub(super) const START_HOLES: &str = "Start holes";
pub(super) const WIRE: &str = "Wire";
/// The accessible names of the two answers to a new wire.
pub(super) const APPLY_WIRE: &str = "Apply the wire";
pub(super) const CANCEL_WIRE: &str = "Keep the wire";

pub(super) fn rows(ui: &mut Ui, state: &mut State) {
    let active = setup::active(&state.world);
    if setup_mount::kind_of_setup(&state.world, active.as_deref()) != Kind::WireEdm {
        return;
    }
    if let Some(name) = active.as_deref() {
        start_holes(ui, state, name);
    }
    wire_row(ui, state, active.as_deref());
}

fn count(n: usize, word: &str) -> String {
    super::browser_tree::count(n, word)
}

/// The start holes of `name`.
fn start_holes(ui: &mut Ui, state: &mut State, name: &str) {
    let f = facts(state, name);
    let broken = f.broken_lines();
    let Facts { words, free, short, wire, .. } = f;
    prop_row(ui, START_HOLES, |ui| layout::list_row_truncated(ui, words.as_deref().unwrap_or("none stated")));
    let mut take = false;
    if !free.is_empty() {
        let tip = format!("Tie a start hole to each hole that an earlier setup drills through the stock, with room for {wire}");
        take = kit_button(ui, true, false, format!("Take {}", count(free.len(), "drilled hole"))).on_hover_text(tip).clicked();
    }
    for (i, why) in short.iter().enumerate() {
        check_status_line(ui, &format!("start-hole-short-{i}"), why, CheckStatus::Warning);
    }
    for (i, why) in broken.iter().enumerate() {
        check_status_line(ui, &format!("start-hole-broken-{i}"), why, CheckStatus::Warning);
    }
    pick(ui, state);
    if take {
        take_over(state, name, free);
    }
}

/// The button that arms the pick in the view; Esc ends it while no window and
/// no text field has the key.
fn pick(ui: &mut Ui, state: &mut State) {
    let armed = state.stock_ui.hole_pick;
    let text = if armed { start_hole_pick::STOP } else { start_hole_pick::PICK };
    if collect_button(ui, Collector::StartHoles, armed, text).clicked() {
        start_hole_pick::toggle(state);
        return;
    }
    if !armed {
        return;
    }
    layout::note(ui, "Click a hole or a flat face. Esc ends.");
    let free_key = super::panes::window_on_top(state).is_none() && !ui.ctx().egui_wants_keyboard_input();
    if free_key && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        start_hole_pick::toggle(state);
    }
}

/// Add a tied start hole for each of `from`, as one undo step. One that stands
/// there without a tie gets it.
fn take_over(state: &mut State, name: &str, from: Vec<DrilledHole>) {
    let mut holes = store::of(&state.world, name);
    let said = format!("{name}: {} tied to drilled holes", count(from.len(), "start hole"));
    for s in from {
        let tie = HoleTie { op: s.op, at: s.at };
        match holes.iter_mut().find(|h| h.made_by.is_none() && (h.at[0] - s.at[0]).hypot(h.at[1] - s.at[1]) <= SAME_HOLE) {
            // On the hole of its tie exactly.
            Some(hole) => *hole = StartHole { at: s.at, made_by: Some(tie) },
            None => holes.push(StartHole { at: s.at, made_by: Some(tie) }),
        }
    }
    state.pending.push_back(CommandKind::SetupWire(SetupWireEdit::StartHoles { setup: name.to_owned(), holes, said }));
}

/// The wires of the setup's Wire Contours, each once.
fn wires(state: &State, ctx: Option<&str>) -> Vec<String> {
    let w = &state.world;
    let mut out: Vec<String> = Vec::new();
    for (_, e) in setup::operation_order(w) {
        let Some(op) = model::operation_of(w, &e) else { continue };
        let here = ctx.is_none_or(|n| setup::belongs(w, op.setup.as_deref(), n));
        if here && matches!(op.params, camcraft_app::operation::OpParams::WireContour(_)) && !op.tool.is_empty() && !out.contains(&op.tool) {
            out.push(op.tool);
        }
    }
    out
}

/// The document's wires that fit the setup's machine: an EDM wire with a sound
/// record, of a diameter the machine file names (any, when it names none).
fn fitting(state: &State, ctx: Option<&str>) -> Vec<String> {
    let w = &state.world;
    let sizes = setup_mount::machine_of(w, ctx).1.and_then(|m| m.edm).map(|e| e.wire_diameters).unwrap_or_default();
    model::named_entities(w)
        .into_iter()
        .filter_map(|(n, e)| model::tool_of(w, &e).map(|t| (n, t)))
        .filter(|(_, t)| t.kind == ToolKind::Wire && camcraft_app::wire_tools::refusal(t).is_none())
        .filter(|(_, t)| sizes.is_empty() || sizes.iter().any(|d| (d - t.diameter).abs() <= WIRE_MATCH_MM))
        .map(|(n, _)| n)
        .collect()
}

/// The wire that waits for Apply: of this document and this setup only.
fn pending_id(state: &State, ctx: Option<&str>) -> Id {
    Id::unique(("camcraft.setup_wire.pending", state.document_key(), ctx.unwrap_or_default().to_owned()))
}

fn set_pending(ui: &Ui, id: Id, wire: Option<String>) {
    ui.data_mut(|d| match wire {
        Some(w) => {
            d.insert_temp(id, w);
        }
        None => d.remove::<String>(id),
    });
}

fn facts_of(t: &Tool, u: units::Unit) -> String {
    let d = format!("\u{d8} {}", units::len(t.diameter, u, 3));
    if t.material_group.is_empty() { d } else { format!("{d} \u{b7} {}", t.material_group) }
}

/// "Wire Contour1: EDM-W025 -> EDM-W030, offset 0.165 -> 0.190".
pub(super) fn change_line(c: &WireChange, u: units::Unit) -> String {
    let offset = |v: Option<f64>| v.map_or_else(|| "not stated".to_owned(), |v| units::len(v, u, 3));
    format!("{}: {} \u{2192} {} \u{b7} offset {} \u{2192} {}", c.op, c.from, c.to, offset(c.offset_from), offset(c.offset_to))
}

/// The Wire row: a choice of the wires that fit, and the answer to a new one.
fn wire_row(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let used = wires(state, ctx);
    if used.is_empty() {
        prop_row(ui, WIRE, |ui| layout::list_row_truncated(ui, "none yet \u{b7} a Wire Contour chooses one"));
        return;
    }
    let u = state.units();
    let mixed = used.len() > 1;
    let mut names: Vec<String> = if mixed { vec![format!("{} wires", used.len())] } else { used.clone() };
    for n in fitting(state, ctx) {
        if !names.contains(&n) {
            names.push(n);
        }
    }
    let id = pending_id(state, ctx);
    let mut waiting = ui.data(|d| d.get_temp::<String>(id));
    // The wire that waits can be gone, or can be on every contour by now.
    if waiting.as_ref().is_some_and(|w| !names.contains(w) || (!mixed && used.contains(w))) {
        waiting = None;
        set_pending(ui, id, None);
    }
    let mut at = waiting.as_ref().and_then(|w| names.iter().position(|n| n == w)).unwrap_or(0);
    let before = at;
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    prop_row(ui, WIRE, |ui| kit_dropdown(ui, "setup_wire_choice", &mut at, &refs, ui.available_width()));
    if at != before {
        waiting = names.get(at).filter(|_| at > 0).cloned();
        set_pending(ui, id, waiting.clone());
    }
    let shown = match &waiting {
        Some(w) => vec![w.clone()],
        None => used,
    };
    for name in &shown {
        if let Some(t) = model::find_by_name(&state.world, name).and_then(|e| model::tool_of(&state.world, &e)) {
            layout::note(ui, format!("{name} \u{b7} {}", facts_of(&t, u)));
        }
    }
    if let Some(wire) = waiting {
        confirm(ui, state, ctx, id, wire);
    }
}

/// What a new wire changes on each Wire Contour, then Apply and Cancel; a
/// refusal by name, then Cancel only.
fn confirm(ui: &mut Ui, state: &mut State, ctx: Option<&str>, id: Id, wire: String) {
    let u = state.units();
    let ok = match setup_wire::plan(&state.world, ctx, &wire) {
        Ok(changes) => {
            status_line(ui, &format!("Put {wire} on {}:", count(changes.len(), "Wire Contour")), StatusTone::Dim);
            for c in &changes {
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
            apply = super::fields::named(kit_primary(ui, true, "Apply"), APPLY_WIRE).clicked();
        }
        keep = super::fields::named(layout::button(ui, "Cancel"), CANCEL_WIRE).clicked();
    });
    if apply {
        state.pending.push_back(CommandKind::SetupWire(SetupWireEdit::Wire { setup: ctx.map(str::to_owned), wire }));
    }
    if apply || keep {
        set_pending(ui, id, None);
    }
}

#[cfg(test)]
#[path = "wire_setup_rows_tests.rs"]
mod tests;
