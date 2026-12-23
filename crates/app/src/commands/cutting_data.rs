//! Cutting-data commands (M13.2): `SetWorkMaterial` states the
//! document's workpiece material (and, #890, seeds the tools' rows for
//! it); `ApplyCuttingData` lands an
//! operation's feeds-and-speeds suggestion as ONE undo unit - the
//! feed through `EditOperationParams`, the spindle speed through
//! `ChangeTool` (the tool's rpm IS the program's spindle word; #7569:
//! built with `judged`, no hold - the suggestion reads the operation's
//! setup machine, so one machine judges the pair). A
//! turning op (#891) also takes its plunge feed, and its tool the
//! surface speed and feed per rev the suggestion read. An operation
//! with its own spindle speed (#5172) takes the suggested rpm as that
//! override and leaves the shared tool untouched.
//!
//! Provenance: our own commands, the theme's snapshot-and-restore law
//! for the singleton and a composite of our own two edit commands for
//! the suggestion; specced from ROADMAP M13.2. Never silent: the
//! suggestion is computed and validated at construction, and a
//! suggestion equal to what the op already runs is refused (no no-ops
//! in the history), so a click is the only way numbers move.

use flecs_ecs::prelude::World;

use crate::commands::operation::{follow_material, said};
use crate::commands::{ChangeTool, Command, CommandError, EditOperationParams};
use crate::cutting::{self, Suggestion};
use crate::cutting_rows;
use crate::model;
use crate::tools::{Tool, TurningData, WorkMaterial};
use camcraft_tools::cutting_rows::CuttingRow;

/// State the document's workpiece material - and (#890) seed it: every
/// tool runs its row in force for the new material (the row naming it,
/// else, #2015, its `Unknown` row) (`ChangeTool`), and every operation
/// takes its tool's seeds for the material in force on its setup -
/// the feed of a row naming it, the row's stepdown / stepover
/// (`EditOperationParams`), all in this one undo step. Numbers no row
/// speaks for stay as they are.
pub struct SetWorkMaterial {
    prev: Option<WorkMaterial>,
    next: Option<WorkMaterial>,
    tools: Vec<ChangeTool>,
    ops: Vec<EditOperationParams>,
    kept: Vec<(String, String)>,
}

impl SetWorkMaterial {
    pub fn new(world: &World, next: Option<WorkMaterial>) -> Result<Self, CommandError> {
        let prev = cutting::material_of(world);
        if prev == next {
            return Err(CommandError::Invalid("that workpiece material is already stated".to_owned()));
        }
        let mut tools = Vec::new();
        let (mut ops, mut kept) = (Vec::new(), Vec::new());
        let named = model::named_entities(world);
        for (name, e) in &named {
            if let Some(t) = model::tool_of(world, e)
                && let Some(seeded) = cutting_rows::seeded_for(&t, next)
            {
                tools.push(ChangeTool::seeding(world, name, seeded)?);
            }
        }
        for (name, e) in &named {
            let Some(op) = model::operation_of(world, e) else { continue };
            let Some(tool) = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)) else {
                continue;
            };
            // #2015: a setup whose stock states its own material keeps
            // that material's row; the rest take the new document one.
            let material = crate::stock_material::of_setup(world, op.setup.as_deref()).or(next);
            let prev_in_force = crate::stock_material::in_force(world, op.setup.as_deref());
            let running = cutting_rows::seeded_for(&tool, next).unwrap_or_else(|| tool.clone());
            let (edit, line) = follow_material(world, name, &op, (&tool, prev_in_force), (&running, material), next)?;
            ops.extend(edit);
            kept.extend(line);
        }
        Ok(Self { prev, next, tools, ops, kept })
    }

    /// How many tools and operations the material's rows re-seeded.
    #[must_use]
    pub fn seeded(&self) -> (usize, usize) {
        (self.tools.len(), self.ops.len())
    }

    /// What it did with the tools and the operations, for the status line.
    #[must_use]
    pub fn said(&self) -> String {
        let (tools, ops) = self.seeded();
        said(&(if tools + ops == 0 { String::new() } else { format!("{tools} tool(s), {ops} operation(s)") }), &self.kept)
    }

    /// Each operation that kept a number, and the words on it.
    #[must_use]
    pub fn kept(&self) -> &[(String, String)] {
        &self.kept
    }
}

