//! Workholding slice 42k: turn the shank of a placed shank holder in its
//! block to another position of its key. The part is bolted to the shank, so
//! the part and the stock turn with it about Z, while the block stands as it
//! stood: one batch, one undo step. The holder stays under the middle of the
//! stock (`vise_refit::refits_after`, which the part's own turn uses too).
//! It moves no work zero.
//! Provenance: our own composition of this repo's part turn, refit and
//! accessory commands; an indexed shank holder is common shop practice.

use flecs_ecs::prelude::World;

use super::accessory::{SetAccessory, accessory_def};
use crate::accessory::shank::{SEAT_TOL, seat_under};
use crate::accessory::{Accessory, ShankHolder};
use crate::commands::{AlignPartToSetup, BatchCommand, Command, CommandError};
use crate::geometry::{Aabb, Point3};
use crate::model;
use crate::schema::Location;
use crate::setup_stock::{self, Incoming, StockSource};
use crate::setup_turn::TurnPivot;

/// Whether a holder that stands at `pose` is upright, square to the axes or
/// not (its axis along +z).
fn upright(pose: &Location) -> bool {
    let up = crate::geometry::quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, 1.0));
    up.z > 1.0 - 1e-9
}

/// The setup whose stock is what the setups before it leave, when `setup`
/// takes that (`setup_stock`): its own block is not what stands there.
#[must_use]
pub fn takes_incoming(world: &World, setup: Option<&str>) -> Option<String> {
    let name = crate::setup::effective(world, setup)?;
    (setup_stock::effective(world, &name) == Some(StockSource::FromPrevious)).then_some(name)
}

/// The box that measured incoming stock `i` fills.
#[must_use]
pub fn box_of(i: &Incoming) -> Aabb {
    let p = |v: [f64; 3]| Point3::new(v[0], v[1], v[2]);
    Aabb { min: p(i.min), max: p(i.max) }
}

/// Where the shank's end belongs: under the middle of the stock that
/// reaches `setup`, the machined one when the setup takes it. It runs the
/// program simulation then, so a page asks it on an edit, never on a frame.
/// Refused by name without a stock, or when the incoming one is not known:
/// the raw block is never taken for it.
pub fn seat(world: &World, setup: Option<&str>) -> Result<Point3, CommandError> {
    let stock = match takes_incoming(world, setup) {
        Some(name) => setup_stock::incoming(world, &name)
            .map(|i| box_of(&i))
            .map_err(|why| CommandError::Invalid(format!("the stock that reaches '{name}' is not known, so the shank holder has no seat: {why}")))?,
        None => model::stock_world_aabb_for(world, setup)
            .ok_or_else(|| CommandError::Needs(crate::vise_fit::no_stock_message(setup, "the shank holder under")))?,
    };
    seat_under(&stock).map_err(CommandError::Invalid)
}

/// Whether a holder at `pose` stands upright with its shank's end at `at`.
#[must_use]
pub fn stands_at(at: Point3, pose: &Location) -> bool {
    let d = pose.pos - at;
    upright(pose) && [d.x, d.y, d.z].iter().all(|v| v.abs() <= SEAT_TOL)
}

/// Whether the holder at `pose` stands upright under the middle of the
/// stock that reaches `setup` ([`seat`] and its cost).
#[must_use]
pub fn seated(world: &World, setup: Option<&str>, pose: &Location) -> bool {
    seat(world, setup).is_ok_and(|at| stands_at(at, pose))
}

/// The batch that turns the shank of holder `name` to `turn` degrees.
/// Refused by name: no shank holder, a turn that the key does not permit or
/// that the shank stands at, a holder that is not upright under the middle
/// of the stock (the part would not turn about the shank), no setup or no
/// part to turn. Planning writes nothing.
pub fn plan(world: &World, name: &str, turn: u32) -> Result<BatchCommand, CommandError> {
    let def = accessory_def(world, name)?;
    let Some(Accessory::ShankHolder(h)) = def.accessory else {
        return Err(CommandError::Invalid(format!("'{name}' is not a shank holder")));
    };
    if !h.permits(turn) {
        return Err(CommandError::Invalid(format!("'{name}': the key permits {}, not {turn}°", h.turns_words())));
    }
    if turn == h.key_turn {
        return Err(CommandError::Invalid(format!("'{name}': the shank stands at {turn}° already")));
    }
    let setup = def
        .setup
        .or_else(|| crate::setup::active(world))
        .ok_or_else(|| CommandError::Needs(format!("'{name}': a setup, whose part turns with the shank")))?;
    let pose = model::find_by_name(world, name).and_then(|e| model::transform_of(world, &e)).unwrap_or_default();
    if !stands_at(seat(world, Some(&setup))?, &pose) {
        return Err(CommandError::Invalid(format!(
            "'{name}' does not stand upright under the middle of the stock: seat it under the stock first"
        )));
    }
    let by = f64::from((turn + 360 - h.key_turn) % 360);
    let by = if by > 180.0 { by - 360.0 } else { by };
    let part = AlignPartToSetup::turn_by(world, &setup, [0.0, 0.0, by], TurnPivot::PartCentre)?;
    let refits = super::vise_refit::refits_after(world, Some(&setup), &part)?;
    let key = SetAccessory::new(world, name, Accessory::ShankHolder(ShankHolder { key_turn: turn, ..h }))?;
    let mut steps: Vec<Box<dyn Command>> = vec![Box::new(part)];
    steps.extend(refits);
    steps.push(Box::new(key));
    Ok(BatchCommand::new("turn the shank in its holder", steps))
}
