//! The write side of the MCP tools (#128). Every change here is a real
//! command executed through the session's History - the same commands
//! the app's panels issue - so `undo` / `redo` walk exactly what the
//! agent did, and every construction-time refusal (bad numbers, a tool
//! the kind cannot cut with, a name taken) comes back as its text.
//!
//! Provenance: our own tool surface over this repo's command layer.

#[path = "rest_patch.rs"]
pub(super) mod rest_patch;

pub(super) use crate::commands::operation::params_patch::merge;
use super::tools::{opt_str, req_str};
use crate::commands::{AddTool, CommandError, CreateOperation, DeleteOperation, EditOperationLinks, HolderPick};
use crate::model;
use crate::operation::{self, KindInfo, OpParams, SrcRef};
use crate::commands::operation::params_patch;
use crate::project;
use crate::script::{inventory, Env};

use serde_json::{json, Map, Value};

fn cmd_err(e: CommandError) -> String {
    e.to_string()
}

/// The draft every new operation is seeded from - the app's shared seed
/// (`operation::seed_params`, #511), so an agent's new op and a clicked
/// one agree.
pub(super) fn seed(kind: usize) -> OpParams {
    operation::seed_params(kind)
}

/// A kind by its label ("Pocket", any case) or its file key ("pocket").
pub(super) fn kind_index(name: &str) -> Result<usize, String> {
    let want = name.trim().to_ascii_lowercase();
    (0..KindInfo::ALL.len())
        .find(|&i| {
            KindInfo::ALL.get(i).is_some_and(|k| k.label.to_ascii_lowercase() == want)
                || super::job::kind_defaults(i).0 == want
        })
        .ok_or_else(|| format!("unknown operation kind '{name}' - see list_operation_types"))
}

/// An operation by its stable key or its display label.
pub(super) fn find_op(env: &Env, name: &str) -> Result<String, String> {
    inventory(env)
        .into_iter()
        .find(|(k, e, _)| k == name || model::operation_label(env.session.world(), k, e) == name)
        .map(|(k, _, _)| k)
        .ok_or_else(|| format!("no operation named '{name}'"))
}

/// Apply a params patch and read the result back as domain params; a
/// 2D Pocket's `rest` group is a typed edit (#5857). The reader is the
/// operation commands' own (`params_patch`, #6883).
pub(super) fn patched(base: &OpParams, patch: &Value) -> Result<OpParams, String> {
    params_patch::patched_with(base, patch, None)
}

pub(super) fn add_tool(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let catalog = opt_str(a, "catalog")?;
    let (default_name, tool) = match (catalog, a.get("definition")) {
        (Some(c), None) => {
            let t = crate::tools::catalog()
                .into_iter()
                .find(|(n, _)| *n == c)
                .map(|(_, t)| t)
                .ok_or_else(|| format!("no catalog tool named '{c}' - see list_tool_catalog"))?;
            (Some(c.to_owned()), t)
        }
        (None, Some(d)) => {
            // #2016: a definition's own holder reference (a tool library
            // file's shape) is not read here; dropping it would land the
            // tool with another holder, so it is refused by name.
            if d.get("holder").is_some_and(|h| !h.is_null()) {
                return Err("bad tool definition: its \"holder\" reference is not read by add_tool - name the library holder in add_tool's own \"holder\" (set_tool_holder sets the gauge length and projection)".into());
            }
            (None, project::tool_from_json(d).map(super::tool_edit::settled).map_err(|e| format!("bad tool definition: {e}"))?)
        }
        _ => return Err("give exactly one of \"catalog\" or \"definition\"".into()),
    };
    let name = match opt_str(a, "name")? {
        Some(n) => n.to_owned(),
        None => default_name.ok_or("\"name\" is required with a definition")?,
    };
    // #828: a stated holder wins ("none" adds it bare); unstated, the
    // tool starts with the active setup's machine's default holder.
    let (pick, from) = match opt_str(a, "holder")? {
        None => (HolderPick::MachineDefault, "machine default"),
        Some(h) if h.trim().eq_ignore_ascii_case("none") => (HolderPick::Bare, "stated"),
        Some(h) => (HolderPick::Named(h.to_owned()), "stated"),
    };
    let mut cmd = AddTool::with_holder(env.session.world(), &name, tool, pick).map_err(cmd_err)?;
    let clamp = if catalog.is_some() { cmd.clamp_to_spindle(env.session.world()) } else { None };
    let (number, holder, note, warning) = (cmd.number(), cmd.holder().map(str::to_owned), cmd.note(), cmd.warning());
    env.session.execute(cmd);
    Ok(json!({
        "tool": name,
        "number": number,
        "posts_as": number,
        "holder": holder,
        "holder_from": holder.as_ref().map(|_| from),
        "note": note,
        "warning": warning,
        "clamp": clamp,
    }))
}

