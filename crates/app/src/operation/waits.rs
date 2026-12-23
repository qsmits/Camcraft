//! Whether an operation waits for its picks (flow v1 state words, walk 3
//! note). Provenance: our own design notes, flow v1/v2.

use crate::schema::Operation;

/// The operation waits for its picks: a Drill, Bore or Thread without a hole, or a
/// Contour, Pocket, Slot or Circular with an empty pick list. The generation
/// door refuses it on the `Source` row; the post stays held all the same.
///
/// Read for each operation in each frame, so it reads the stored lists only.
/// The words of the refusal (`seed_model::holes_wait`) read the holes of the
/// part, which takes seconds on a large one: they are for the door.
#[must_use]
pub fn waits_for_picks(op: &Operation) -> bool {
    super::seed_part::nothing_picked(op).is_some() || super::seed_model::holes_are_empty(op)
}
