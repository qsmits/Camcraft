//! The MCP start-hole tools (flow slice 51b, #3183): state, change or
//! clear a setup's start holes (one `SetStartHoles` run through the
//! session History, so `undo` walks it), and read them back. Every
//! refusal is the command's own text, returned as a tool error. A hole can
//! name the drilled hole of an earlier setup that makes it (`made_by`, flow
//! slice 50); the read-back says why a tie does not hold any more.
//! Flow slice 51c: the wire of a setup (`RetoolSetupWire`, one undo step).
//!
//! Provenance: our own tool surface over this repo's setup command.

use super::setup_tools::{cmd_err, obj, setup_or_active};
use super::tools::Tool;
use crate::commands::setup_start_holes::SetStartHoles;
use crate::commands::setup_wire::RetoolSetupWire;
use crate::script::{fnum, Env};
use crate::setup_start_holes::{self as store, HoleTie, StartHole};
use crate::start_hole_room::START_HOLE_MM;
use crate::start_hole_tie;

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "set_start_holes",
        description: "State a wire EDM setup's start holes: the x, y (mm, part frame) of each hole the wire is threaded through. The list replaces the setup's holes; an empty list clears them. A number that is not finite, or past 100000 mm, is refused by the hole's number; at most 1000 holes. made_by ties a hole to the hole of a Drill operation in an earlier setup, {\"op\", \"at\"} as get_start_holes lists them in sources; a tie to a hole that is not made is refused by name. A new hole without made_by is refused when a hole of diameter mm (default 1), with the kerf of the wire round it, does not clear each finished wall of the part; the centre of a modeled round hole that is wide enough passes. The diameter is not stored. The Wire Contour still starts from its own picks; one that starts at a tied hole is refused at the post while the tie does not hold. One undo step.",
        schema: s_set,
        run: set_start_holes,
    },
    Tool {
        name: "get_start_holes",
        description: "Read a setup's start holes: each hole's at [x, y] (mm, part frame) and made_by, the operation and its hole [x, y] that make it (null when none is named), and problem, why that tie does not hold (null when it does). sources lists the drilled holes of earlier setups that go through the part: op, label, setup, at, diameter.",
        schema: s_get,
        run: get_start_holes,
    },
    Tool {
        name: "set_setup_wire",
        description: "Put one EDM wire (a wire tool of the document) on every Wire Contour of a wire EDM setup, in one undo step. Refused by name: no such wire, no Wire Contour, every contour on it already, a contour whose condition states another wire diameter, and each contour's own tool door. Returns each changed contour with its wire and main-cut offset (wire radius + gap, mm; null when not stated) before and after.",
        schema: s_wire,
        run: set_setup_wire,
    },
];

fn hole_of(i: usize, v: &Value) -> Result<StartHole, String> {
    let n = i.saturating_add(1);
    let o = v.as_object().ok_or_else(|| format!("start hole {n} must be an object {{\"at\": [x, y]}}, got {v}"))?;
    if let Some(k) = o.keys().find(|k| !matches!(k.as_str(), "at" | "made_by")) {
        return Err(format!("start hole {n}: unknown key \"{k}\" (only \"at\" and \"made_by\")"));
    }
    let made_by = match o.get("made_by") {
        None | Some(Value::Null) => None,
        Some(t) => {
            let op = t.get("op").and_then(Value::as_str).ok_or_else(|| format!("start hole {n}: \"made_by\" must be {{\"op\": name, \"at\": [x, y]}}"))?;
            Some(HoleTie { op: op.to_owned(), at: point(n, t.get("at"))? })
        }
    };
    Ok(StartHole { at: point(n, o.get("at"))?, made_by })
}

fn point(n: usize, v: Option<&Value>) -> Result<[f64; 2], String> {
    let at = v.and_then(Value::as_array).filter(|a| a.len() == 2).ok_or_else(|| format!("start hole {n}: \"at\" must be [x, y] in mm"))?;
    let mut xy = [0.0; 2];
    for (slot, c) in xy.iter_mut().zip(at) {
        *slot = c.as_f64().ok_or_else(|| format!("start hole {n}: \"at\" holds {c}, which is not a number"))?;
    }
    Ok(xy)
}