pub(super) fn add_operation(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let kind = kind_index(req_str(a, "kind")?)?;
    // A kind that mounts no library tool (the Wire Contour, #1108) takes
    // none: an absent or empty "tool" is no tool. A tool named anyway
    // goes to the command, which refuses it in its own words.
    let mounts = KindInfo::ALL.get(kind).is_none_or(|k| k.mounts_tool());
    let tool = if mounts { req_str(a, "tool")? } else { opt_str(a, "tool")?.unwrap_or("") };
    let label = KindInfo::ALL.get(kind).map_or("Operation", |k| k.label);
    let name = match opt_str(a, "name")? {
        Some(n) => n.to_owned(),
        // #6882: the one free-name rule, as the UI quick-add's; a fully
        // taken range refuses instead of reusing a taken name.
        None => operation::free_name(env.session.world(), label).ok_or_else(|| format!("no free name for {label}"))?,
    };
    let src = match opt_str(a, "source")? {
        // #8332: a turning kind takes the one part, as the ribbon's does.
        None => operation::seed_source(env.session.world(), seed(kind).kind()),
        Some(s) if s.eq_ignore_ascii_case("stock") => SrcRef::Stock,
        Some(s) => SrcRef::Entity(s.to_owned()),
    };
    let mut params = seed(kind);
    // #6882: the one seed chain, as the UI quick-add applies it; an
    // explicit params patch below still wins. The two front ends state
    // their tool default here too: an agent names its tool, the ribbon
    // picks the newest that fits the kind.
    let found = model::find_by_name(env.session.world(), tool).and_then(|e| model::tool_of(env.session.world(), &e));
    if let Some(t) = &found {
        operation::seed_for_tool(env.session.world(), &mut params, t);
    }
    operation::seed_condition(env.session.world(), tool, &mut params);
    // The heights of a new Face from its part, as the UI quick-add; a request
    // that states one of them states them all.
    let states_depth = a.get("params").is_some_and(|p| ["cut_z", "top_z", "stepdown"].iter().any(|k| p.get(k).is_some()));
    if !states_depth {
        operation::seed_for_part(env.session.world(), crate::setup::active(env.session.world()).as_deref(), &mut params);
    }
    // With no stated holes the lone part is the quick-add source.
    let infer = operation::hole_proposal::list(&params).is_some()
        && !a.get("params").is_some_and(|p| p.get("holes").is_some() || p.get("cross").is_some() || p.get("external") == Some(&Value::Bool(true)));
    let auto = opt_str(a, "source")?.map_or(infer, |s| s.eq_ignore_ascii_case("auto"));
    let src = if auto {
        operation::source_for_new(env.session.world(), crate::setup::active(env.session.world()).as_deref(), found.as_ref(), &mut params)
    } else {
        src
    };
    // #6883: the patch is read and checked by the command's own door.
    let (cmd, proposal) = CreateOperation::proposing_with_tool(env.session.world(), &name, tool, src, params, a.get("params")).map_err(cmd_err)?;
    let after = opt_str(a, "after")?.map(super::program_entry_tools::parse_after).transpose()?;
    let cmd = if auto { cmd.with_proposed_source(env.session.world()) } else { cmd };
    super::program_entry_tools::apply_add(env, cmd, &name, after)?;
    let mut out = json!({ "operation": name, "kind": label, "status": "never" });
    let made = model::find_by_name(env.session.world(), &name).and_then(|e| model::operation_of(env.session.world(), &e));
    if let Some(from) = made.and_then(|o| super::job::values_from(env.session.world(), &o)) {
        out["values_from"] = from;
    }
    if let Some(report) = proposal {
        let message = if let Some(line) = report.threads {
            line
        } else if report.all_made {
            operation::hole_proposal::ALL_MADE.to_owned()
        } else if let Some(d) = report.diameter {
            format!("Proposed {} holes of diameter {d:.3} mm.", report.count)
        } else {
            "No suitable holes found. Pick holes in the view.".to_owned()
        };
        out["hole_proposal"] = json!({"count": report.count, "diameter_mm": report.diameter, "message": message});
    }
    // #5172: the command took the override; report it back.
    if let Some(rpm) = a.get("params").and_then(|p| p.get("spindle_rpm")).and_then(Value::as_f64) {
        out["spindle_rpm"] = json!(rpm);
    }
    if let Some(act) = after {
        out["after"] = json!(act);
    }
    clearance_warning(env, &name, &mut out);
    Ok(out)
}

