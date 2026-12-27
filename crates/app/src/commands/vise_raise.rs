//! The stock raised in a vise: its top stands a typed height over the jaws. A pair
//! of parallels goes under it, or the pair that is there gets the new height, and
//! the vise goes down to suit. One undo step.
//!
//! - **The stock stays where it is.** The part, its work zero and its operations do
//!   not move: the vise and the parallels do.
//! - **One pair for one vise.** Another vise of the setup keeps its own pair.
//! - **The height that the vise floor gives** takes the pair out again.
//! - **Refused by name**: a lower height than on the floor, a grip-jaw vise, a pair
//!   that does not fit between the jaws, other steel under the stock in this vise.
//!
//! Provenance: our own composition of the parallels fit (`accessory`) and the
//! fixture commands; parallels under a part in a vise are public shop practice.

use flecs_ecs::prelude::World;

use super::accessory::fit_under_stock;
use super::vise_refit::{Placed, inside, placed_in};
use crate::accessory::Accessory;
use crate::commands::{BatchCommand, Command, CommandError, DeleteFixture, InsertAccessory, MoveFixture, SetAccessory, AccessoryPlacement};
use crate::held_stock::{self, Plan, TOL};

/// See the module.
pub struct RaiseInVise {
    batch: BatchCommand,
    height: Option<f64>,
    was: Option<f64>,
}

impl RaiseInVise {
    /// Stand the top of the stock of `setup` `above` mm over the jaws of `vise`.
    pub fn new(world: &World, setup: Option<&str>, vise: &str, above: f64) -> Result<Self, CommandError> {
        let placed = placed_in(world, setup);
        let v = placed.iter().find(|p| p.name == vise).ok_or_else(|| CommandError::NotFound(vise.to_owned()))?;
        let refused = |why: &str| CommandError::Invalid(format!("'{vise}': {why}"));
        let p = v.def.vise.as_ref().ok_or_else(|| refused("is not a built-in vise"))?;
        let plan = Plan::of(&v.at).ok_or_else(|| refused("is tilted: stand it upright first"))?;
        let under: Vec<&Placed> = placed.iter().filter(|o| o.name != vise && o.def.accessory.is_some() && inside(p, &v.at, &plan, o)).collect();
        let pair = match under.as_slice() {
            [] => None,
            [one] if matches!(one.def.accessory, Some(Accessory::Parallels { .. })) => Some(*one),
            [other, ..] => return Err(refused(&format!("'{}' stands in it: take it out first", other.name))),
        };
        let Some(pair) = pair else {
            let params = Accessory::default_of("parallels").ok_or_else(|| refused("no parallels are known"))?;
            let to = AccessoryPlacement::UnderStockInVise { vise: vise.to_owned(), above };
            let insert = InsertAccessory::new(world, &params, setup, to)?;
            let height = height_of(insert.params());
            return Ok(Self { batch: BatchCommand::new("raise the stock on parallels", vec![Box::new(insert)]), height, was: None });
        };
        let was = height_of(pair.def.accessory.as_ref());
        // On the floor of the vise again: the pair goes.
        let stock = held_stock::box_to_hold(world, setup, "the vise to").map_err(|e| refused(e.message()))?;
        if p.seat_height() == 0.0 && (above - (stock.max.z - stock.min.z - p.jaw_height)).abs() <= TOL {
            let mut at = v.at;
            at.pos.z = stock.min.z;
            let steps: Vec<Box<dyn Command>> = vec![Box::new(DeleteFixture::new(world, &pair.name)?), Box::new(MoveFixture::locating(world, vise, at)?)];
            return Ok(Self { batch: BatchCommand::new("put the stock on the vise floor", steps), height: None, was });
        }
        let params = pair.def.accessory.as_ref().ok_or_else(|| refused("no parallels stand in it"))?;
        let (fitted, at, lift) = fit_under_stock(world, params, setup, vise, above)?;
        let height = height_of(Some(&fitted));
        let mut steps: Vec<Box<dyn Command>> =
            vec![Box::new(SetAccessory::new(world, &pair.name, fitted)?), Box::new(MoveFixture::locating(world, &pair.name, at)?)];
        if let Some(lift) = lift {
            steps.extend(lift.jaws.map(|j| Box::new(j) as Box<dyn Command>));
            steps.push(Box::new(lift.drop));
        }
        Ok(Self { batch: BatchCommand::new("raise the stock on parallels", steps), height, was })
    }

    /// How high the parallels then are; `None` on the floor of the vise.
    #[must_use]
    pub fn height(&self) -> Option<f64> {
        self.height
    }

    /// How high the parallels were; `None` when the stock lay on the vise floor.
    #[must_use]
    pub fn was(&self) -> Option<f64> {
        self.was
    }
}

fn height_of(a: Option<&Accessory>) -> Option<f64> {
    match a {
        Some(Accessory::Parallels { height, .. }) => Some(*height),
        _ => None,
    }
}

/// The height of the parallels in `vise`; `None` when the stock lies on its floor.
#[must_use]
pub fn parallels_in(world: &World, setup: Option<&str>, vise: &str) -> Option<f64> {
    let placed = placed_in(world, setup);
    let v = placed.iter().find(|p| p.name == vise)?;
    let (p, plan) = (v.def.vise.as_ref()?, Plan::of(&v.at)?);
    placed.iter().filter(|o| inside(p, &v.at, &plan, o)).find_map(|o| height_of(o.def.accessory.as_ref()))
}

impl Command for RaiseInVise {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

#[cfg(test)]
#[path = "vise_raise_tests.rs"]
mod tests;
