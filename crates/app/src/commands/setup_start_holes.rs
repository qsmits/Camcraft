//! `SetStartHoles` (flow slice 51b, #3183): state, change or clear a
//! setup's start holes (an empty list clears them). Construction refuses
//! an unknown setup, a name that is not a setup, a new tie to a hole that no
//! operation makes ([`crate::start_hole_tie`]), a list that
//! [`crate::setup_start_holes::invalid`] refuses, a new hole without a tie
//! that cuts a finished wall of the part ([`crate::start_hole_room`], flow
//! slice 52h: the one law of the page and MCP) and a no-op, and snapshots
//! the previous list; `apply` / `invert` are pure writes, so undo puts the
//! previous holes back exactly.
//!
//! Provenance: our own design (the `SetSetupWorkholdingRpm` shape, #1031);
//! no vendor implementation inspected.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::model;
use crate::setup_start_holes::{self as store, StartHole};
use crate::start_hole_room::{self, START_HOLE_MM};

/// Write a setup's start holes; an empty list states none.
#[derive(Debug)]
pub struct SetStartHoles {
    setup: String,
    prev: Vec<StartHole>,
    next: Vec<StartHole>,
}

impl SetStartHoles {
    /// The new holes without a tie are [`START_HOLE_MM`] wide.
    pub fn new(world: &World, setup: &str, holes: Vec<StartHole>) -> Result<Self, CommandError> {
        Self::sized(world, setup, holes, START_HOLE_MM)
    }

    /// [`Self::new`] with the diameter, mm, that the new holes without a tie
    /// are judged with. The store keeps no diameter. A tied hole is judged by
    /// the operation that makes it.
    pub fn sized(world: &World, setup: &str, holes: Vec<StartHole>, diameter: f64) -> Result<Self, CommandError> {
        if let Some(why) = store::invalid(&holes) {
            return Err(CommandError::Invalid(format!("setup '{setup}': {why}")));
        }
        let entity = model::find_by_name(world, setup).ok_or_else(|| CommandError::NotFound(setup.to_string()))?;
        if !model::is_setup(world, &entity) {
            return Err(CommandError::Invalid(format!("'{setup}' is not a setup")));
        }
        let prev = store::of_entity(world, &entity);
        // A new tie names a hole that is made; one that broke later stays.
        for (i, hole) in holes.iter().enumerate().filter(|(_, h)| h.made_by.is_some() && !prev.contains(h)) {
            if let Some(Err(why)) = crate::start_hole_tie::made(world, setup, hole) {
                return Err(CommandError::Invalid(format!("setup '{setup}': start hole {}: {why}", i.saturating_add(1))));
            }
        }
        for (i, hole) in holes.iter().enumerate().filter(|(_, h)| h.made_by.is_none() && !prev.contains(h)) {
            if let Some(why) = start_hole_room::refusal(world, Some(setup), hole.at, diameter) {
                return Err(CommandError::Invalid(format!("setup '{setup}': start hole {}: {why}", i.saturating_add(1))));
            }
        }
        if prev == holes {
            return Err(CommandError::Invalid(if holes.is_empty() {
                format!("setup '{setup}' states no start holes")
            } else {
                format!("setup '{setup}' already states these start holes")
            }));
        }
        Ok(Self { setup: setup.to_owned(), prev, next: holes })
    }

    #[must_use]
    pub fn setup(&self) -> &str {
        &self.setup
    }
}

fn write(world: &World, setup: &str, holes: &[StartHole]) {
    if let Some(entity) = model::find_by_name(world, setup) {
        store::set(world, &entity, holes.to_vec());
    }
}

impl Command for SetStartHoles {
    fn apply(&self, world: &World) {
        write(world, &self.setup, &self.next);
    }

    fn invert(&self, world: &World) {
        write(world, &self.setup, &self.prev);
    }
}
