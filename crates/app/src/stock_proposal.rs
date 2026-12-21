//! A proposed stock (flow slice 6): the window puts a block around the first
//! model of a new document, so that the user sees a stock at once. Nobody
//! confirmed its size yet, so the stock entity wears `ProposedStock`, and no
//! operation of its setup generates until the user has set or accepted the
//! stock: each path, and so each posted program, starts from a stock that a
//! person stated. Before this module such a setup had no stock at all.
//!
//! Each `SetStock` states the stock, so it takes the mark away; only
//! [`propose`] sets it. A project file keeps the mark and steps to
//! `PROPOSED_STOCK_PROJECT_VERSION`, so an older build refuses the file and
//! never reads the proposal as a stated stock.
//!
//! Provenance: our own design; the fit is `stock_fit`'s.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::SetStock;
use crate::machine::Kind;
use crate::schema::ProposedStock;
use crate::stock_fit::{self, FitKind};
use crate::{model, setup};

/// Is the stock entity `e` a proposal that nobody confirmed?
#[must_use]
pub fn is_proposed(world: &World, e: &Entity) -> bool {
    e.entity_view(world).has(ProposedStock)
}

/// Is the stock of the declared setup a proposal?
#[must_use]
pub fn of_setup(world: &World, declared: Option<&str>) -> bool {
    setup::stock_entity(world, declared).is_some_and(|e| is_proposed(world, &e))
}

/// Write or clear the mark. For `SetStock`, the commands that copy or restore
/// a stock, and the project loader.
pub(crate) fn land_entity(world: &World, e: &Entity, proposed: bool) {
    let view = e.entity_view(world);
    if proposed {
        view.add(ProposedStock);
    } else {
        view.remove(world.component::<ProposedStock>());
    }
}

/// Why an operation of the declared setup cannot generate: its stock is a
/// proposal. `None` when the stock is stated, or there is none (the heights
/// then say what is missing).
#[must_use]
pub fn problem(world: &World, declared: Option<&str>) -> Option<String> {
    of_setup(world, declared).then(|| {
        let whose = setup::effective(world, declared).unwrap_or_else(|| "the setup".to_owned());
        format!("the stock of {whose} is only proposed - check its size, then use it or set it")
    })
}

/// The stock that a setup of a new job starts with: a block around the
/// parts, `margin` on each side, marked as a proposal. `None` where nothing
/// may be proposed: the active setup has a stock, the document has an
/// operation (its input would change), the setup's machine is no mill, or
/// there is no part to measure.
#[must_use]
pub fn propose(world: &World, margin: f64) -> Option<SetStock> {
    let active = setup::active(world);
    let named = model::named_entities(world);
    if setup::stock_entity(world, active.as_deref()).is_some()
        || named.iter().any(|(_, e)| model::is_operation(world, e))
        || crate::part_in_spindle::work_kind(world, active.as_deref()) != Kind::Mill
    {
        return None;
    }
    stock_fit::fit_command(world, FitKind::Box(margin)).ok().map(|(command, _)| command.into_proposal())
}