impl Command for SetWorkMaterial {
    fn apply(&self, world: &World) {
        cutting::material_set(world, self.next);
        for t in &self.tools {
            t.apply(world);
        }
        for o in &self.ops {
            o.apply(world);
        }
    }

    fn invert(&self, world: &World) {
        for o in self.ops.iter().rev() {
            o.invert(world);
        }
        for t in self.tools.iter().rev() {
            t.invert(world);
        }
        cutting::material_set(world, self.prev);
    }
}

/// The suggestion, applied: either half may be absent when that number
/// already matches, never both.
pub struct ApplyCuttingData {
    edit: Option<EditOperationParams>,
    tool: Option<ChangeTool>,
    suggestion: Suggestion,
}

/// `tool` with a row for the suggestion's material, where it has none (not a
/// turning tool, which states its own surface speed).
fn with_row_of(tool: &Tool, s: &Suggestion) -> Tool {
    let mut next = tool.clone();
    if s.turning.is_none() && !next.cutting.iter().any(|r| r.material == Some(s.material) && !r.is_recipe()) {
        next.cutting.push(CuttingRow::plain(Some(s.material), s.rpm, s.feed));
    }
    next
}

impl ApplyCuttingData {
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let s = cutting::suggest(world, name).map_err(CommandError::Invalid)?;
        let op = model::find_by_name(world, name)
            .and_then(|e| model::operation_of(world, &e))
            .ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let tool = model::find_by_name(world, &op.tool)
            .and_then(|t| model::tool_of(world, &t))
            .ok_or_else(|| CommandError::NotFound(op.tool.clone()))?;
        let mut params = op.params.clone();
        let mut next = tool.clone();
        let override_rpm = crate::cutting_law::typed_rpm(&op).is_some();
        // #8143: the speed the operation runs is its tool's row for the
        // material in force on its setup; the suggestion lands in that row
        // (the tool's own speed is the `Unknown` row's).
        let rpm_now = op.spindle_rpm.unwrap_or_else(|| cutting_rows::rpm_in(world, op.setup.as_deref(), &tool));
        if !override_rpm {
            // S and F together, in the row that `rpm_in` reads for this setup.
            // A material that is stated gets a row of its own: the general
            // values speak for every other material (last review, B13).
            let stated = crate::stock_material::in_force(world, op.setup.as_deref());
            let from = if stated == Some(s.material) { with_row_of(&tool, &s) } else { tool.clone() };
            next = cutting_rows::with_row_speed(&from, stated, s.rpm, Some(s.feed));
        }
        let edit_params = if let Some(plan) = s.turning {
            // #891: a turning op takes the feed AND the plunge at the
            // suggested rpm, and the tool keeps the Vc and feed per rev
            // it now runs (its own max-rpm clamp stays as stated).
            let (feed, plunge) = crate::cutting_turn::turn_feeds_mut(&mut params).ok_or_else(|| {
                CommandError::Invalid(format!("a {} operation has no turning feed to suggest", op.params.kind()))
            })?;
            *feed = s.feed;
            *plunge = plan.plunge_feed;
            // #5172: an operation with its own spindle speed writes
            // nothing to the shared tool - its Vc and feed per rev are
            // the G96 words of every other operation on that tool.
            if !override_rpm {
                next.turning =
                    Some(TurningData { vc: s.vc, feed_per_rev: s.fz, max_rpm: plan.max_rpm });
            }
            (params != op.params).then_some(params)
        } else {
            // #897, #8151 v7 B1 and S4: every feed the program posts - a hole
            // cycle's plunge feed (a chamfer mill in a Drill too), the cut,
            // and the entry feeds at the table's feed without the raise for
            // a thin chip (`suggestion_feeds`).
            let next = crate::suggestion_feeds::with_suggestion(&params, &s).ok_or_else(|| {
                CommandError::Invalid(format!("a {} operation has no milling or drill feed to suggest", op.params.kind()))
            })?;
            (next != params).then_some(next)
        };
        let next_override = if override_rpm && (rpm_now - s.rpm).abs() >= 1e-9 {
            Some(Some(s.rpm))
        } else {
            None
        };
        let edit = match (edit_params, next_override) {
            (Some(p), Some(r)) => Some(EditOperationParams::with_params_and_spindle_rpm(world, name, p, r, false)?),
            (Some(p), None) => Some(EditOperationParams::new(world, name, p)?),
            (None, Some(r)) => Some(EditOperationParams::with_spindle_rpm(world, name, r)?),
            (None, None) => None,
        };
        // #7569: `judged`, not `new` - the suggestion reads the operation's
        // setup machine, and a hold here would read the active setup's
        // maximum. One machine judges the pair the suggestion states.
        let change = if next == tool { None } else { Some(ChangeTool::judged(world, &op.tool, next, true)?) };
        // Without a speed of its own the operation runs the tool's row: its
        // feeds are the row's too, as those of the tool's other operations
        // (`cutting_law`, at `History::execute`).
        let edit = match edit {
            Some(e) if !override_rpm && s.turning.is_none() => {
                let tool = change.as_ref().map_or(&tool, ChangeTool::next);
                Some(EditOperationParams::with_row_of(world, name, e.params().clone(), tool)?).filter(EditOperationParams::moves)
            }
            edit => edit,
        };
        if edit.is_none() && change.is_none() {
            let u = crate::units::of(world);
            return Err(CommandError::Invalid(format!(
                "{name} already runs the suggestion ({:.0} rpm, {} {})",
                s.rpm,
                crate::units::feed(s.feed, u),
                u.feed_suffix()
            )));
        }
        Ok(Self { edit, tool: change, suggestion: s })
    }

    /// "Save in the tool": the suggestion of operation `name` in its tool's
    /// row FOR the material in force, made when the tool has none, so the
    /// tool's general values (every other material) stay. An operation that
    /// runs the suggestion as its own speed keeps its numbers; one without
    /// takes the feeds with the tool, as [`Self::new`].
    pub fn in_tool(world: &World, name: &str) -> Result<Self, CommandError> {
        let s = cutting::suggest(world, name).map_err(CommandError::Invalid)?;
        let op = model::find_by_name(world, name)
            .and_then(|e| model::operation_of(world, &e))
            .ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let tool = model::find_by_name(world, &op.tool)
            .and_then(|t| model::tool_of(world, &t))
            .ok_or_else(|| CommandError::NotFound(op.tool.clone()))?;
        let mut next = cutting_rows::with_row_speed(&with_row_of(&tool, &s), Some(s.material), s.rpm, Some(s.feed));
        if let Some(plan) = s.turning {
            next.turning = Some(TurningData { vc: s.vc, feed_per_rev: s.fz, max_rpm: plan.max_rpm });
        }
        let edit = if crate::cutting_law::typed_rpm(&op).is_some() { None } else { Self::new(world, name).ok().and_then(|c| c.edit) };
        let tool = if next == tool { None } else { Some(ChangeTool::judged(world, &op.tool, next, true)?) };
        if edit.is_none() && tool.is_none() {
            return Err(CommandError::Invalid(format!("tool '{}' has these values for {} already", op.tool, s.material.label())));
        }
        Ok(Self { edit, tool, suggestion: s })
    }

    /// The other operations on the tool whose speed or feeds this step moves:
    /// what the gate of the law will settle, and what posts another speed.
    #[must_use]
    pub fn others_moved(&self, world: &World, name: &str) -> usize {
        let Some(change) = &self.tool else { return 0 };
        crate::operation_tool_usage::users(world, change.name())
            .iter()
            .filter(|n| n.as_str() != name)
            .filter_map(|n| model::find_by_name(world, n).and_then(|e| model::operation_of(world, &e)))
            .filter(|op| crate::cutting_law::moves_with(world, op, change.next()))
            .count()
    }

    /// What was applied, for the status line.
    #[must_use]
    pub fn suggestion(&self) -> &Suggestion {
        &self.suggestion
    }
}

impl Command for ApplyCuttingData {
    fn apply(&self, world: &World) {
        if let Some(e) = &self.edit {
            e.apply(world);
        }
        if let Some(t) = &self.tool {
            t.apply(world);
        }
    }

    fn invert(&self, world: &World) {
        if let Some(t) = &self.tool {
            t.invert(world);
        }
        if let Some(e) = &self.edit {
            e.invert(world);
        }
    }
}
