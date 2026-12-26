//! The frame of the places of an operation, and where its source lies there
//! (#8412). Provenance: our own setup alignment and fixture frame laws.

use flecs_ecs::prelude::World;

use super::bodies::Part;
use super::{source_profiles, tag};
use crate::schema::{Location, Operation};
use crate::setup_align::compose;
use crate::{model, sketch};

/// The frame in which the places of an operation are stated. The turn, the
/// move of the part or of the operation, the paste and the load all ask here.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Frame {
    /// An indexed plane is defined only on the part as modelled
    /// (`setup_align::generation_problem` refuses it under any alignment).
    /// So its origin is a place of the document, and no alignment moves it.
    Document,
    /// The part as the setup holds it.
    Setup,
    /// The top face of the stock. A DXF profile rides the stock and does not
    /// turn with the part (the laws of `sketch`, which takes no tilted plane).
    Stock,
}

impl Frame {
    pub(super) fn of(world: &World, op: &Operation) -> Self {
        if op.params.tilt().is_some() {
            Self::Document
        } else if source_profiles(world, &op.src).is_empty() {
            Self::Setup
        } else {
            Self::Stock
        }
    }
}

/// Where the source of the operation lies in its [`Frame`].
pub(super) fn pose(world: &World, op: &Operation, part: &Part) -> Option<Location> {
    match Frame::of(world, op) {
        Frame::Document => Some(part_pose(world, part, Location::default())),
        Frame::Setup => Some(part_pose(world, part, tag::turn_of(world, op, part))),
        Frame::Stock => {
            let profiles = source_profiles(world, &op.src);
            sketch::find(world, profiles.first()?).and_then(|(e, _)| sketch::world_pose(world, &e))
        }
    }
}

fn part_pose(world: &World, part: &Part, a: Location) -> Location {
    let Part::One(name) = part else { return a };
    model::find_by_name(world, name).and_then(|e| model::transform_of(world, &e)).map_or(a, |p| compose(a, p))
}
