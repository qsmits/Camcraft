//! The vise refits when the part turns in it (owner test, 22 Dec): a quarter
//! turn of the part about Z turns the stock that follows it, and each
//! built-in vise of the setup closes on the turned stock again, standing as
//! it stood (its own quarter turn kept). The turn and the refits are one
//! undo step (the caller batches them). A shank holder that stands under the
//! middle of the stock stays under it (workholding slice 42k); one that the
//! user placed elsewhere is left where it stands, as each other fixture is.
//! Provenance: our own composition of this repo's vise fit (`vise_fit`) and
//! fixture move; holding a part in a vise is public shop practice.

use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError, MoveFixture, SetVise, shank_turn};
use crate::geometry::quat_to_euler;
use crate::schema::Location;
use crate::{fixture, model, vise, vise_fit};

/// The refits of every built-in vise and seated shank holder of `setup` once `turn` (not applied
/// yet) has turned the part: built against the turned world, which `turn`
/// lands and takes back here. Empty when the setup has neither. A
/// vise that cannot hold the turned stock refuses the whole turn by name.
pub fn refits_after(world: &World, setup: Option<&str>, turn: &dyn Command) -> Result<Vec<Box<dyn Command>>, CommandError> {
    let vises: Vec<(String, vise::ViseParams, f64)> = fixture::tagged(world, setup)
        .into_iter()
        .filter_map(|(name, e)| {
            let params = fixture::def_of(world, &e)?.vise?;
            let pose = model::transform_of(world, &e).unwrap_or_default();
            let (_, _, yaw) = quat_to_euler(pose.rot);
            Some((name, params, yaw.to_degrees()))
        })
        .collect();
    let holders: Vec<(String, Location)> = fixture::tagged(world, setup)
        .into_iter()
        .filter_map(|(name, e)| {
            crate::accessory::shank::of(fixture::def_of(world, &e)?.accessory.as_ref()?)?;
            let pose = model::transform_of(world, &e).unwrap_or_default();
            shank_turn::seated(world, setup, &pose).then_some((name, pose))
        })
        .collect();
    if vises.is_empty() && holders.is_empty() {
        return Ok(Vec::new());
    }
    turn.apply(world);
    let built = vises.iter().try_fold(Vec::new(), |mut out: Vec<Box<dyn Command>>, (name, params, yaw)| {
        let quarter = vise::quarter_turn(*yaw).map_err(|_| {
            CommandError::Invalid(format!("'{name}' stands at {yaw:.1} degrees, not a quarter turn: place it again after the turn"))
        })?;
        let (fitted, at) = vise_fit::fit(world, params, setup, f64::from(quarter) * 90.0).map_err(|r| {
            let why = match r {
                vise_fit::FitRefusal::NoStock(m) | vise_fit::FitRefusal::Refused(m) => m,
            };
            CommandError::Invalid(format!("'{name}' cannot hold the turned stock: {why}"))
        })?;
        out.push(Box::new(SetVise::new(world, name, fitted)?));
        out.push(Box::new(MoveFixture::new(world, name, at)?));
        Ok(out)
    });
    let built = built.and_then(|mut out| {
        if !holders.is_empty() {
            let at = shank_turn::seat(world, setup)?;
            for (name, pose) in &holders {
                out.push(Box::new(MoveFixture::new(world, name, Location { pos: at, rot: pose.rot })?));
            }
        }
        Ok(out)
    });
    turn.invert(world);
    built
}

/// The vise closes on the turned stock, as it stands, in the same step.
#[cfg(test)]
mod tests {
    use super::refits_after;
    use crate::commands::{Command, History, InsertVise, SetStock, VisePlacement};
    use crate::schema::Location;
    use crate::stock::StockShape;
    use crate::world::new_world;
    use crate::{fixture, vise};

    fn opening(world: &flecs_ecs::prelude::World) -> Option<f64> {
        let (_, e) = fixture::tagged(world, None).into_iter().next()?;
        fixture::def_of(world, &e)?.vise.map(|v| v.opening)
    }

    #[test]
    fn the_vise_closes_on_the_turned_stock() {
        let world = new_world();
        let mut h = History::default();
        let stock = |dx, dy| SetStock::new(&world, StockShape::Box { dx, dy, dz: 20.0 }, Location::default()).expect("stock");
        h.execute(&world, stock(60.0, 40.0));
        let six = vise::size("6 in").expect("6 in").half_open();
        h.execute(&world, InsertVise::new(&world, &six, None, VisePlacement::FitStock).expect("vise"));
        assert_eq!(opening(&world), Some(40.0));
        // The turned stock: 40 x 60 (the part's quarter turn stands for it).
        let turn = stock(40.0, 60.0);
        let refits = refits_after(&world, None, &turn).expect("refits");
        assert_eq!(opening(&world), Some(40.0), "built without leaving the turn applied");
        assert_eq!(refits.len(), 2, "one opening, one move");
        turn.apply(&world);
        for r in &refits {
            r.apply(&world);
        }
        assert_eq!(opening(&world), Some(60.0), "the jaws close on the turned stock");
        for r in refits.iter().rev() {
            r.invert(&world);
        }
        turn.invert(&world);
        assert_eq!(opening(&world), Some(40.0), "undone exactly");
    }
}
