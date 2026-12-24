//! The patch constructors of the operation commands (#6883): a new or an
//! edited operation from a JSON params patch. The patch is read and checked
//! here, so that each front end gets the same refusals by name: an unknown
//! key (the typed round trip) and a stepover that the strategy never reads
//! (#5619). The refusal text is the patch reader's own, with no prefix.
//! `spindle_rpm` (#5172) is split off the patch here: it is the operation's
//! spindle speed override, not a field of the kind's parameters.
//!
//! Provenance: our own command doors over this project's params patch.

use flecs_ecs::prelude::World;
use serde_json::Value;

use super::fields::split_spindle_rpm;
use crate::commands::{AddTool, BatchCommand, Command, CommandError, CreateOperation, EditOperationParams, HolderPick, ReorderOperation};
use crate::model;
use crate::operation::{self, OpParams, SrcRef, hole_proposal};

/// Does the patch name an entry (#3863)?
fn names_entry(patch: &Value) -> bool {
    patch.as_object().is_some_and(|p| p.contains_key("entry"))
}

/// The diameter (mm) of the library tool `tool`, if there is one.
fn tool_diameter(world: &World, tool: &str) -> Option<f64> {
    model::find_by_name(world, tool)
        .and_then(|e| model::tool_of(world, &e))
        .map(|t| t.diameter)
}

/// Does the patch state no parameter field?
fn states_nothing(patch: &Value) -> bool {
    patch.as_object().is_some_and(|p| p.is_empty())
}

/// `patch` over `base`, then the stepover law: both refusals as plain text.
fn read_patch(
    base: &OpParams,
    patch: &Value,
    tool_d: Option<f64>,
) -> Result<OpParams, CommandError> {
    let next = super::patched_with(base, patch, tool_d).map_err(CommandError::Needs)?;
    super::stepover_unread::refuse_unread(&next, patch).map_err(CommandError::Needs)?;
    Ok(next)
}

