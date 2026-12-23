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
use crate::geometry::Point3;
use crate::held_stock;
use crate::model;
use crate::schema::Location;
use crate::shank_stock::{Over, Own};
use crate::setup_turn::TurnPivot;

/// Whether a holder that stands at `pose` is upright, square to the axes or
/// not (its axis along +z).
pub(crate) fn upright(pose: &Location) -> bool {
    let up = crate::geometry::quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, 1.0));
    up.z > 1.0 - 1e-9
}

/// Where the end of the shank of `h` belongs: under the middle of the stock
/// that `setup` holds, at the face that lies on it. The machined stock when
/// the setup takes that over (`held_stock`, and its cost: never on a frame),
/// else the setup's own (a box, a round bar, a model). Refused by name without
/// a stock, when the machined one is not known (with what to do first), or
/// when nothing of it stands over the shank.
pub fn seat(world: &World, setup: Option<&str>, h: &ShankHolder) -> Result<Point3, CommandError> {
    let unknown = |why| held_stock::to_generate(world, setup).map_or(CommandError::Invalid(why), |(_, first)| CommandError::Needs(first));
    if let Some(held) = held_stock::held(world, setup).map_err(unknown)? {
        return seat_in(&held, h).map_err(CommandError::Invalid);
    }
    let own = Own::of(world, setup)
        .ok_or_else(|| CommandError::Needs(crate::vise_fit::no_stock_message(setup, "the shank holder under")))?;
    seat_in(&own, h).map_err(CommandError::Invalid)
}

/// [`seat`] in `stock`.
pub(crate) fn seat_in(stock: &dyn Over, h: &ShankHolder) -> Result<Point3, String> {
    let mid = seat_under(&stock.whole()?)?;
    let z = face_over(stock, h, mid).ok_or_else(|| {
        format!("nothing of {} stands over a shank in its middle: place the holder by position", stock.said())
    })?;
    Ok(Point3::new(mid.x, mid.y, z))
}

/// The face of `stock` that lies on the end of the shank of `h` at `at` (its
/// X and Y); `None` when nothing stands over it. It reads the square in the
/// round end, so a corner beside the shank is never taken for its seat.
pub(crate) fn face_over(stock: &dyn Over, h: &ShankHolder, at: Point3) -> Option<f64> {
    let r = 0.5 * h.shank_diameter * std::f64::consts::FRAC_1_SQRT_2;
    stock.lowest((at.x - r, at.x + r), (at.y - r, at.y + r))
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
pub fn seated(world: &World, setup: Option<&str>, h: &ShankHolder, pose: &Location) -> bool {
    seat(world, setup, h).is_ok_and(|at| stands_at(at, pose))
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
    if !stands_at(seat(world, Some(&setup), &h)?, &pose) {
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
