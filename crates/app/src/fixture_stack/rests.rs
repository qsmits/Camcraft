//! Who rests on whom among the fixtures of one setup (#8387), for a step that
//! moves a stack as one: "Seat on the stock" on a vise that stands on a plate.
//!
//! Provenance: our own use of the contact reading of [`super::pair`].

use flecs_ecs::prelude::World;

use super::{Gap, PAIR_BUDGET, Steel, of_setup, pair};
use crate::{fixture, setup};

/// Each two fixtures of the setup, the upper one first, where the upper one
/// rests on the lower one with a level face. `None` when their faces are too
/// many to read: then nobody knows what stands on what.
pub(crate) fn rests(world: &World, declared: Option<&str>) -> Option<Vec<(String, String)>> {
    within(world, declared, PAIR_BUDGET)
}

fn within(
    world: &World,
    declared: Option<&str>,
    mut pairs: usize,
) -> Option<Vec<(String, String)>> {
    let all: Vec<Steel> = fixture::tagged(world, declared)
        .into_iter()
        .filter_map(|(n, e)| Steel::read(world, n, &e))
        .collect();
    let mut out = Vec::new();
    for up in &all {
        for low in all.iter().filter(|low| low.name != up.name) {
            if pair::read(up, low, &mut pairs)?.seat {
                out.push((up.name.clone(), low.name.clone()));
            }
        }
    }
    Some(out)
}

/// The gaps of one setup that nobody confirmed, also before an operation cuts there.
pub(crate) fn open_gaps(world: &World, declared: Option<&str>) -> Vec<Gap> {
    let name = setup::effective(world, declared).unwrap_or_default();
    let mut all = of_setup(world, &name, declared, &mut { PAIR_BUDGET });
    all.retain(|g| !g.confirmed);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{History, ImportModel, TagFixture};
    use crate::geometry::{Point3, cube};
    use crate::world::new_world;

    #[test]
    fn contacts_that_are_not_read_are_not_called_none() {
        let (world, mut h) = (new_world(), History::default());
        for (name, z) in [("Low", 0.0), ("High", 10.0)] {
            h.execute(
                &world,
                ImportModel::from_mesh(
                    name,
                    cube(Point3::new(0.0, 0.0, z), Point3::new(20.0, 20.0, z + 10.0)),
                ),
            );
            h.execute(&world, TagFixture::new(&world, name, None).expect("tag"));
        }
        assert_eq!(
            rests(&world, None),
            Some(vec![("High".to_owned(), "Low".to_owned())])
        );
        assert_eq!(within(&world, None, 1), None);
    }
}
