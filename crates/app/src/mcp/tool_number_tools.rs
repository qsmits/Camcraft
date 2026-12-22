//! The MCP tool-number tool (#730): `set_tool_number` runs the very
//! undoable `SetToolNumber` command the GUI's tool editor queues (one
//! History step) and reports the number the tool posts as.
//!
//! Provenance: our own tool surface over this repo's `SetToolNumber`.

use serde_json::{Map, Value, json};

use super::setup_tools::{cmd_err, obj};
use super::tools::{Tool, opt_str, req_str};
use crate::commands::{SetToolNumber, SetToolNumberOn};
use crate::model;
use crate::script::Env;
use crate::tool_numbers;

pub(super) const TOOLS: &[Tool] = &[Tool {
    name: "set_tool_number",
    description: "Give a document tool its controller number (the T.. / H.. a post writes, which must match the machine's tool table). Returns the tool's own number and the number it posts as (get_job's tool rows show both). One undoable step. Refused by name: an unknown or non-tool name, a number outside 1-99999, null, a number another tool already has on the same machine, and a no-op. With \"setup\" the number counts on the machine of that setup only (each control has its own tool table): the tool keeps its own number on every other machine, and null follows its own number there again.",
    schema,
    run: set_tool_number,
}];

fn schema() -> Value {
    obj(
        json!({
            "tool": { "type": "string", "description": "A document tool's name." },
            "number": { "type": ["integer", "null"], "description": "The tool number, 1-99999; null with \"setup\" only." },
            "setup": { "type": "string", "description": "A setup name: set the number on the machine of this setup only." },
        }),
        &["tool", "number"],
    )
}

fn set_tool_number(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let tool = req_str(a, "tool")?;
    let next = match a.get("number") {
        None => return Err(format!("\"number\" is required: an integer in {}", tool_numbers::RANGE_TEXT)),
        Some(Value::Null) => None,
        Some(v) => {
            let n = v
                .as_u64()
                .ok_or_else(|| format!("\"number\" must be a positive integer in {}", tool_numbers::RANGE_TEXT))?;
            Some(u32::try_from(n).map_err(|_| format!("tool number {n} is out of range - tool numbers run {}", tool_numbers::RANGE_TEXT))?)
        }
    };
    if let Some(setup) = opt_str(a, "setup")? {
        if !crate::setup::exists(&env.world, setup) {
            return Err(format!("'{setup}' is not a setup"));
        }
        let path = crate::setup_mount::machine_of(&env.world, Some(setup)).0;
        let cmd = SetToolNumberOn::new(&env.world, tool, &path, next).map_err(cmd_err)?;
        env.history.execute(&env.world, cmd);
        return Ok(number_view(env, tool));
    }
    let cmd = SetToolNumber::new(&env.world, tool, next).map_err(cmd_err)?;
    env.history.execute(&env.world, cmd);
    Ok(number_view(env, tool))
}

/// The tool's own number, the number it posts as, and the numbers that it has
/// on a machine (absent without one).
pub(super) fn number_view(env: &Env, tool: &str) -> Value {
    let entity = model::find_by_name(&env.world, tool);
    let own = entity.as_ref().and_then(|e| model::tool_number_of(&env.world, e));
    let mut view = json!({ "tool": tool, "number": own, "posts_as": tool_numbers::number_of(&env.world, tool) });
    let on = entity.map(|e| crate::tool_numbers_on::stated(&env.world, &e)).unwrap_or_default();
    if !on.is_empty() {
        view["numbers_on"] = on.into_iter().map(|(machine, number)| json!({ "machine": machine, "number": number })).collect();
    }
    view
}
