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

/// Why an operation of the declared setup can neither generate nor post: the
/// stock that it cuts is a proposal, its own or that of the setup its stock is
/// carried from. `None` when that stock is stated, or there is none (the heights
/// then say what is missing).
#[must_use]
pub fn problem(world: &World, declared: Option<&str>) -> Option<String> {
    let from = crate::setup_stock::effective_stock_setup(world, declared).or_else(|| setup::effective(world, declared));
    of_setup(world, from.as_deref()).then(|| {
        let whose = from.unwrap_or_else(|| "the setup".to_owned());
        format!("the stock of {whose} is only proposed - check its size, then use it or set it")
    })
}

/// The stock that a setup of a new job starts with: a block around the
/// parts, `margin` on each side, or what the setup's machine works from
/// ([`Raw`]), marked as a proposal. `None` where nothing may be proposed: the
/// active setup has a stock, the document has an operation (its input would
/// change), the setup's machine is no mill, no lathe and no wire EDM, or there
/// is no part to measure.
#[must_use]
pub fn propose(world: &World, margin: f64) -> Option<SetStock> {
    let active = setup::active(world);
    let named = model::named_entities(world);
    if setup::stock_entity(world, active.as_deref()).is_some()
        || named.iter().any(|(_, e)| model::is_operation(world, e))
        || !matches!(crate::part_in_spindle::work_kind(world, active.as_deref()), Kind::Mill | Kind::Lathe | Kind::WireEdm)
    {
        return None;
    }
    stock_fit::fit_command(world, Raw::of(world, active.as_deref()).fit(margin)).ok().map(|(command, _)| command.into_proposal())
}

/// How much longer the proposed bar of a lathe is at the chuck side, mm: the
/// length to clamp (owner, 23 Dec). The Stock group has it as a field.
pub const CLAMP: f64 = 25.0;

/// What a machine works from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Raw {
    /// A block with the margin on each side.
    Block,
    /// A lathe: a round bar about the parts along Z, [`CLAMP`] longer at the
    /// chuck side.
    Bar,
    /// A wire EDM: a plate as thick as the part, which lies on the frame. A
    /// margin under it stood below the lower guide, and the post refused.
    Plate,
}

impl Raw {
    fn of(world: &World, declared: Option<&str>) -> Self {
        match crate::part_in_spindle::work_kind(world, declared) {
            Kind::Lathe => Raw::Bar,
            Kind::WireEdm => Raw::Plate,
            _ => Raw::Block,
        }
    }

    fn fit(self, margin: f64) -> FitKind {
        match self {
            Raw::Block => FitKind::Box(margin),
            Raw::Bar => FitKind::Bar { margin, clamp: CLAMP },
            Raw::Plate => FitKind::Sides([margin, margin, margin, margin, 0.0, 0.0]),
        }
    }
}

/// The room of a proposal: a block's six sides, or a bar's allowance and its
/// length to clamp.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Room {
    Sides([f64; 6]),
    Bar { margin: f64, clamp: f64 },
}

impl Room {
    /// The margin that the proposal was laid with: the sides carry it for
    /// each [`Raw`].
    fn margin(self) -> f64 {
        match self {
            Room::Sides(room) => room[0],
            Room::Bar { margin, .. } => margin,
        }
    }
}

/// The room that a proposal leaves around the parts of its setup, those
/// parts, and what the setup works from: what [`follow`] keeps, and what it
/// compares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fitted {
    parts: Aabb,
    room: Room,
    raw: Raw,
}

/// The room of the setup's proposal around its parts.
fn room(world: &World, declared: Option<&str>) -> Option<Room> {
    let e = setup::stock_entity(world, declared)?;
    if matches!(model::stock_def_of(world, &e)?, StockShape::Cylinder { .. }) {
        return stock_fit::bar(world, declared).map(|(margin, clamp)| Room::Bar { margin, clamp });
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
    Some(Fitted { parts, room: room(world, declared)?, raw: Raw::of(world, declared) })
}

/// A proposal follows the parts until somebody states the stock: when they are
/// not where `last` saw them, put the block around them again with the same
/// room. A machine that is chosen meanwhile and works from something else
/// ([`Raw`]) gets that. True when it moved.
///
/// It is no undo step of its own: a proposal is a function of the parts, so an
/// undo that puts a part back puts its proposal back too.
pub fn follow(world: &World, declared: Option<&str>, last: &Fitted) -> bool {
    if !of_setup(world, declared) {
        return false;
    }
    let now = Raw::of(world, declared);
    if stock_fit::part_bounds(world, declared).is_none_or(|parts| parts == last.parts && now == last.raw) {
        return false;
    }
    let kind = match last.room {
        Room::Sides(room) if now == last.raw => FitKind::Sides(room),
        Room::Bar { margin, clamp } if now == last.raw => FitKind::Bar { margin, clamp },
        room => now.fit(room.margin()),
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
