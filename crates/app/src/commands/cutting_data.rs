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
use crate::operation::numbers::Cut;
use crate::operation::origins::Number;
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
    /// How many operations have other numbers in the material (`commands::follow` moves them).
    moved: usize,
    kept: Vec<(String, String)>,
}

impl SetWorkMaterial {
    pub fn new(world: &World, next: Option<WorkMaterial>) -> Result<Self, CommandError> {
        let prev = cutting::material_of(world);
        if prev == next {
            return Err(CommandError::Invalid("that workpiece material is already stated".to_owned()));
        }
        let mut tools = Vec::new();
        let (mut moved, mut kept) = (0, Vec::new());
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
            let (moves, line) = follow_material(
                world,
                name,
                &op,
                &Cut { material: prev_in_force, document: prev, ..Cut::of_op(world, &op, &op.tool, &tool) },
                &Cut { material, document: next, ..Cut::of_op(world, &op, &op.tool, &running) },
            )?;
            moved += usize::from(moves);
            kept.extend(line);
        }
        Ok(Self { prev, next, tools, moved, kept })
    }

    /// How many tools and operations the material's rows re-seeded.
    #[must_use]
    pub fn seeded(&self) -> (usize, usize) {
        (self.tools.len(), self.moved)
    }

    /// What it did with the tools and the operations, for the status line.
    #[must_use]
    pub fn said(&self) -> String {
        said(&(if self.tools.is_empty() { String::new() } else { format!("{} tool(s)", self.tools.len()) }), &self.kept)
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
    }

    fn invert(&self, world: &World) {
        for t in self.tools.iter().rev() {
            t.invert(world);
        }
        cutting::material_set(world, self.prev);
    }
}

/// The suggestion, applied: either half may be absent when that number
/// already matches, never both. [`ApplyCuttingData::own`] ("Use suggestion") writes the
/// operation alone, [`ApplyCuttingData::in_tool`] ("Save in the tool") the row of the tool.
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

fn already_runs(world: &World, name: &str, s: &Suggestion) -> CommandError {
    let u = crate::units::of(world);
    CommandError::Invalid(format!("{name} already runs the suggestion ({:.0} rpm, {} {})", s.rpm, crate::units::feed(s.feed, u), u.feed_suffix()))
}

