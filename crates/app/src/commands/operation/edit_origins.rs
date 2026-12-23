//! Edits of an operation's numbers that no user typed: its tool or its
//! material moved them (`operation::origins`).
//! Provenance: our own commands.

use flecs_ecs::prelude::World;

use super::EditOperationParams;
use crate::commands::CommandError;
use crate::operation::origins::{self, Origin};
use crate::schema::Operation;
use crate::tools::{Tool, WorkMaterial};

/// The material of operation `name` goes from `prev` to `next`: its edit,
/// where a number moves, and the line on numbers that it kept unasked.
/// `running` is the tool as it runs after the change.
pub(in crate::commands) fn follow_material(
    world: &World,
    name: &str,
    op: &Operation,
    (tool, prev): (&Tool, Option<WorkMaterial>),
    (running, next): (&Tool, Option<WorkMaterial>),
    document: Option<WorkMaterial>,
) -> Result<(Option<EditOperationParams>, Option<String>), CommandError> {
    let f = origins::follow(&op.params, op.origins, Some((tool, prev)), (running, next), document);
    let line = origins::unclear_line(name, &f.unclear, crate::units::of(world));
    if f.params == op.params {
        return Ok((None, line));
    }
    let mut edit = EditOperationParams::new(world, name, f.params)?;
    edit.next.origins = f.origins;
    Ok((Some(edit), line))
}

impl EditOperationParams {
    /// The numbers that this edit moves are the tool's, not typed.
    pub(in crate::commands) fn by_tool(mut self) -> Self {
        self.next.origins = self.prev.origins.moved(&self.prev.params, &self.next.params, Origin::Given);
        self
    }
}

/// " - cutting data seeded on 2 operation(s) - Op1: F1200 kept, ...".
pub(in crate::commands) fn said(seeded: &str, kept: &[String]) -> String {
    let mut out = if seeded.is_empty() { String::new() } else { format!(" - cutting data seeded on {seeded}") };
    if !kept.is_empty() {
        out.push_str(" - ");
        out.push_str(&kept.join("; "));
    }
    out
}
