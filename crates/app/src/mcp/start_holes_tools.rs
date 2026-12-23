//! The MCP start-hole tools (flow slice 51b, #3183): state, change or
//! clear a setup's start holes (one `SetStartHoles` run through the
//! session History, so `undo` walks it), and read them back. Every
//! refusal is the command's own text, returned as a tool error. A hole
//! set here names no operation that makes it (`made_by` is null).
//!
//! Provenance: our own tool surface over this repo's setup command.

use super::setup_tools::{cmd_err, obj, setup_or_active};
use super::tools::Tool;
use crate::commands::setup_start_holes::SetStartHoles;
use crate::script::{fnum, Env};
use crate::setup_start_holes::{self as store, StartHole};

use serde_json::{json, Map, Value};

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "set_start_holes",
        description: "State a wire EDM setup's start holes: the x, y (mm, part frame) of each hole the wire is threaded through. The list replaces the setup's holes; an empty list clears them. A number that is not finite, or past 100000 mm, is refused by the hole's number; at most 1000 holes. The Wire Contour does not read them yet: it still starts from its own picks. One undo step.",
        schema: s_set,
        run: set_start_holes,
    },
    Tool {
        name: "get_start_holes",
        description: "Read a setup's start holes: each hole's at [x, y] (mm, part frame) and made_by, the operation and its hole [x, y] that make it (null when none is named).",
        schema: s_get,
        run: get_start_holes,
    },
];

fn hole_of(i: usize, v: &Value) -> Result<StartHole, String> {
    let n = i.saturating_add(1);
    let o = v.as_object().ok_or_else(|| format!("start hole {n} must be an object {{\"at\": [x, y]}}, got {v}"))?;
    if let Some(k) = o.keys().find(|k| k.as_str() != "at") {
        return Err(format!("start hole {n}: unknown key \"{k}\" (only \"at\")"));
    }
    let at = o
        .get("at")
        .and_then(Value::as_array)
        .filter(|a| a.len() == 2)
        .ok_or_else(|| format!("start hole {n}: \"at\" must be [x, y] in mm"))?;
    let mut xy = [0.0; 2];
    for (slot, c) in xy.iter_mut().zip(at) {
        *slot = c.as_f64().ok_or_else(|| format!("start hole {n}: \"at\" holds {c}, which is not a number"))?;
    }
    Ok(StartHole { at: xy, made_by: None })
}

fn view(holes: &[StartHole]) -> Value {
    let rows: Vec<Value> = holes
        .iter()
        .map(|h| {
            json!({
                "at": [fnum(h.at[0]), fnum(h.at[1])],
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
    let cmd = SetStartHoles::new(&env.world, &name, holes).map_err(cmd_err)?;
    super::workholding_tools::run(env, cmd);
    Ok(json!({ "setup": name, "holes": view(&store::of(&env.world, &name)) }))
}

fn get_start_holes(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = setup_or_active(env, a)?.ok_or("no setup is declared - add_setup first (start holes belong to a setup)")?;
    Ok(json!({ "setup": name, "holes": view(&store::of(&env.world, &name)) }))
}

fn s_set() -> Value {
    obj(
        json!({
            "holes": {
                "type": "array",
                "description": "Each start hole as {\"at\": [x, y]}, mm in the part frame; an empty list clears them.",
                "items": {
                    "type": "object",
                    "properties": { "at": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 } },
                    "required": ["at"],
                    "additionalProperties": false
                }
            },
            "setup": { "type": "string", "description": "A declared setup; defaults to the active one." }
        }),
        &["holes"],
    )
}

fn s_get() -> Value {
    obj(json!({ "setup": { "type": "string", "description": "A declared setup; defaults to the active one." } }), &[])
}