fn view(env: &Env, setup: &str) -> Value {
    let holes = store::of(&env.world, setup);
    let rows: Vec<Value> = holes
        .iter()
        .map(|h| {
            json!({
                "at": [fnum(h.at[0]), fnum(h.at[1])],
                "problem": start_hole_tie::made(&env.world, setup, h).and_then(Result::err),
                "made_by": h.made_by.as_ref().map(|t| json!({ "op": t.op, "at": [fnum(t.at[0]), fnum(t.at[1])] })),
            })
        })
        .collect();
    Value::Array(rows)
}

fn set_start_holes(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let list = a
        .get("holes")
        .and_then(Value::as_array)
        .ok_or("\"holes\" is required: a list of {\"at\": [x, y]} (an empty list clears them)")?;
    let holes = list.iter().enumerate().map(|(i, v)| hole_of(i, v)).collect::<Result<Vec<_>, _>>()?;
    let name = setup_or_active(env, a)?.ok_or("no setup is declared - add_setup first (start holes belong to a setup)")?;
    let diameter = match a.get("diameter") {
        None | Some(Value::Null) => START_HOLE_MM,
        Some(d) => d.as_f64().ok_or_else(|| format!("\"diameter\" must be a number in mm, got {d}"))?,
    };
    let cmd = SetStartHoles::sized(&env.world, &name, holes, diameter).map_err(cmd_err)?;
    super::workholding_tools::run(env, cmd);
    Ok(json!({ "setup": name, "holes": view(env, &name) }))
}

fn get_start_holes(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = setup_or_active(env, a)?.ok_or("no setup is declared - add_setup first (start holes belong to a setup)")?;
    let sources: Vec<Value> = start_hole_tie::sources(&env.world, &name)
        .into_iter()
        .map(|h| json!({ "op": h.op, "label": h.label, "setup": h.setup, "at": [fnum(h.at[0]), fnum(h.at[1])], "diameter": fnum(h.diameter) }))
        .collect();
    Ok(json!({ "setup": name, "holes": view(env, &name), "sources": sources }))
}

fn set_setup_wire(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let wire = a.get("wire").and_then(Value::as_str).ok_or("\"wire\" is required: the name of a wire tool of the document")?;
    let name = setup_or_active(env, a)?;
    let cmd = RetoolSetupWire::new(&env.world, name.as_deref(), wire).map_err(cmd_err)?;
    let changed: Vec<Value> = cmd
        .changes()
        .iter()
        .map(|c| json!({ "op": c.op, "from": c.from, "to": c.to, "offset_from": c.offset_from.map(fnum), "offset_to": c.offset_to.map(fnum) }))
        .collect();
    super::workholding_tools::run(env, cmd);
    Ok(json!({ "setup": name, "wire": wire, "changed": changed }))
}

fn s_wire() -> Value {
    obj(
        json!({
            "wire": { "type": "string", "description": "The wire tool of the document to put on every Wire Contour of the setup." },
            "setup": { "type": "string", "description": "A declared setup; defaults to the active one." }
        }),
        &["wire"],
    )
}

fn s_set() -> Value {
    obj(
        json!({
            "holes": {
                "type": "array",
                "description": "Each start hole as {\"at\": [x, y]} with an optional made_by, mm in the part frame; an empty list clears them.",
                "items": {
                    "type": "object",
                    "properties": {
                        "at": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 },
                        "made_by": {
                            "type": ["object", "null"],
                            "description": "The drilled hole that makes it, from the sources of get_start_holes.",
                            "properties": {
                                "op": { "type": "string" },
                                "at": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }
                            },
                            "required": ["op", "at"],
                            "additionalProperties": false
                        }
                    },
                    "required": ["at"],
                    "additionalProperties": false
                }
            },
            "diameter": { "type": "number", "description": "The diameter, mm, that the new holes without made_by are judged with against the walls of the part; default 1. Not stored." },
            "setup": { "type": "string", "description": "A declared setup; defaults to the active one." }
        }),
        &["holes"],
    )
}

fn s_get() -> Value {
    obj(json!({ "setup": { "type": "string", "description": "A declared setup; defaults to the active one." } }), &[])
}
