//! The Setup home on a wire EDM machine (flow slice 51a, flow v2 3.3): the
//! same five places, with the words and the facts of a wire job. Stock is a
//! plate, a round or a solid (the same stock shapes), with its thickness and
//! the start holes that the operations' Start picks ask for; Tools is the
//! wire of the setup's Wire Contours and the EDM conditions of the machine
//! file, each with the offset a cut rides (wire radius + gap); Workholding
//! counts the clamps. The page only reads and queues the commands of the
//! stock page: the start holes have their own row (`start_hole_row`), and the wire is changed on the operation.
//!
//! Provenance: our own page design over the machine file's condition table
//! and the wire contour's start pick; no vendor material.

use egui::Ui;

use camcraft_app::machine::Condition;
use camcraft_app::model;
use camcraft_app::operation::{OpParams, WireContourOp};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::Tool;
use camcraft_app::{fixture, setup, setup_mount, setup_stock, units};

use crate::state::State;

use super::super::browser_tree::count;
use super::super::edm_conditions_table as conditions_table;
use super::super::layout::grammar;
use super::super::op_page::groups::Check;
use super::super::{setup_stock_pick, stock_info, stock_material_row, stock_page};
use super::{checklist, start_hole_row};

pub(in crate::egui_app) use super::start_hole_row::START_HOLES;
/// The row of the wire.
pub(in crate::egui_app) const WIRE: &str = "Wire";

/// The Wire Contours of the setup `ctx` (`None`: every one), in the order
/// of the program, with their tool's name.
fn wire_ops(state: &State, ctx: Option<&str>) -> Vec<(String, WireContourOp)> {
    let w = &state.world;
    setup::operation_order(w)
        .into_iter()
        .filter_map(|(_, e)| model::operation_of(w, &e))
        .filter(|op| ctx.is_none_or(|n| setup::belongs(w, op.setup.as_deref(), n)))
        .filter_map(|op| match op.params {
            OpParams::WireContour(p) => Some((op.tool, p)),
            _ => None,
        })
        .collect()
}

/// The wires of the setup's Wire Contours, each once, with the tool when
/// the document has it.
pub(in crate::egui_app) fn wires(state: &State, ctx: Option<&str>) -> Vec<(String, Option<Tool>)> {
    let mut out: Vec<(String, Option<Tool>)> = Vec::new();
    for (name, _) in wire_ops(state, ctx) {
        if name.is_empty() || out.iter().any(|(n, _)| *n == name) {
            continue;
        }
        let tool = model::find_by_name(&state.world, &name).and_then(|e| model::tool_of(&state.world, &e));
        out.push((name, tool));
    }
    out
}

/// How many start holes the setup's Wire Contours ask for: their Start
/// picks, a point that two operations share counted once.
pub(in crate::egui_app) fn start_holes(state: &State, ctx: Option<&str>) -> usize {
    let mut at: Vec<[f64; 2]> = Vec::new();
    for (_, op) in wire_ops(state, ctx) {
        for p in &op.picks.start {
            let xy = [p.xy.x, p.xy.y];
            if !at.iter().any(|q| (q[0] - xy[0]).abs() < 1e-6 && (q[1] - xy[1]).abs() < 1e-6) {
                at.push(xy);
            }
        }
    }
    at.len()
}

/// The EDM conditions of the setup's machine file.
fn conditions(state: &State, ctx: Option<&str>) -> Vec<Condition> {
    setup_mount::machine_of(&state.world, ctx).1.and_then(|m| m.edm).map(|e| e.conditions).unwrap_or_default()
}

/// A number without its trailing zeros: "120", "0.25".
fn trimmed(s: String) -> String {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s }
}

/// A length for a summary: up to two decimals, trailing zeros dropped.
fn short(v: f64, u: units::Unit) -> String {
    trimmed(units::len(v, u, 2))
}

/// A length for a result line: as the field holds it, trailing zeros dropped.
fn exact(v: f64, u: units::Unit) -> String {
    trimmed(stock_info::shown_len(v, u))
}

/// The stock in a wire job's words: "plate 120 × 80 × 20".
fn stock_words(shape: &StockShape, u: units::Unit, len: impl Fn(f64, units::Unit) -> String) -> String {
    match shape {
        StockShape::Box { dx, dy, dz } => format!("plate {} \u{d7} {} \u{d7} {}", len(*dx, u), len(*dy, u), len(*dz, u)),
        StockShape::Cylinder { diameter, height } => format!("round \u{d8} {} \u{d7} {}", len(*diameter, u), len(*height, u)),
        StockShape::FromModel { source } => format!("solid \u{b7} the shape of {source}"),
    }
}

/// The Stock summary: "plate 120 × 80 × 20 · 1 start hole". A stock that is
/// not set, proposed or not around the model keeps the checklist's words.
pub(in crate::egui_app) fn stock_fact(state: &State, ctx: Option<&str>) -> (Check, String) {
    let (check, line) = checklist::stock(state, ctx);
    let shape = setup::stock_entity(&state.world, ctx).and_then(|e| model::stock_def_of(&state.world, &e));
    let taken = ctx.is_some_and(|n| setup_stock::effective(&state.world, n) == Some(setup_stock::StockSource::FromPrevious));
    let Some(shape) = shape.filter(|_| check == Check::Set && !taken) else { return (check, line) };
    let mut words = stock_words(&shape, state.units(), short);
    let stated = ctx.map_or(0, |n| camcraft_app::setup_start_holes::of(&state.world, n).len());
    let holes = if stated > 0 { stated } else { start_holes(state, ctx) };
    if holes > 0 {
        words = format!("{words} \u{b7} {}", count(holes, "start hole"));
    }
    let broken = ctx.is_some_and(|n| start_hole_row::broken(state).iter().any(|(setup, ..)| setup == n));
    (if broken { Check::Issue } else { check }, words)
}

