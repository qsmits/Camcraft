//! `RetoolSetupWire` (flow slice 51c, #3183): the wire of a wire EDM setup.
//! One command puts the wire `wire` on every Wire Contour of the setup, in
//! one undo step. Each contour goes through its own tool door
//! (`EditOperationLinks`, the wire gate included), so the Setup home and an
//! agent get the refusals of the operation page. A contour whose condition
//! (or a skim's) states another wire diameter is refused by its name before
//! any door: the machine file says that condition burns with another wire.
//! [`plan`] lists what changes (the wire and the offset of each contour)
//! for the confirm that the page shows before it runs.
//!
//! Provenance: our own design (flow-v2 design 3.3, the wire of a setup;
//! offset = wire radius + spark gap, general wire EDM practice from the
//! machine-tool handbooks). No vendor material consulted.

use flecs_ecs::prelude::World;

use crate::commands::operation::EditOperationLinks;
use crate::commands::{Command, CommandError};
use crate::machine::{Condition, WIRE_MATCH_MM};
use crate::model;
use crate::operation::{OpParams, WireContourOp};

/// What the new wire changes on one Wire Contour.
#[derive(Clone, Debug, PartialEq)]
pub struct WireChange {
    /// The operation.
    pub op: String,
    /// Its wire before, and after.
    pub from: String,
    pub to: String,
    /// The offset of its main cut (wire radius + the condition's gap),
    /// before and after; `None` where the gap or the wire is not stated.
    pub offset_from: Option<f64>,
    pub offset_to: Option<f64>,
}

/// The Wire Contours of the setup `setup` (`None`: every one), in the order
/// of the program: name, tool and parameters.
pub(crate) fn contours(world: &World, setup: Option<&str>) -> Vec<(String, String, WireContourOp)> {
    crate::setup::operation_order(world)
        .into_iter()
        .filter_map(|(name, e)| model::operation_of(world, &e).map(|op| (name, op)))
        .filter(|(_, op)| setup.is_none_or(|s| crate::setup::belongs(world, op.setup.as_deref(), s)))
        .filter_map(|(name, op)| match op.params {
            OpParams::WireContour(p) => Some((name, op.tool, p)),
            _ => None,
        })
        .collect()
}

/// The diameter of the wire tool `name`, when the document has it.
pub(crate) fn diameter(world: &World, name: &str) -> Option<f64> {
    model::find_by_name(world, name).and_then(|e| model::tool_of(world, &e)).map(|t| t.diameter).filter(|d| d.is_finite())
}

/// The machine file's conditions of the setup.
fn conditions(world: &World, setup: Option<&str>) -> Vec<Condition> {
    crate::machine::of_setup(world, setup).1.and_then(|m| m.edm).map(|e| e.conditions).unwrap_or_default()
}

/// The offset of a main cut: wire radius + the condition's gap.
fn offset(conds: &[Condition], id: &str, wire: Option<f64>) -> Option<f64> {
    let gap = conds.iter().find(|c| c.id == id).and_then(|c| c.gap)?;
    wire.map(|d| d * 0.5 + gap)
}

/// What putting the wire `wire` on the setup's Wire Contours changes, one
/// row for each contour that does not have it yet. Refused by name: no
/// such wire, a tool that is no wire, no Wire Contour, every contour on it
/// already, and a contour whose condition states another wire diameter.
pub fn plan(world: &World, setup: Option<&str>, wire: &str) -> Result<Vec<WireChange>, String> {
    let entity = model::find_by_name(world, wire).ok_or_else(|| format!("no tool named '{wire}' in the document"))?;
    let tool = model::tool_of(world, &entity).ok_or_else(|| format!("'{wire}' is not a tool"))?;
    if tool.kind != crate::tools::ToolKind::Wire {
        return Err(format!("'{wire}' is not an EDM wire"));
    }
    if let Some(why) = camcraft_tools::wire::refusal(&tool) {
        return Err(format!("wire '{wire}': {why}"));
    }
    let which = setup.unwrap_or("the document");
    let all = contours(world, setup);
    if all.is_empty() {
        return Err(format!("{which} has no Wire Contour to put the wire on"));
    }
    let conds = conditions(world, setup);
    let mut out = Vec::new();
    for (name, from, op) in all.into_iter().filter(|(_, t, _)| t != wire) {
        let ids = std::iter::once(op.condition.as_str()).chain(op.skims.iter().map(|s| s.condition.as_str()));
        for id in ids {
            if let Some(d) = conds.iter().find(|c| c.id == id).and_then(|c| c.wire_diameter)
                && (d - tool.diameter).abs() > WIRE_MATCH_MM
            {
                return Err(format!(
                    "{name}: its condition {id} states the wire \u{d8} {d} mm, not the \u{d8} {} mm of {wire} - choose another condition first",
                    tool.diameter
                ));
            }
        }
        let offset_from = offset(&conds, &op.condition, diameter(world, &from));
        let offset_to = offset(&conds, &op.condition, Some(tool.diameter));
        out.push(WireChange { op: name, from, to: wire.to_owned(), offset_from, offset_to });
    }
    if out.is_empty() {
        return Err(format!("every Wire Contour of {which} already uses {wire}"));
    }
    Ok(out)
}

/// Put one wire on every Wire Contour of a setup, as one undo step.
pub struct RetoolSetupWire {
    changes: Vec<WireChange>,
    edits: Vec<EditOperationLinks>,
}

impl RetoolSetupWire {
    /// Refused by name as [`plan`] refuses, and as each contour's tool door
    /// refuses (the operation named first).
    pub fn new(world: &World, setup: Option<&str>, wire: &str) -> Result<Self, CommandError> {
        let changes = plan(world, setup, wire).map_err(CommandError::Invalid)?;
        let mut edits = Vec::with_capacity(changes.len());
        for c in &changes {
            let edit = EditOperationLinks::new(world, &c.op, Some(wire), None).map_err(|e| CommandError::Invalid(format!("{}: {e}", c.op)))?;
            edits.push(edit);
        }
        Ok(Self { changes, edits })
    }

    /// What the command changes, one row for each contour.
    #[must_use]
    pub fn changes(&self) -> &[WireChange] {
        &self.changes
    }
}

impl Command for RetoolSetupWire {
    fn apply(&self, world: &World) {
        for e in &self.edits {
            e.apply(world);
        }
    }

    fn invert(&self, world: &World) {
        for e in self.edits.iter().rev() {
            e.invert(world);
        }
    }
}
