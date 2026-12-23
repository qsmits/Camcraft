//! The stock that a workholding fit closes on in a later setup (#8305): the
//! body that the setup before it leaves, read where steel meets it. A face
//! that is cut off does not carry the part and a side that is cut off does
//! not touch a jaw, so the raw block's box is the wrong thing to stand a
//! vise under once the setup takes over the machined stock.
//!
//! Provenance: our own reading of this repo's program simulation
//! (`stock_sim::carry`); seating a part on its lowest face and closing the
//! jaws on the width between them is plain vise practice (machine-tool
//! handbooks).
//!
//! ## The laws here
//!
//! - **The incoming body, or a refusal by name.** A setup that takes over
//!   the stock never falls back to the raw block ([`held`]).
//! - **Only the program ahead counts.** An operation of this setup or a
//!   later one that is out of date does not make the stock unknown, and a
//!   suppressed one cut nothing.
//! - **The piece with the part is held.** A frame that is cut free is not
//!   between the jaws of the next setup (`piece`).
//! - **Exact faces only.** A body that knows its sides to a grid cell is
//!   refused: a jaw is judged to [`TOL`].
//! - **A film is no material.** A cut that ends exactly on the far face
//!   leaves columns of no height; nothing is held by them ([`TOL`]).
//! - **The jaws close on what stands between them**, not on a wider
//!   section above them ([`Held::faces`]).

use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::geometry::{Aabb, Point3};
use crate::operation::{self, OpStatus};
use crate::setup;
use crate::setup_stock::{self, StockSource};
use crate::stock_sim::{self, Body};
use crate::vise_fit::FitRefusal;

#[path = "held_stock_faces.rs"]
mod faces;
#[path = "held_stock_memo.rs"]
mod memo;
#[path = "held_stock_piece.rs"]
mod piece;
pub use faces::{ALL, Foot, Plan, Range};
pub use memo::clear;

/// Less than this is contact, mm: over the chord error of a contoured wall.
pub const TOL: f64 = 0.02;

/// The stock that a setup takes over from the setups before it.
pub struct Held {
    what: What,
    /// The setup before it.
    pub from: String,
    /// In how many pieces it is; the one with the part is held.
    pub pieces: usize,
}

/// What the program ahead leaves, before a piece of it is chosen.
#[derive(Clone)]
enum Left {
    /// No operation cut it yet: the first block, in this setup's frame.
    Block(Aabb),
    Cut(Arc<Body>),
}

enum What {
    Block(Aabb),
    Cut(Cut),
}

/// A machined body, with the material of each column of the held piece.
struct Cut {
    body: Arc<Body>,
    columns: Vec<Vec<(f64, f64)>>,
}

impl Held {
    /// The box `all` of the stock that `setup` has of its own.
    pub(crate) fn own(setup: String, all: Aabb) -> Self {
        Self { what: What::Block(all), from: setup, pieces: 1 }
    }
}

/// The stock that `declared` takes over; `None` when it starts from a stock
/// of its own (the first setup always does).
///
/// # Errors
/// The stock cannot be carried into the setup, an operation ahead has no
/// current toolpath, or it is in pieces and the one with the part cannot be
/// told: by name, with what to do.
pub fn held(world: &World, declared: Option<&str>) -> Result<Option<Held>, String> {
    let Some((name, from)) = taken(world, declared) else { return Ok(None) };
    let unknown = |why: String| {
        format!("'{name}' takes over the stock that '{from}' leaves, and that stock is not known: {why}")
    };
    let Some((origin, block, _)) = setup_stock::carried_origin_stock(world, Some(&name)) else {
        let why = setup_stock::carry_refusal(world, &name)
            .unwrap_or_else(|| "no setup before it has a stock - set the stock first (Stock page)".into());
        return Err(unknown(why));
    };
    let ops = ahead(world, Some(&origin), &name);
    if let Some(op) = first_open(world, &ops) {
        return Err(unknown(format!("{op} has no current toolpath - generate it first")));
    }
    let read = || {
        let planned = stock_sim::plan_ops(world, &ops)?;
        if planned.is_empty() {
            return Ok(Left::Block(block));
        }
        stock_sim::refuse_unjudged(&planned)?;
        let w = stock_sim::carry::walk(world, &planned, Some(&name), false)?;
        Ok(Left::Cut(Arc::new(w.held.into_carried(world, w.origin.as_deref())?.into_body()?)))
    };
    let left = memo::or_read(memo::key(world, &origin, &name, &ops), read).map_err(unknown)?;
    Ok(Some(match left {
        Left::Block(b) => Held { what: What::Block(b), from, pieces: 1 },
        // A body with no exact history (the field engine, an open stock mesh)
        // knows its side faces to a grid cell: too coarse to seat steel on.
        Left::Cut(body) if !body.has_continuous_history() => {
            return Err(unknown(format!("its side faces are read to {:.3} mm only - give '{name}' its own stock", body.dex.cell)));
        }
        Left::Cut(body) => {
            let (columns, pieces) = piece::of_the_part(world, &name, &from, &body)?;
            Held { what: What::Cut(Cut { body, columns }), from, pieces }
        }
    }))
}

