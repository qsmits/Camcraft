//! The Setup home on a wire EDM machine (flow slice 51a, flow v2 3.3): the
//! same five places, with the words and the facts of a wire job. Stock is a
//! plate, a round or a solid (the same stock shapes), with its thickness and
//! the start holes that the operations' Start picks ask for; Tools is the
//! wire of the setup's Wire Contours and the EDM conditions of the machine
//! file, each with the offset a cut rides (wire radius + gap); Workholding
//! counts the clamps. The page reads, and queues the commands of the stock
//! page: the start holes have their own row (`start_hole_row`), with Pick
//! beside it (`wire_rows`, flow slice 51c).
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

/// The start holes of the setup: the ones it states (flow slice 51c, Pick)
/// and the Start picks of its Wire Contours, a point that two of them
/// share once.
pub(in crate::egui_app) fn hole_points(state: &State, ctx: Option<&str>) -> Vec<[f64; 2]> {
    // B4: each stored hole where it stands in this setup (a turned part).
    let stored: Vec<[f64; 2]> = ctx.map(|n| camcraft_app::start_hole_tie::placed(&state.world, Some(n))).unwrap_or_default().into_iter().filter_map(|p| p.xy).collect();
    let picks: Vec<[f64; 2]> = wire_ops(state, ctx).into_iter().flat_map(|(_, op)| op.picks.start.into_iter().map(|p| [p.xy.x, p.xy.y])).collect();
    let mut at: Vec<[f64; 2]> = Vec::new();
    for xy in stored.into_iter().chain(picks) {
        if !at.iter().any(|q| (q[0] - xy[0]).hypot(q[1] - xy[1]) <= crate::start_hole_pick::SAME_MM) {
            at.push(xy);
        }
    }
    at
}

/// How many start holes the setup has (`hole_points`).
pub(in crate::egui_app) fn start_holes(state: &State, ctx: Option<&str>) -> usize {
    hole_points(state, ctx).len()
}

/// What the cached diameters were read from: the document and the points.
type HoleSizes = (u64, Vec<[f64; 2]>, Vec<f64>);

/// The diameters of the recognised holes that the start holes `points` sit
/// in, each once: read once for each edit of the document (egui memory),
/// not on every frame.
pub(in crate::egui_app) fn diameters(ui: &Ui, state: &State, ctx: Option<&str>, points: &[[f64; 2]]) -> Vec<f64> {
    let id = egui::Id::unique(("camcraft.start_hole_sizes", ctx.unwrap_or_default().to_owned()));
    if let Some((v, p, d)) = ui.data(|m| m.get_temp::<HoleSizes>(id))
        && v == state.doc_version
        && p == points
    {
        return d;
    }
    let w = &state.world;
    let mut out: Vec<f64> = Vec::new();
    if !points.is_empty() {
        for (name, _) in model::model_entities(w).into_iter().filter(|(_, e)| !model::is_fixture(w, e)) {
            let holes = camcraft_app::operation::holes_of(w, ctx, &camcraft_app::operation::SrcRef::Entity(name)).unwrap_or_default();
            for h in holes.iter().filter(|h| points.iter().any(|p| (p[0] - h.xy.x).hypot(p[1] - h.xy.y) <= 0.01)) {
                let d = 2.0 * h.radius;
                if d.is_finite() && !out.iter().any(|o| (o - d).abs() < 1e-6) {
                    out.push(d);
                }
            }
        }
    }
    out.sort_by(f64::total_cmp);
    ui.data_mut(|m| m.insert_temp(id, (state.doc_version, points.to_vec(), out.clone())));
    out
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
    // A refused plate (Q3) is not taken: the header carries the issue mark,
    // as Work zero does, and the line names no size that is not the stock's.
    if let Some([_, least]) = state.stock_ui.thin.filter(|_| ctx.is_none() || ctx.map(str::to_owned) == setup::active(&state.world)) {
        let u = state.units();
        return (Check::Issue, format!("not taken \u{b7} at least {} {} thick", stock_info::shown_len(least, u), u.suffix()));
    }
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

/// The words of the start holes row: "2 · Ø 4.400" (the diameters of the
/// holes they sit in, where the part has one), "none" without any.
pub(in crate::egui_app) fn holes_words(n: usize, diameters: &[f64], u: units::Unit) -> String {
    if n == 0 {
        return "none".to_owned();
    }
    let sizes: Vec<String> = diameters.iter().map(|d| format!("\u{d8} {}", units::len(*d, u, 3))).collect();
    if sizes.is_empty() { n.to_string() } else { format!("{n} \u{b7} {}", sizes.join(", ")) }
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
        let points = hole_points(state, ctx);
        let asked = holes_words(points.len(), &diameters(ui, state, ctx, &points), u);
        match ctx {
            Some(name) => start_hole_row::row(ui, state, name, &asked),
            None => grammar::value(ui, START_HOLES, &asked),
        }
        // Flow slice 51c on the joined line: Pick under the row of slice 50.
        super::wire_rows::start_holes_row(ui, state, ctx);
        stock_material_row::stock_material_row(ui, state);
    });
}

/// The Stock group's "Advanced" on a wire machine: the place and the turn
/// of the plate, and its delete. The milling quick operations do not apply.
pub(super) fn stock_more(ui: &mut Ui, state: &mut State, _ctx: Option<&str>) {
    stock_page::place_more(ui, state);
}

/// The facts of one wire: "Ø 0.250 · brass".
pub(super) fn wire_facts(t: &Tool, u: units::Unit) -> String {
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
        // Flow slice 51c (Q2): the wire of the setup's Wire Contours is a
        // choice; a new one waits for a confirm that lists the change.
        if wires.is_empty() {
            grammar::value(ui, WIRE, "none yet \u{b7} a Wire Contour chooses one");
        } else {
            super::wire_rows::wire_row(ui, state, ctx, &wires);
        }
        // One wire: its radius stands in for a condition that states none.
        let wire = match wires.as_slice() {
            [(_, Some(t))] => Some(t.diameter),
            _ => None,
        };
        conditions_table::draw(ui, &conditions_table::rows(&conds, wire, u));
        solidcraft_ui_kit::status_line(ui, conditions_table::SOURCE, solidcraft_ui_kit::StatusTone::Dim);
        // Flow slice 52f: the wire and the quality that the Agie post asks for.
        wires.iter().for_each(|(name, _)| super::super::agie_ask::wire_note(ui, state, ctx, name));
        let _ = super::super::agie_ask::draw(ui, state, ctx);
    });
}
