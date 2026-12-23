//! The machined stocks that a fit read last (#8305). A window asks for it at
//! each edit of a setup that has no operation yet, and the program ahead has
//! not changed then: the sweep is not run again.
//! Provenance: our own design, the content-keyed memo of `rest::carried_cache`.
//!
//! - **Keyed by everything the sweep reads**: the engine, every setup from
//!   the first block to this one (its record and its stock), and every
//!   operation ahead with its record, its tool and both path signatures. An
//!   input with no signature is never kept.
//! - **Bounded, freed with the document** ([`CAP`], [`clear`]).

use std::cell::RefCell;
use std::hash::Hasher;
use std::sync::Arc;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use crate::active_program::OpList;
use crate::stock_sim::Body;
use crate::{model, setup};

/// How many stocks are kept: one for each setup of a usual job.
const CAP: usize = 8;

thread_local! {
    static LAST: RefCell<Vec<(u64, Arc<Body>)>> = const { RefCell::new(Vec::new()) };
}

/// Drop the kept stock (a document replaced or a new world made).
pub fn clear() {
    LAST.with(|l| l.borrow_mut().clear());
}

/// The key of the stock that `ops` leave for `name`, from setup `origin` on.
pub(super) fn key(world: &World, origin: &str, name: &str, ops: &OpList) -> Option<u64> {
    let mut h = std::hash::DefaultHasher::new();
    h.write(format!("{:?}", crate::stock_sim::carry_engine()).as_bytes());
    if name.is_empty() {
        // A document with no declared setup has one stock and nothing ahead.
        crate::operation::write_setup_stock(world, None, &mut h)?;
        return Some(h.finish());
    }
    let order = setup::names(world);
    let span = setup::rank(&order, Some(origin))..=setup::rank(&order, Some(name));
    for s in order.get(span)? {
        h.write(format!("{s:?} {:?}", setup::def_of(world, s)).as_bytes());
        crate::operation::write_setup_stock(world, Some(s), &mut h)?;
    }
    for (n, e) in ops {
        let op = model::operation_of(world, e)?;
        let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t));
        h.write(format!("{n:?} {op:?} {tool:?}").as_bytes());
        let sigs = e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| (t.path_sig(), t.pose_sig()))?;
        h.write_u64(sigs.0);
        h.write_u64(sigs.1);
    }
    Some(h.finish())
}

/// The stock kept under `key`, or `read`'s, kept for the next call.
pub(super) fn or_read(key: Option<u64>, read: impl FnOnce() -> Result<Arc<Body>, String>) -> Result<Arc<Body>, String> {
    let kept = LAST.with(|l| l.borrow().iter().find(|(k, _)| Some(*k) == key).map(|(_, h)| h.clone()));
    if let Some(h) = kept {
        return Ok(h);
    }
    let h = read()?;
    if let Some(k) = key {
        LAST.with(|l| {
            let mut l = l.borrow_mut();
            l.insert(0, (k, h.clone()));
            l.truncate(CAP);
        });
    }
    Ok(h)
}
