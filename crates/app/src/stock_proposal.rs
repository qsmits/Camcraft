//! A proposed stock (flow slice 6): the window puts a block around the first
//! model of a new document, so that the user sees a stock at once. Nobody
//! confirmed its size yet, so the stock entity wears `ProposedStock`, and no
//! operation of its setup generates until the user has set or accepted the
//! stock: each path, and so each posted program, starts from a stock that a
//! person stated. Before this module such a setup had no stock at all.
//!
//! While it is a proposal it follows the parts ([`follow`]): an import, a move
//! or a delete puts the block around what is there then.
//!
//! Each `SetStock` states the stock, so it takes the mark away; only
//! [`propose`] sets it. A project file keeps the mark and steps to
//! `PROPOSED_STOCK_PROJECT_VERSION`, so an older build refuses the file and
//! never reads the proposal as a stated stock.
//!
//! Provenance: our own design; the fit is `stock_fit`'s.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::{Command, SetStock};
use crate::geometry::Aabb;
use crate::machine::Kind;
use crate::schema::{Location, ProposedStock};
use crate::stock::StockShape;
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
/// parts, `margin` on each side, or on a lathe a round bar about the parts
/// along the spindle (Z), marked as a proposal. `None` where nothing may be
/// proposed: the active setup has a stock, the document has an operation (its
/// input would change), the setup's machine is no mill and no lathe, or there
/// is no part to measure.
#[must_use]
pub fn propose(world: &World, margin: f64) -> Option<SetStock> {
    let active = setup::active(world);
    let named = model::named_entities(world);
    if setup::stock_entity(world, active.as_deref()).is_some()
        || named.iter().any(|(_, e)| model::is_operation(world, e))
        || !matches!(crate::part_in_spindle::work_kind(world, active.as_deref()), Kind::Mill | Kind::Lathe)
    {
        return None;
    }
    let kind = if bar(world, active.as_deref()) { FitKind::Cylinder(margin) } else { FitKind::Box(margin) };
    stock_fit::fit_command(world, kind).ok().map(|(command, _)| command.into_proposal())
}

/// Does the setup work from bar: is its machine a lathe?
fn bar(world: &World, declared: Option<&str>) -> bool {
    crate::part_in_spindle::work_kind(world, declared) == Kind::Lathe
}

/// The room of a proposal: a block's six sides, or the one allowance of a bar.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Room {
    Sides([f64; 6]),
    Bar(f64),
}

/// The room that a proposal leaves around the parts of its setup, those
/// parts, and if the setup works from bar: what [`follow`] keeps, and what it
/// compares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fitted {
    parts: Aabb,
    room: Room,
    bar: bool,
}

/// The room of the setup's proposal around `parts`. A bar's allowance is read
/// at its lower end, as [`FitKind::Cylinder`] laid it.
fn room(world: &World, declared: Option<&str>, parts: &Aabb) -> Option<Room> {
    let e = setup::stock_entity(world, declared)?;
    if matches!(model::stock_def_of(world, &e)?, StockShape::Cylinder { .. }) {
        let end = parts.min.z - model::stock_world_aabb_for(world, declared)?.min.z;
        let end = (end * 1e6).round() / 1e6 + 0.0;
        return (end.is_finite() && end >= 0.0).then_some(Room::Bar(end));
    }
    stock_fit::sides(world, declared).map(Room::Sides)
}

/// How the proposal of the declared setup stands around its parts now. `None`
/// when the stock is no proposal, there is no part, or the parts are not
/// inside it.
#[must_use]
pub fn fitted(world: &World, declared: Option<&str>) -> Option<Fitted> {
    if !of_setup(world, declared) {
        return None;
    }
    let parts = stock_fit::part_bounds(world, declared)?;
    Some(Fitted { parts, room: room(world, declared, &parts)?, bar: bar(world, declared) })
}

/// A proposal follows the parts until somebody states the stock: when they are
/// not where `last` saw them, put the block around them again with the same
/// room. A lathe that is chosen meanwhile makes it a bar, another machine a
/// block again. True when it moved.
///
/// It is no undo step of its own: a proposal is a function of the parts, so an
/// undo that puts a part back puts its proposal back too.
pub fn follow(world: &World, declared: Option<&str>, last: &Fitted) -> bool {
    if !of_setup(world, declared) {
        return false;
    }
    let now = bar(world, declared);
    if stock_fit::part_bounds(world, declared).is_none_or(|parts| parts == last.parts && now == last.bar) {
        return false;
    }
    let kind = match last.room {
        Room::Sides(room) if now && !last.bar => FitKind::Cylinder(room[0]),
        Room::Sides(room) => FitKind::Sides(room),
        Room::Bar(margin) if last.bar && !now => FitKind::Box(margin),
        Room::Bar(margin) => FitKind::Cylinder(margin),
    };
    let Ok((shape, at)) = stock_fit::fitted(world, declared, kind) else { return false };
    let location = Location { pos: at, ..Location::default() };
    match SetStock::for_declared(world, declared, shape, location) {
        Ok(command) => {
            command.into_proposal().apply(world);
            true
        }
        Err(_) => false,
    }
}