impl CreateOperation {
    /// Quick add proposes one size. Only a new Drill may take the unique
    /// matching drill. Reamers, taps and boring bars retain their cycles.
    pub fn proposing(
        world: &World, name: &str, tool: &str, src: SrcRef, mut seed: OpParams, patch: Option<&Value>,
    ) -> Result<(BatchCommand, Option<hole_proposal::Summary>), CommandError> {
        let setup = crate::setup::active(world);
        let active = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e));
        let take = if matches!(seed, OpParams::Drill { cycle: crate::drilling::CycleChoice::Auto, .. })
            && patch.is_none()
            && (tool.is_empty() || active.is_some_and(|t| t.kind == crate::tools::ToolKind::Drill))
        {
            hole_proposal::new_drill(world, setup.as_deref(), &src, &seed)
        } else {
            None
        };
        let mut steps: Vec<Box<dyn Command>> = Vec::new();
        let mut notes = Vec::new();
        let mut add = None;
        let selected = match &take {
            Some((key, cutter)) => {
                if model::name_is_free(world, key) {
                    let mut cmd = AddTool::with_holder(world, key, cutter.clone(), HolderPick::MachineDefault)?;
                    notes.extend(cmd.clamp_to_spindle(world));
                    notes.extend(cmd.warning());
                    notes.extend(cmd.note());
                    // Validate against the seeded library definition, then
                    // undo the preview even on refusal (as in FaceToSize).
                    cmd.apply(world);
                    add = Some(cmd);
                }
                operation::seed_for_tool(world, &mut seed, add.as_ref().map_or(cutter, AddTool::definition));
                key.as_str()
            }
            None => tool,
        };
        let proposed = Self::patched(world, name, selected, src, seed, patch, Some(true)).map(|(cmd, report)| {
            // A tap drill goes before its Tap: placed as the user would drag it.
            let holes = hole_proposal::list(&cmd.operation.params).unwrap_or_default();
            let tap = matches!(cmd.operation.params, OpParams::Drill { .. })
                .then(|| hole_proposal::first_tap(world, setup.as_deref(), &cmd.operation.src, holes))
                .flatten()
                .filter(|_| report.is_some());
            let order = tap.and_then(|tap| {
                cmd.apply(world);
                let order = ReorderOperation::new(world, name, &tap, false);
                cmd.invert(world);
                order.ok()
            });
            (cmd, report, order)
        });
        if let Some(cmd) = add {
            cmd.invert(world);
            steps.push(Box::new(cmd));
        }
        let (cmd, mut report, order) = proposed?;
        if let Some(summary) = &mut report {
            summary.tool_taken = take.map(|(key, _)| key);
            summary.tool_note = (!notes.is_empty()).then(|| notes.join(". "));
        }
        steps.push(Box::new(cmd.with_proposed_source(world)));
        if let Some(order) = order {
            steps.push(Box::new(order));
        }
        Ok((BatchCommand::new(format!("Add {name}"), steps), report))
    }

    /// The window's New button and MCP source "auto" both propose the
    /// part's outside. An explicit source keeps its authored ring set.
    #[must_use]
    pub fn with_proposed_source(mut self, world: &World) -> Self {
        self.operation.area.outside_outline_only = matches!(
            (&self.operation.params, &self.operation.src),
            (OpParams::Contour { tilt: None, .. }, SrcRef::Entity(name))
                if model::find_by_name(world, name).is_some_and(|e|
                    model::is_model(world, &e) && crate::sketch::sketch_of(world, &e).is_none())
        );
        self
    }

    /// The same proposal for MCP, which explicitly names its tool.
    pub(crate) fn proposing_with_tool(
        world: &World, name: &str, tool: &str, src: SrcRef, seed: OpParams, patch: Option<&Value>,
    ) -> Result<(Self, Option<hole_proposal::Summary>), CommandError> {
        Self::patched(world, name, tool, src, seed, patch, Some(false))
    }

    /// A new operation from the draft `seed` and an optional params patch
    /// over it. The patch's tool diameter seeds a rest group that is turned
    /// on; a patch that names `entry` keeps it as stated (#3863).
    pub fn with_params_patch(
        world: &World,
        name: &str,
        tool: &str,
        src: SrcRef,
        seed: OpParams,
        patch: Option<&Value>,
    ) -> Result<Self, CommandError> {
        Self::patched(world, name, tool, src, seed, patch, None).map(|(cmd, _)| cmd)
    }

    fn patched(
        world: &World, name: &str, tool: &str, src: SrcRef, seed: OpParams, patch: Option<&Value>, suggest: Option<bool>,
    ) -> Result<(Self, Option<crate::operation::hole_proposal::Summary>), CommandError> {
        use crate::operation::{hole_proposal as proposal, origins::{Number, Origin}};
        if patch.is_none() && (suggest.is_none() || proposal::list(&seed).is_none()) {
            return Self::new(world, name, tool, src, seed).map(|cmd| (cmd, None));
        }
        let (rpm, rest) = match patch {
            Some(p) => split_spindle_rpm(p).map_err(CommandError::Needs)?,
            None => (None, serde_json::json!({})),
        };
        let mut params = if states_nothing(&rest) { seed } else { read_patch(&seed, &rest, tool_diameter(world, tool))? };
        let report = if let Some(taps) = suggest && proposal::list(&params).is_some() && rest.get("holes").is_none() && rest.get("cross").is_none() {
            let cutter = model::find_by_name(world, tool).and_then(|e| model::tool_of(world, &e));
            Some(proposal::propose(world, crate::setup::active(world).as_deref(), &src, cutter.as_ref(), &mut params, taps))
        } else {
            None
        };
        let mut cmd = Self::with_spindle_rpm(world, name, tool, src, params.clone(), rpm.flatten(), names_entry(&rest))?.stating(&rest, &params);
        if report.is_some() {
            cmd.operation.origins.set(Number::Holes, Origin::Given);
        }
        Ok((cmd, report))
    }

    /// The numbers that `patch` names were stated by whoever asked for the
    /// operation: typed, with their value in `params`, also where it is the
    /// tool's number or a start value of the kind. Each creation that takes
    /// fields from outside says so here: equality with a seed proves nothing.
    #[must_use]
    pub fn stating(mut self, patch: &Value, params: &OpParams) -> Self {
        self.operation.origins.name(patch);
        self.operation.origins.restore_typed(&mut self.operation.params, params);
        self
    }
}

impl EditOperationParams {
    /// Edit the operation `key` by a params patch over its current
    /// parameters. Its own tool seeds a rest group that is turned on (#5857).
    pub fn with_params_patch(
        world: &World,
        key: &str,
        patch: &Value,
    ) -> Result<Self, CommandError> {
        let op = model::find_by_name(world, key)
            .and_then(|e| model::operation_of(world, &e))
            .ok_or_else(|| CommandError::NotFound(key.to_owned()))?;
        let (rpm, rest) = split_spindle_rpm(patch).map_err(CommandError::Needs)?;
        // #5172: a patch of only `spindle_rpm` keeps the stamp; any other
        // field goes through the params edit with the override beside it.
        if let Some(next_rpm) = rpm
            && states_nothing(&rest)
        {
            return Self::with_spindle_rpm(world, key, next_rpm);
        }
        let next = read_patch(&op.params, &rest, tool_diameter(world, &op.tool))?;
        let mut cmd = match rpm {
            Some(next_rpm) => Self::with_params_and_spindle_rpm(world, key, next, next_rpm, names_entry(&rest)),
            None => Self::with_named_entry(world, key, next, names_entry(&rest)),
        }?;
        // The wire representation snaps coordinates to its lattice. An
        // unrelated patch is not a user pick even if a centre rounded.
        if rest.get("holes").is_none() && rest.get("cross").is_none() && crate::operation::hole_proposal::automatic(&op) {
            use crate::operation::origins::{Number, Origin};
            cmd.next.origins.set(Number::Holes, Origin::Given);
        }
        cmd.next.origins.name(&rest);
        Ok(cmd)
    }
}
