//! A mill setup with a stock of its own (`seat_check`): it is judged by the law of
//! a setup that takes over stock, against its own stock as it is. The stock, the
//! part or the steel can change after the steel was placed.
//!
//! - **What cannot be judged is a warning.** The stock is the user's word here, so
//!   a vise that is tilted, or a stock with no exact faces, holds no post.
//! - **Imported fixtures say nothing**: the document knows no seat of them, and
//!   with those alone the setup is not judged.
//! - **A lathe is not judged**: its chuck closes on a bar, by its own checks.
//!
//! Provenance: our own design over `held_stock`.

use flecs_ecs::prelude::World;

use super::{Finding, Level, of_setup};
use crate::machine::Kind;
use crate::{part_in_spindle, setup};

/// The start of each finding that is no judgement.
pub(super) const NOT_JUDGED: &str = "its seat cannot be judged";

/// The findings in setup `name`, which takes over no stock.
pub(super) fn judge(world: &World, name: &str, out: &mut Vec<Finding>) {
    if part_in_spindle::work_kind(world, Some(name)) != Kind::Mill || setup::stock_entity(world, Some(name)).is_none() {
        return;
    }
    let mut found = Vec::new();
    of_setup(world, name.to_owned(), name.to_owned(), &mut found);
    for mut f in found {
        if f.level == Level::Hold && f.what.starts_with(NOT_JUDGED) {
            f.level = Level::Unchecked;
        }
        out.push(f);
    }
}
