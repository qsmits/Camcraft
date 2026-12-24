//! The second reading of the stock simulation (#8305, #8681). A setup that takes
//! over a block keeps an own copy of it, and that copy does not follow the block.
//! The checks read the block of the source. Where a copy is not that block, the
//! simulation runs once more with the copies, and what it finds stops the post
//! too: a program that the copy refuses does not pass because the block changed.
//! Provenance: our own rule over our own simulation.

use flecs_ecs::prelude::World;

use crate::setup_stock_standing::{any_old_copy, with_old_copies};

/// What the simulation finds with the old copies and not without them (`known`).
pub(super) fn sim_problems(world: &World, known: &[String]) -> Vec<String> {
    if !any_old_copy(world) {
        return Vec::new();
    }
    let found = with_old_copies(|| {
        let mut found = Vec::new();
        super::sim_clause_impl::push_sim_clause(world, &mut found);
        found
    });
    found.into_iter().filter(|p| !known.contains(p)).map(|p| format!("{p} - {OLD_COPY}")).collect()
}

/// What the user can do about a finding of the second reading.
const OLD_COPY: &str = "this is read with the copy of the stock that a setup kept when it was made, and the stock of the setup before it was changed since: \
     state the stock of that setup again, or change the stock back";
