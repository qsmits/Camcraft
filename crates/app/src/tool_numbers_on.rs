//! The number of a tool on one machine (flow v2 4.6, D17): each control has
//! its own tool table, so a tool can stand at T3 on the mill and at T12 on the
//! other one. A tool has its own number (`ToolDef::number`), which counts on
//! each machine, until the user states another one for a machine
//! (`SetToolNumberOn`). A document that states none posts as it always did.
//!
//! A machine is known by the path that the setup mounts (`""`: no machine),
//! the identity that the mount, the library and the project file use.
//! Provenance: our own design notes (flow v2 4.6); tool tables for each
//! control are general CNC practice.

use flecs_ecs::core::EntityViewGet; // try_get is not re-exported in prelude (0.2.2)
use flecs_ecs::prelude::*;

use crate::setup_mount::{machine_label, machine_of};
use crate::{model, setup, tool_numbers};

/// The numbers that the user stated for machines, by machine path. Absent on
/// a tool that has its own number everywhere.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct NumbersOn(pub Vec<(String, u32)>);

/// The stated numbers of the tool `entity`.
#[must_use]
pub fn stated(world: &World, entity: &Entity) -> Vec<(String, u32)> {
    entity.entity_view(world).try_get::<&NumbersOn>(|n| n.0.clone()).unwrap_or_default()
}

/// Write the stated numbers of a tool; an empty list takes the record away.
/// For the commands and the project loader only.
pub(crate) fn land(world: &World, entity: &Entity, numbers: Vec<(String, u32)>) {
    let view = entity.entity_view(world);
    if numbers.is_empty() {
        view.remove(NumbersOn::id());
    } else {
        view.set(NumbersOn(numbers));
    }
}

/// Every tool with the number it posts as on the machine `path`.
///
/// # Errors
/// As [`tool_numbers::numbers`].
pub fn numbers(world: &World, path: &str) -> Result<Vec<(String, u32)>, String> {
    let mut all = tool_numbers::numbers(world)?;
    for (name, number) in &mut all {
        if let Some((_, own)) = model::find_by_name(world, name).map(|e| stated(world, &e)).unwrap_or_default().into_iter().find(|(p, _)| p == path) {
            *number = own;
        }
    }
    Ok(all)
}

/// The number that `tool` posts as in the setup context `declared`, on the
/// machine that this setup mounts. `None` for a name that is no tool.
///
/// # Errors
/// As [`tool_numbers::numbers`].
pub fn in_setup(world: &World, declared: Option<&str>, tool: &str) -> Result<Option<u32>, String> {
    let all = numbers(world, &machine_of(world, declared).0)?;
    Ok(all.into_iter().find(|(n, _)| n == tool).map(|(_, t)| t))
}

/// Each number that a tool of the document has anywhere: its own, and the ones
/// stated for a machine. A new tool takes none of them.
///
/// # Errors
/// As [`tool_numbers::numbers`].
pub fn taken(world: &World) -> Result<Vec<u32>, String> {
    let mut all: Vec<u32> = tool_numbers::numbers(world)?.into_iter().map(|(_, n)| n).collect();
    for (_, e) in model::named_entities(world) {
        all.extend(stated(world, &e).into_iter().map(|(_, n)| n));
    }
    Ok(all)
}

/// Every tool number of the document with its tool: the tool's own one, and for
/// a tool with a number on a machine the one it has on each machine that it
/// runs on. For a reader of a program that does not know its machine.
///
/// # Errors
/// As [`tool_numbers::numbers`].
pub fn across(world: &World) -> Result<Vec<(String, u32)>, String> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for (name, own) in tool_numbers::numbers(world)? {
        let on = model::find_by_name(world, &name).map(|e| stated(world, &e)).unwrap_or_default();
        let paths = paths_of(world, &name);
        let own_counts = on.is_empty() || paths.is_empty() || paths.iter().any(|p| !on.iter().any(|(m, _)| m == p));
        // A tool that no operation uses can stand at each of its numbers.
        let there = on.iter().filter(|(m, _)| paths.is_empty() || paths.contains(m)).map(|(_, n)| *n);
        for n in own_counts.then_some(own).into_iter().chain(there) {
            if !out.contains(&(name.clone(), n)) {
                out.push((name.clone(), n));
            }
        }
    }
    Ok(out)
}

/// Why the number `n` names no single tool of a document that states numbers
/// on machines: two tools have it, each on its own machine.
#[must_use]
pub fn two_tools(world: &World, n: u32) -> Option<String> {
    let any = model::named_entities(world).iter().any(|(_, e)| !stated(world, e).is_empty());
    let named: Vec<String> = if any { across(world).ok()?.into_iter().filter(|(_, t)| *t == n).map(|(name, _)| name).collect() } else { Vec::new() };
    (named.len() > 1).then(|| format!("T{n} is '{}' on different machines - state in the tool map which one the program means", named.join("' and '")))
}

/// Each machine that a setup of the document mounts: its path and its name.
#[must_use]
pub fn machines(world: &World) -> Vec<(String, String)> {
    let names = setup::names(world);
    let contexts: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    let mut out: Vec<(String, String)> = Vec::new();
    for ctx in contexts {
        let mount = machine_of(world, ctx);
        if !out.iter().any(|(p, _)| *p == mount.0) {
            let label = machine_label(&mount);
            out.push((mount.0, label));
        }
    }
    out
}

/// The stated numbers of a tool on machines that no setup mounts any more, each
/// with a name for the machine: the shipped one's, else the file's.
#[must_use]
pub fn unused(world: &World, entity: &Entity) -> Vec<(String, String, u32)> {
    let mounted = machines(world);
    let name = |path: &str| {
        let shipped = path.strip_prefix(&crate::posting::builtin_path("")).map(str::to_owned);
        shipped.or_else(|| std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| "no machine".to_owned())
    };
    stated(world, entity).into_iter().filter(|(p, _)| !mounted.iter().any(|(m, _)| m == p)).map(|(p, n)| (name(&p), p, n)).map(|(name, p, n)| (p, name, n)).collect()
}

/// The machine paths that the operations with `tool` run on.
#[must_use]
pub fn paths_of(world: &World, tool: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e).filter(|op| op.tool == tool) else { continue };
        let path = machine_of(world, op.setup.as_deref()).0;
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out
}

/// The other tool that has the number `n` on the machine `path`, where both
/// can stand: a tool that runs on other machines only is no neighbour there.
///
/// # Errors
/// As [`tool_numbers::numbers`].
pub fn owner(world: &World, path: &str, n: u32, but: &str) -> Result<Option<String>, String> {
    let found = numbers(world, path)?.into_iter().filter(|(name, number)| *number == n && name != but).map(|(name, _)| name);
    Ok(found.into_iter().find(|name| {
        let on = paths_of(world, name);
        on.is_empty() || on.iter().any(|p| p == path)
    }))
}
