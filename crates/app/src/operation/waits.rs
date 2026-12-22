//! Whether an operation waits for its picks (flow v1 state words, walk 3
//! note). Provenance: our own design notes, flow v1/v2.

use flecs_ecs::prelude::World;

use crate::schema::Operation;

/// The operation waits for its picks: a Drill whose tool fits no hole, or a
/// Contour, Pocket, Slot or Circular with an empty pick list. The generation
/// door refuses it on the `Source` row; the post stays held all the same.
#[must_use]
pub fn waits_for_picks(world: &World, op: &Operation) -> bool {
    super::seed_part::nothing_picked(op).or_else(|| super::seed_model::drill_waits(world, op)).is_some()
}