pub(super) fn edit_operation(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let name = req_str(a, "name")?;
    let key = find_op(env, name)?;
    let after = opt_str(a, "after")?.map(super::program_entry_tools::parse_after).transpose()?;
    let patch = a.get("params");
    if patch.is_none() && after.is_none() {
        return Err("\"params\" or \"after\" is required".into());
    }
    let e = model::find_by_name(env.session.world(), &key).ok_or_else(|| format!("no operation named '{key}'"))?;
    let op = model::operation_of(env.session.world(), &e).ok_or_else(|| format!("'{key}' is not an operation"))?;
    let pcmd = patch
        .map(|p| super::program_entry_tools::build_edit_patch(env, &op.params, name, &key, p))
        .transpose()?;
    super::program_entry_tools::apply_edit(env, pcmd, &key, after)?;
    let updated = model::operation_of(env.session.world(), &e);
    let params = updated.as_ref().map(|o| project::params_to_json(&o.params));
    let mut out = json!({
        "operation": key,
        "spindle_rpm": updated.as_ref().and_then(|o| o.spindle_rpm),
        "params": params,
        "after": updated.as_ref().map(|o| o.after),
    });
    if let Some(from) = updated.as_ref().and_then(|o| super::job::values_from(env.session.world(), o)) {
        out["values_from"] = from;
    }
    // #6123: the same word as get_job (a refusal, `incomplete` with its count).
    super::do_not_touch::put_status(env.session.world(), &e, crate::operation::status_of(env.session.world(), &e), &mut out);
    clearance_warning(env, &key, &mut out);
    Ok(out)
}

/// #2121: a clearance plane set inside raw stock is said when the
/// operation is made or edited (`operation::clearance_in_stock_advice`),
/// as the answer's `warning` - the rapid law holds the post at Generate.
/// #3631: a 2D Pocket whose tool fits nowhere in its region is said too.
pub(super) fn clearance_warning(env: &Env, key: &str, out: &mut Value) {
    let op = model::find_by_name(env.session.world(), key).and_then(|e| model::operation_of(env.session.world(), &e));
    let clearance = op.and_then(|o| operation::clearance_in_stock_advice(env.session.world(), o.setup.as_deref(), &o.src, &o.params, Some(key)));
    let said: Vec<String> = clearance.into_iter().chain(operation::pocket_fit_advice(env.session.world(), key)).collect();
    if !said.is_empty() {
        out["warning"] = json!(said.join("; "));
    }
}

// The app's Detect holes button over MCP (#312) moved to `hole_groups.rs` (#6131).

pub(super) fn delete_operation(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = find_op(env, req_str(a, "name")?)?;
    let cmd = DeleteOperation::new(env.session.world(), &key).map_err(cmd_err)?;
    env.session.execute(cmd);
    Ok(json!({ "deleted": key }))
}

pub(super) fn set_tool(env: &mut Env, a: &Map<String, Value>) -> Result<Value, String> {
    let key = find_op(env, req_str(a, "operation")?)?;
    let tool = req_str(a, "tool")?;
    let cmd = EditOperationLinks::new(env.session.world(), &key, Some(tool), None).map_err(cmd_err)?;
    let kept = cmd.kept().map(str::to_owned);
    env.session.execute(cmd);
    let mut out = json!({ "operation": key, "tool": tool });
    if let Some(kept) = kept {
        out["kept"] = json!(kept);
    }
    clearance_warning(env, &key, &mut out);
    Ok(out)
}

fn history_state(env: &Env) -> Value {
    json!({ "can_undo": env.session.history().can_undo(), "can_redo": env.session.history().can_redo() })
}

pub(super) fn undo(env: &mut Env, _a: &Map<String, Value>) -> Result<Value, String> {
    if !env.session.try_undo()? {
        return Err("nothing to undo".into());
    }
    let mut out = history_state(env);
    out["undone"] = json!(true);
    Ok(out)
}

pub(super) fn redo(env: &mut Env, _a: &Map<String, Value>) -> Result<Value, String> {
    if !env.session.redo() {
        return Err("nothing to redo".into());
    }
    let mut out = history_state(env);
    out["redone"] = json!(true);
    Ok(out)
}