impl ApplyCuttingData {
    /// "Use suggestion": the speed and the feeds of this operation, as numbers that the user
    /// gave. The tool and its other operations keep theirs. A plunge or an entry feed that
    /// somebody typed above the suggested feed comes down to it.
    pub fn own(world: &World, name: &str) -> Result<Self, CommandError> {
        let s = cutting::suggest_own(world, name).map_err(CommandError::Invalid)?;
        let op = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e)).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let tool = crate::tool_change::tool_named(world, &op.tool).ok_or_else(|| CommandError::NotFound(op.tool.clone()))?;
        if s.turning.is_some() && op.spindle_rpm.is_none() {
            return Err(CommandError::Invalid(format!("a turning operation takes its surface speed from {}: save the suggestion in the tool", op.tool)));
        }
        let mut params = op.params.clone();
        let mut stated = vec![crate::operation::numbers::SPEED.to_owned(), "feed".to_owned()];
        if let (Some(plan), Some((feed, plunge))) = (s.turning, crate::cutting_turn::turn_feeds_mut(&mut params)) {
            (*feed, *plunge) = (s.feed, plan.plunge_feed);
        } else if let Some((feed, plunge)) = crate::cutting_hole::hole_feeds_mut(&mut params) {
            (*feed, *plunge) = (s.feed, s.feed);
            stated.push("plunge_feed".to_owned());
        } else {
            *cutting::feed_mut(&mut params).ok_or_else(|| CommandError::Invalid(format!("a {} operation has no milling feed to suggest", op.params.kind())))? = s.feed;
            crate::operation::cut_feeds::each_feed(&mut params, |what, v| {
                if matches!(what, "plunge feed" | "ramp entry feed" | "entry plunge feed") && !crate::operation::numbers::is_given(&op, what) {
                    *v = v.min(s.feed);
                }
            });
        }
        let runs = op.spindle_rpm.unwrap_or_else(|| cutting_rows::rpm_in(world, op.setup.as_deref(), &tool));
        if runs == s.rpm && params == op.params && (op.origins.held_speed || op.spindle_rpm.is_none()) {
            return Err(already_runs(world, name, &s));
        }
        let edit = EditOperationParams::own_suggestion(world, name, params, s.rpm, &stated)?;
        Ok(Self { edit: Some(edit), tool: None, suggestion: s })
    }

    /// "Save in the tool": the suggestion in the row of the tool for the material, and nothing
    /// else. Each operation there follows its tool (`commands::follow`): what nobody typed
    /// takes the new values, what somebody typed stays. A turning operation takes its feeds
    /// here, because they do not follow.
    pub fn in_tool(world: &World, name: &str) -> Result<Self, CommandError> {
        let op = model::find_by_name(world, name).and_then(|e| model::operation_of(world, &e)).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let s = cutting::suggest(world, name).map_err(CommandError::Invalid)?;
        let tool = crate::tool_change::tool_named(world, &op.tool).ok_or_else(|| CommandError::NotFound(op.tool.clone()))?;
        if s.turning.is_some() {
            return if op.spindle_rpm.is_none() { Self::new(world, name) } else { Err(CommandError::Invalid(format!("{name} has its own speed: clear it to save the suggestion in the tool"))) };
        }
        let material = crate::stock_material::in_force(world, op.setup.as_deref());
        let next = cutting_rows::with_row_speed(&with_row_of(&tool, &s), material, s.rpm, Some(s.feed));
        if next == tool {
            return Err(CommandError::Invalid(format!("{} has the suggested values already", op.tool)));
        }
        Ok(Self { edit: None, tool: Some(ChangeTool::judged(world, &op.tool, next, true)?), suggestion: s })
    }

    /// The suggestion in the tool's row and in the operation that runs it, or in the operation
    /// alone where it has its own speed (the answer to an agent).
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let s = cutting::suggest(world, name).map_err(CommandError::Invalid)?;
        let op = model::find_by_name(world, name)
            .and_then(|e| model::operation_of(world, &e))
            .ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let tool = model::find_by_name(world, &op.tool)
            .and_then(|t| model::tool_of(world, &t))
            .ok_or_else(|| CommandError::NotFound(op.tool.clone()))?;
        // The suggestion that a shipped tool starts with goes in the tool's row, and the
        // operation runs that.
        if op.spindle_rpm.is_some() && (!op.origins.held_speed || Cut::of_op(world, &op, &op.tool, &tool).suggests) {
            return Self::own(world, name);
        }
        let mut params = op.params.clone();
        // #8143: S and F together, in the row that `rpm_in` reads for this setup.
        // A material that is stated gets a row of its own: the general
        // values speak for every other material.
        let in_force = crate::stock_material::in_force(world, op.setup.as_deref());
        let from = if in_force == Some(s.material) { with_row_of(&tool, &s) } else { tool.clone() };
        let mut next = cutting_rows::with_row_speed(&from, in_force, s.rpm, Some(s.feed));
        let edit_params = if let Some(plan) = s.turning {
            // #891: a turning op takes the feed AND the plunge at the
            // suggested rpm, and the tool keeps the Vc and feed per rev
            // it now runs (its own max-rpm clamp stays as stated).
            let (feed, plunge) = crate::cutting_turn::turn_feeds_mut(&mut params).ok_or_else(|| {
                CommandError::Invalid(format!("a {} operation has no turning feed to suggest", op.params.kind()))
            })?;
            *feed = s.feed;
            *plunge = plan.plunge_feed;
            next.turning = Some(TurningData { vc: s.vc, feed_per_rev: s.fz, max_rpm: plan.max_rpm });
            (params != op.params).then_some(params)
        } else if s.hole.is_some() {
            // #897: a drill op takes the feed AND the plunge feed its
            // cycles send, at the suggested rpm (the same number).
            let (feed, plunge) = crate::cutting_hole::hole_feeds_mut(&mut params).ok_or_else(|| {
                CommandError::Invalid(format!("a {} operation has no drill feed to suggest", op.params.kind()))
            })?;
            let moved = *feed != s.feed || *plunge != s.feed;
            (*feed, *plunge) = (s.feed, s.feed);
            moved.then_some(params)
        } else {
            let feed = cutting::feed_mut(&mut params).ok_or_else(|| {
                CommandError::Invalid(format!("a {} operation has no milling feed to suggest", op.params.kind()))
            })?;
            let moved = *feed != s.feed;
            *feed = s.feed;
            moved.then_some(params)
        };
        let edit = match (edit_params, op.origins.held_speed) {
            (Some(p), true) => Some(EditOperationParams::with_params_and_spindle_rpm(world, name, p, None, false)?),
            (Some(p), false) => Some(EditOperationParams::new(world, name, p)?),
            (None, true) => Some(EditOperationParams::with_spindle_rpm(world, name, None)?),
            // The other feeds can still have to go with the speed.
            (None, false) if next != tool => Some(EditOperationParams::new(world, name, op.params.clone())?),
            (None, false) => None,
        };
        // Without a speed of its own the operation runs the tool's row: its
        // feed is the tool's too. No other feed goes up with it (`commands::follow`).
        let hole = s.hole.is_some();
        let stated: &[(Number, f64)] = if s.turning.is_some() { &[] } else { &[(Number::Feed, s.feed), (Number::Plunge, s.feed)][..if hole { 2 } else { 1 }] };
        let edit = edit.map(|e| e.suggested(stated)).filter(EditOperationParams::changes);
        // #7569: `judged`, not `new` - the suggestion reads the operation's
        // setup machine, and a hold here would read the active setup's
        // maximum. One machine judges the pair the suggestion states.
        let change = if next == tool { None } else { Some(ChangeTool::judged(world, &op.tool, next, true)?) };
        if edit.is_none() && change.is_none() {
            return Err(already_runs(world, name, &s));
        }
        Ok(Self { edit, tool: change, suggestion: s })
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