/// The box that a fit of `what` ("the vise to", "the shank holder under")
/// stands on in `declared`: the machined stock when the setup takes that
/// over, else the setup's own block. It runs the program simulation for a
/// machined stock, so a page asks it on an edit, never on a frame.
///
/// # Errors
/// There is no stock, or the machined one is not known: never the raw block
/// in its place.
pub fn box_to_hold(world: &World, declared: Option<&str>, what: &str) -> Result<Aabb, FitRefusal> {
    match held(world, declared).map_err(FitRefusal::Refused)? {
        Some(h) => h.whole().map_err(FitRefusal::Refused),
        None => crate::model::stock_world_aabb_for(world, declared)
            .ok_or_else(|| FitRefusal::NoStock(crate::vise_fit::no_stock_message(declared, what))),
    }
}

/// The box that a mod vise pair `tall` mm high closes on, on a plate whose
/// top stands at `top`.
///
/// # Errors
/// There is no stock, the machined one is not known, or the plate does not
/// stand under it.
pub fn box_on_plate(world: &World, declared: Option<&str>, top: f64, tall: f64) -> Result<Aabb, FitRefusal> {
    let Some(h) = held(world, declared).map_err(FitRefusal::Refused)? else {
        return box_to_hold(world, declared, "the mod vise to");
    };
    let all = h.whole().map_err(FitRefusal::Refused)?;
    let gap = all.min.z - top;
    if gap > TOL {
        return Err(FitRefusal::Refused(format!(
            "what '{}' leaves starts {gap:.3} mm higher than the top of the plate: seat the plate on the stock first",
            h.from
        )));
    }
    let nothing = || FitRefusal::Refused(format!("nothing of what '{}' leaves stands between the jaws", h.from));
    let (x, y) = h.section((top, top + tall)).map_err(FitRefusal::Refused)?.ok_or_else(nothing)?;
    Ok(boxed(x, y, (all.min.z, all.max.z)))
}

/// The stock that an edit of placed steel is judged against: the machined
/// one where it is known, else the setup's own block (more material).
#[must_use]
pub fn box_or_block(world: &World, declared: Option<&str>) -> Option<Aabb> {
    let machined = held(world, declared).ok().flatten().and_then(|h| h.whole().ok());
    machined.or_else(|| crate::model::stock_world_aabb_for(world, declared))
}

/// `x`, `y` and `z` as a box.
#[must_use]
pub fn boxed(x: Range, y: Range, z: Range) -> Aabb {
    Aabb { min: Point3::new(x.0, y.0, z.0), max: Point3::new(x.1, y.1, z.1) }
}

/// The setup and the one before it, when it takes over that one's stock.
#[must_use]
pub fn taken(world: &World, declared: Option<&str>) -> Option<(String, String)> {
    let name = setup::effective(world, declared)?;
    (setup_stock::effective(world, &name) == Some(StockSource::FromPrevious)).then_some(())?;
    let from = setup_stock::previous(world, &name)?;
    Some((name, from))
}

/// The operations of the program from setup `origin` (the first one when it
/// is not known) up to setup `name`.
fn ahead(world: &World, origin: Option<&str>, name: &str) -> crate::active_program::OpList {
    let order = setup::names(world);
    let (first, end) = (setup::rank(&order, origin), setup::rank(&order, Some(name)));
    let mut ops = crate::active_program::active(world);
    ops.retain(|(_, e)| {
        let at = setup::rank(&order, crate::program_entry::effective_setup(world, e).as_deref());
        (first..end).contains(&at)
    });
    ops
}

fn first_open(world: &World, ops: &crate::active_program::OpList) -> Option<String> {
    ops.iter().find(|(_, e)| operation::status_of(world, e) != OpStatus::Ok).map(|(n, _)| n.clone())
}

/// What the user does first, when the stock that `declared` takes over waits
/// for an operation: that operation, and the sentence that says it.
#[must_use]
pub fn to_generate(world: &World, declared: Option<&str>) -> Option<(String, String)> {
    let (name, from) = taken(world, declared)?;
    setup_stock::carried_origin_stock(world, Some(&name))?;
    let op = waits(world, &name)?;
    let say = format!("Generate {op} first: {name} stands on the stock that {from} leaves.");
    Some((op, say))
}

/// The operation ahead with no current toolpath that the stock of `name`
/// waits for. The post holds that operation itself, and names it.
#[must_use]
pub fn waits(world: &World, name: &str) -> Option<String> {
    let origin = setup_stock::carried_origin_stock(world, Some(name)).map(|(o, _, _)| o);
    first_open(world, &ahead(world, origin.as_deref(), name))
}
