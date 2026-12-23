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

use crate::accessory::ShankHolder;
use crate::commands::{Command, CommandError, MoveFixture, SetVise, shank_turn};
use crate::geometry::quat_to_euler;
use crate::schema::Location;
use crate::{fixture, model, vise, vise_fit};

/// The refits of every built-in vise and seated shank holder of `setup` once `turn` (not applied
/// yet) has turned the part: built against the turned world, which `turn`
/// lands and takes back here. Empty when the setup has neither, or its stock is not known yet. A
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
    let holders: Vec<(String, ShankHolder, Location)> = fixture::tagged(world, setup)
        .into_iter()
        .filter_map(|(name, e)| {
            let h = *crate::accessory::shank::of(fixture::def_of(world, &e)?.accessory.as_ref()?)?;
            let pose = model::transform_of(world, &e).unwrap_or_default();
            shank_turn::seated(world, setup, &h, &pose).then_some((name, h, pose))
        })
        .collect();
    if vises.is_empty() && holders.is_empty() {
        return Ok(Vec::new());
    }
    turn.apply(world);
    // #8305: a setup is laid out before the one ahead of it is generated. The
    // part turns; the vise stays, and `seat_check` says that its seat is not
    // known yet. The post waits for that operation.
    if crate::held_stock::held(world, setup).is_err() {
        turn.invert(world);
        return Ok(Vec::new());
    }
    let built = vises.iter().try_fold(Vec::new(), |mut out: Vec<Box<dyn Command>>, (name, params, yaw)| {
        let quarter = vise::quarter_turn(*yaw).map_err(|_| {
            CommandError::Invalid(format!("'{name}' stands at {yaw:.1} degrees, not a quarter turn: place it again after the turn"))
        })?;
        let pose = vise_fit::fit(world, params, setup, f64::from(quarter) * 90.0).map_err(|r| {
            let why = match r {
                vise_fit::FitRefusal::NoStock(m) | vise_fit::FitRefusal::Refused(m) => m,
            };
            CommandError::Invalid(format!("'{name}' cannot hold the turned stock: {why}"))
        })?;
        if let Some(pair) = super::accessory::turned_pair(world, setup, name, &pose)? {
            out.push(Box::new(pair));
            return Ok(out);
        }
        let (fitted, at) = pose;
        out.push(Box::new(SetVise::new(world, name, fitted)?));
        out.push(Box::new(MoveFixture::new(world, name, at)?));
        Ok(out)
    });
    let built = built.and_then(|mut out| {
        for (name, h, pose) in &holders {
            let at = shank_turn::seat(world, setup, h)?;
            out.push(Box::new(MoveFixture::new(world, name, Location { pos: at, rot: pose.rot })?));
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

    /// Both sides are laid out first, then generated: the part of Setup2
    /// turns while an operation of Setup1 has no toolpath.
    #[test]
    fn the_part_turns_while_the_setup_before_is_not_generated() {
        use crate::commands::{AddTool, AlignPartToSetup, CreateOperation, CreateSetup, ImportModel};
        use crate::geometry::{Point3, cube};
        use crate::operation::SrcRef;
        use crate::setup_align::AlignPreset;
        let world = new_world();
        let mut h = History::default();
        h.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -20.0, 0.0), Point3::new(30.0, 20.0, 18.0))));
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 }, Location::default()).expect("stock"));
        let (name, tool) = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").expect("tool");
        h.execute(&world, AddTool::new(&world, name, tool).expect("add"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup1"), None).expect("Setup1"));
        h.execute(&world, CreateSetup::new(&world, Some("Setup2"), Some("Setup1")).expect("Setup2"));
        h.execute(&world, AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipX).expect("flip"));
        let six = vise::size("6 in").expect("6 in").half_open();
        h.execute(&world, InsertVise::new(&world, &six, Some("Setup2"), VisePlacement::FitStock).expect("vise"));
        h.execute(&world, crate::commands::ActivateSetup::new(&world, Some("Setup1")).expect("activate"));
        let z = crate::operation::Height::fixed;
        let face = crate::operation::OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), tilt: None, blend_turns: false, blend_radius: None, stepover: 6.0,
            clearance_z: z(40.0), cut_z: z(18.0), top_z: None, stepdown: None, feed: 1200.0, plunge_feed: 300.0, climb: true,
            picks: Default::default(),
        };
        h.execute(&world, CreateOperation::new(&world, "Top", name, SrcRef::Stock, face).expect("op"));
        let turn = AlignPartToSetup::preset(&world, "Setup2", AlignPreset::FlipY).expect("turn");
        assert!(refits_after(&world, Some("Setup2"), &turn).expect("goes through").is_empty());
        let marked = crate::seat_check::findings(&world);
        assert!(marked.len() == 1 && marked[0].what.contains("not known yet"), "{marked:?}");
    }
}
