//! Drill chuck identification for setup and side-load review, from the document's holder or component stack.

use camcraft_tools::component::{ADAPTIVE_PORT, ComponentKind};
use camcraft_tools::connection_code::ConnectionCode;
use camcraft_tools::holder_library::{Clamp, HolderEntry, HolderRef};
use flecs_ecs::prelude::{Entity, World};

use crate::posting::GateWarning;
use crate::tools::ToolKind;
use crate::{model, tool_assembly};

pub const SIDE_LOAD: &str = "a drill chuck does not hold side load";

pub(super) fn entry(reference: &HolderRef) -> Option<HolderEntry> {
    reference
        .resolve()
        .ok()
        .filter(|e| matches!(e.clamp, Clamp::DrillChuck { .. }))
}

#[must_use]
pub fn on_tool(world: &World, name: &str) -> bool {
    model::find_by_name(world, name)
        .and_then(|tool| super::body_of(world, &tool)?.library)
        .and_then(|r| entry(&r))
        .is_some()
}

/// Identify the jaws by their connection, even after a copy, rename or outline edit.
pub(crate) fn holder(world: &World, tool: &Entity) -> Option<String> {
    let body = super::body_of(world, tool)?;
    if let Some(reference) = body.library {
        entry(&reference)?;
        return Some(format!(
            "{}  GAUGE {} mm  STICK-OUT {} mm",
            reference.entry, reference.gauge_len, reference.projection
        ));
    }
    if body.source != tool_assembly::ASSEMBLY_SOURCE {
        return None;
    }
    let stack = tool_assembly::assembly_of(world, tool)?;
    let table = tool_assembly::components(world);
    stack.0.iter().find_map(|link| {
        let row = table.iter().find(|r| r.component.id() == link.component)?;
        let ComponentKind::AdaptiveItem {
            csw:
                ConnectionCode::DrillChuck {
                    min_shank,
                    max_shank,
                },
            mcs,
        } = row.component.kind()
        else {
            return None;
        };
        let name = row.component.name();
        let gauge = row
            .geometry
            .port(ADAPTIVE_PORT)
            .map_or_else(String::new, |p| format!("  GAUGE {} mm", -p.origin()[2]));
        Some(format!(
            "{name}  {mcs} keyless drill chuck {min_shank}-{max_shank} mm{gauge}"
        ))
    })
}

#[must_use]
pub fn axial(kind: ToolKind) -> bool {
    matches!(
        kind,
        ToolKind::Drill
            | ToolKind::SpotDrill
            | ToolKind::CenterDrill
            | ToolKind::Reamer
            | ToolKind::Tap
            | ToolKind::Counterbore
    )
}

#[must_use]
pub fn side_load(world: &World, entity: &Entity) -> bool {
    let Some(op) = model::operation_of(world, entity).filter(|o| !o.suppressed) else {
        return false;
    };
    let Some(tool) = model::find_by_name(world, &op.tool) else {
        return false;
    };
    model::tool_of(world, &tool).is_some_and(|t| !axial(t.kind)) && holder(world, &tool).is_some()
}

pub(crate) fn warnings(world: &World) -> Vec<GateWarning> {
    crate::active_program::membership(world)
        .active
        .iter()
        .filter(|(_, e)| side_load(world, e))
        .map(|(op, _)| GateWarning {
            op: op.clone(),
            kind: "drill_chuck",
            message: SIDE_LOAD.to_owned(),
        })
        .collect()
}

pub(crate) fn texts(world: &World, ops: Option<&[String]>) -> Vec<String> {
    warnings(world)
        .into_iter()
        .filter(|w| ops.is_none_or(|o| o.contains(&w.op)))
        .map(|w| format!("{}: {}", w.op, w.message))
        .collect()
}

/// Raw components enter via the same steel law as the outline editor.
pub(crate) fn refusal(row: &crate::schema::DocumentComponent) -> Option<String> {
    let kind = row.component.kind();
    if !matches!(
        kind,
        ComponentKind::AdaptiveItem {
            csw: ConnectionCode::DrillChuck { .. },
            ..
        }
    ) {
        return None;
    }
    if row.geometry.body().is_none()
        || row
            .geometry
            .port(ADAPTIVE_PORT)
            .is_none_or(|p| p.origin()[2] >= 0.0)
    {
        return Some("a drill chuck needs a body and a nose below its gauge line".to_owned());
    }
    row.geometry
        .holder_steel(kind, ADAPTIVE_PORT)
        .err()
        .map(|e| e.to_string())
}

/// A tool record may be edited independently of its component definition.
/// Only the jaws directly around the solid see that shank diameter.
pub(crate) fn stack_fit(
    name: &str,
    shank_d: f64,
    stack: &crate::schema::ToolAssembly,
    table: &[crate::schema::DocumentComponent],
) -> Result<(), String> {
    let kind = |link: &crate::schema::AssemblyLink| {
        table.iter().find(|r| r.component.id() == link.component).map(|row| row.component.kind())
    };
    for link in &stack.0 {
        if let Some(parent) = link.mount.as_ref().and_then(|m| stack.0.get(m.parent))
            && let Some(ComponentKind::AdaptiveItem { csw: jaws @ ConnectionCode::DrillChuck { .. }, .. }) = kind(parent)
            && matches!(kind(link), Some(ComponentKind::CuttingItem(camcraft_tools::component::CuttingItem::Solid { .. })))
            && !jaws.takes(&ConnectionCode::Cylindrical { d: shank_d })
        {
            return Err(format!("tool '{name}': {jaws} cannot grip a Ø{shank_d} mm shank"));
        }
    }
    Ok(())
}

pub(crate) fn retained_fit(world: &World, tool: &Entity, name: &str, shank_d: f64) -> Result<(), String> {
    if let Some(stack) = tool_assembly::assembly_of(world, tool) {
        stack_fit(name, shank_d, &stack, &tool_assembly::components(world))?;
    }
    Ok(())
}
