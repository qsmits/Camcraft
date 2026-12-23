//! Workholding library slice 42e: add a saved set-up to a setup in one undo
//! step: the vise fitted to the setup's stock (fixed jaw at the back), then
//! the parallels in it, keeping a chosen pair or a typed projection.
//! The vise drops to suit. Each step is the command the dialogs use
//! (`InsertVise`, `InsertAccessory`); this only plans them in order.
//! Provenance: our own composition (the `vise_turn_place::plan` pattern).

use flecs_ecs::prelude::World;

use crate::commands::{AccessoryPlacement, BatchCommand, Command, CommandError, InsertAccessory, InsertVise, VisePlacement};
use crate::fixture_library::SetupStack;

/// The batch that adds `stack` to `setup`. Refused by name when a step is
/// refused (no stock, a vise that does not open to it, parallels that do
/// not fit). Planning writes nothing.
pub fn plan(world: &World, setup: Option<&str>, stack: &SetupStack) -> Result<BatchCommand, CommandError> {
    stack.check().map_err(CommandError::Invalid)?;
    let vise = InsertVise::new(world, &stack.vise, setup, VisePlacement::FitStock)?;
    let mut steps: Vec<Box<dyn Command>> = Vec::new();
    match (&stack.parallels, stack.above_jaws) {
        (Some(p), Some(above)) => {
            let name = vise.name().to_owned();
            vise.apply(world);
            let placement = if stack.fixed_parallels {
                AccessoryPlacement::FixedParallels { vise: name, above: None }
            } else {
                AccessoryPlacement::UnderStockInVise { vise: name, above }
            };
            let par = InsertAccessory::new(world, p, setup, placement);
            vise.invert(world);
            let par = par.map_err(|e| CommandError::Invalid(format!("the parallels of the set-up do not fit: {e}")))?;
            steps.push(Box::new(vise));
            steps.push(Box::new(par));
        }
        _ => steps.push(Box::new(vise)),
    }
    Ok(BatchCommand::new("add the saved set-up", steps))
}

#[cfg(test)]
#[path = "setup_stack_tests.rs"]
mod tests;