/// The Tools summary: "EDM-W025 · 3 conditions". No wire is no hole in the
/// setup: the wire is the operation's.
pub(in crate::egui_app) fn tools_fact(state: &State, ctx: Option<&str>) -> (Check, String) {
    let wires = wires(state, ctx);
    let n = conditions(state, ctx).len();
    let conds = if n == 0 { "no conditions".to_owned() } else { count(n, "condition") };
    match wires.as_slice() {
        [] if n == 0 => (Check::None, "None".to_owned()),
        [] => (Check::None, conds),
        [(name, _)] => (Check::Set, format!("{name} \u{b7} {conds}")),
        many => (Check::Set, format!("{} wires \u{b7} {conds}", many.len())),
    }
}

/// The Workholding summary: the clamps that hold the plate.
pub(in crate::egui_app) fn workholding_fact(state: &State, ctx: Option<&str>) -> (Check, String) {
    match fixture::tagged(&state.world, ctx).len() {
        0 => (Check::None, "None".to_owned()),
        n => (Check::Set, count(n, "clamp")),
    }
}

/// The words of the start holes row: "2 · from the operations".
pub(in crate::egui_app) fn holes_words(n: usize) -> String {
    let n = if n == 0 { "none".to_owned() } else { n.to_string() };
    format!("{n} \u{b7} from the operations")
}

/// The Stock group: shape, size, the result line, the start holes and the
/// material, on the card grammar's rows.
pub(super) fn stock(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    if let Some(name) = ctx.filter(|n| setup_stock::previous(&state.world, n).is_some()) {
        setup_stock_pick::picker(ui, state, name);
    }
    stock_page::proposed(ui, state);
    let u = state.units();
    grammar::form(ui, |ui| {
        stock_page::shape_row(ui, state, &stock_page::WIRE);
        stock_page::size_rows(ui, state, u, &stock_page::WIRE);
        let shape = setup::stock_entity(&state.world, ctx).and_then(|e| model::stock_def_of(&state.world, &e));
        // A fact of the whole plate, not of the Thickness field: a line (G3).
        match shape {
            Some(StockShape::FromModel { source }) => grammar::line(ui, &format!("= the shape of {source}")),
            Some(s) => {
                let size = stock_words(&s, u, exact);
                let size = size.split_once(' ').map_or(size.as_str(), |(_, rest)| rest);
                grammar::line(ui, &format!("= {size} {}", u.suffix()));
            }
            None => {}
        }
        let asked = holes_words(start_holes(state, ctx));
        match ctx {
            Some(name) => start_hole_row::row(ui, state, name, &asked),
            None => grammar::value(ui, START_HOLES, &asked),
        }
        stock_material_row::stock_material_row(ui, state);
    });
}

/// The Stock group's "Advanced" on a wire machine: the place and the turn
/// of the plate, and its delete. The milling quick operations do not apply.
pub(super) fn stock_more(ui: &mut Ui, state: &mut State, _ctx: Option<&str>) {
    stock_page::place_more(ui, state);
}

/// The facts of one wire: "Ø 0.250 · brass".
fn wire_facts(t: &Tool, u: units::Unit) -> String {
    let d = format!("\u{d8} {}", units::len(t.diameter, u, 3));
    if t.material_group.is_empty() { d } else { format!("{d} \u{b7} {}", t.material_group) }
}

/// The Tools group: the wire, then the machine file's conditions with the
/// offset each one cuts at.
pub(super) fn tools(ui: &mut Ui, state: &mut State, ctx: Option<&str>) {
    let u = state.units();
    let wires = wires(state, ctx);
    let conds = conditions(state, ctx);
    grammar::form(ui, |ui| {
        match wires.as_slice() {
            [] => grammar::value(ui, WIRE, "none yet \u{b7} a Wire Contour chooses one"),
            [(name, tool)] => {
                grammar::value(ui, WIRE, name);
                if let Some(t) = tool {
                    grammar::result(ui, &wire_facts(t, u));
                }
            }
            many => {
                grammar::value(ui, WIRE, &format!("{} wires", many.len()));
                for (name, tool) in many {
                    let facts = tool.as_ref().map(|t| format!(" \u{b7} {}", wire_facts(t, u))).unwrap_or_default();
                    grammar::result(ui, &format!("{name}{facts}"));
                }
            }
        }
        // One wire: its radius stands in for a condition that states none.
        let wire = match wires.as_slice() {
            [(_, Some(t))] => Some(t.diameter),
            _ => None,
        };
        conditions_table::draw(ui, &conditions_table::rows(&conds, wire, u));
        solidcraft_ui_kit::status_line(ui, conditions_table::SOURCE, solidcraft_ui_kit::StatusTone::Dim);
    });
}
