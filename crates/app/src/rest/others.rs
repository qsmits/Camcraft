//! The places of the program where an operation itself is not cut (#9280, #9299, #9356, #9431).
//!
//! A pattern folder can cut on more than one block. So a place where only an operation ahead of another folder cuts shows that a
//! block can stand there. That is so for an operation with copies of its own, and for one that is cut at its own place only.
//! An operation of another folder that comes later shows its blocks too: they stand from the start of the program ([`shown_outside`]).
//! That goes on in each later setup that carries the stock on: its folders are read back through the turns of the carry (#9356).
//! A setup with its own stock in the same hold moves nothing. What stands there stays, so its folders show their blocks too, and the
//! ones of the setups before it show theirs to it (#9431).
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::{EntityViewGet, World};

use super::across::{Chain, chain_of};
use super::ahead::Ahead;
use super::copies::{Placing, V, back, near, turned, turns_after};
use super::plate::in_one_block;
use crate::stock_sim::CarryTurn;
use crate::stock_sim::carry::{Entry, entry, one_machine};

/// `a` is in the program with a path, so a block can stand at each of its places. `Ahead::cut` is less: it is false too for a tool that
/// gets no credit for what it cut (`credit::of`: a T-slot cutter), and for an operation whose copy 1 is off (#9101).
pub(super) fn shows(world: &World, a: &Ahead) -> bool {
    let posted = || {
        let e = crate::model::find_by_name(world, &a.name)?;
        crate::model::operation_of(world, &e).filter(|op| !op.suppressed)?;
        e.entity_view(world).try_get::<&crate::schema::Toolpath>(|t| !t.path.moves.is_empty())
    };
    a.cut || posted().unwrap_or(false)
}

/// Where the operations ahead of the other folders are, in the frame of the operation: those that `takes` accepts. With each place,
/// is it one of the first setup? No part is narrower there than the uncut block.
pub(super) fn cut_ahead(p: &Placing, chain: &Chain, turns: &[Vec<CarryTurn>], takes: impl Fn(&Ahead) -> bool) -> Vec<(V, bool)> {
    let ops = chain.segments.iter().zip(turns).enumerate().flat_map(|(i, (s, t))| s.ops.iter().map(move |a| (a, t, i == 0)));
    ops.filter(|(a, ..)| takes(a) && !p.with(a)).flat_map(|(a, t, first)| p.places(a).into_iter().map(move |v| (turned(t, v), first))).collect()
}

/// The places of [`cut_ahead`] and of [`shown_outside`] where `name` is not cut itself.
///
/// # Errors
/// As [`chain_of`].
pub(crate) fn places_of_others(world: &World, name: &str, setup: Option<&str>) -> Result<Vec<V>, String> {
    let p = Placing::of_each(world, name);
    if p.no_others() {
        return Ok(Vec::new());
    }
    let chain = chain_of(world, name, setup, false)?;
    let ahead = cut_ahead(&p, &chain, &turns_after(&chain), |a| shows(world, a));
    Ok(elsewhere(&p, ahead.into_iter().map(|(v, _)| v).chain(shown_outside(world, &p, name, &chain)).collect()))
}

/// The places of the other folders that the chain does not have, where `name` is not cut itself, in the frame of `name`: of the
/// operations after it (#9299), in its setup and in each later one that the stock goes on to (#9356), and of the operations in the
/// setups before the chain that this stock comes from (#9431: a chain starts at a setup with its own stock).
/// A block stands from the start of the program, whatever operation shows it. Only the place counts: what a later one cuts is not gone
/// yet. It needs no path: the folder has its places already, and a program is not posted while one of its operations has no path.
///
/// Where the stock is a box of the setup's own, a place on the first block is known and left out here, for each reader and each stamp:
/// so a later folder on one plate makes no operation out of date. For each other stock the reader has the proof. That box can be
/// larger than the block that stands there, so the blocks behind it must agree (#9445).
pub(super) fn shown_outside(world: &World, p: &Placing, name: &str, chain: &Chain) -> Vec<V> {
    if p.no_others() {
        return Vec::new();
    }
    let order = crate::setup::operation_order(world);
    let setup_of = |op: &crate::schema::Operation| crate::setup::effective(world, op.setup.as_deref());
    let Some((at, op)) = order.iter().enumerate().find(|(_, (n, _))| n == name).and_then(|(i, (_, e))| Some((i, crate::model::operation_of(world, e)?))) else {
        return Vec::new();
    };
    let own = setup_of(&op);
    let names = crate::setup::names(world);
    let number = |setup: Option<&str>| names.iter().position(|n| Some(n.as_str()) == setup);
    let start = number(crate::setup::effective(world, chain.origin()).as_deref());
    let mut places = Vec::new();
    // The operations of one setup stand together, so its way is asked one time.
    let mut way = (own.clone(), Some(Vec::new()));
    for (i, (n, e)) in order.iter().enumerate().filter(|(i, _)| *i != at) {
        let shifts = p.places_in_others(n);
        let Some(op) = crate::model::operation_of(world, e).filter(|op| !op.suppressed && !shifts.is_empty()) else { continue };
        let (setup, later) = (setup_of(&op), i > at);
        // The chain has the operations ahead from its first setup on.
        if !later && number(setup.as_deref()).zip(start).is_none_or(|(setup, start)| setup >= start) {
            continue;
        }
        if way.0 != setup {
            let (from, to) = if later { (&own, &setup) } else { (&setup, &own) };
            way = (setup.clone(), stays_on(world, from.as_deref(), to.as_deref()));
        }
        if let Some(turns) = &way.1 {
            let here = |v: V| if later { back(turns, v) } else { turned(turns, v) };
            places.extend(shifts.iter().map(|v| if turns.is_empty() { *v } else { here(*v).map(level) }));
        }
    }
    let own_box = Some(own.as_deref()).filter(|s| !chain.crosses() && !crate::setup_stock::uses_carried_stock(world, *s));
    let plate = own_box.filter(|s| crate::stock_sim::stock_box_xy(world, *s).is_some()).and_then(|s| crate::stock_sim::stock_bounds(world, s));
    // Two boxes that are not one stand at least one box apart along an axis. A turned setup can have its copies along Z of this one.
    let behind = super::BehindClip::of(world, name, own.as_deref());
    let on_the_first = |v: &V| behind.one_block(*v) && plate.is_some_and(|(lo, hi)| in_one_block(*v, [lo.x, hi.x, lo.y, hi.y]) && in_one_block([v[2], 0.0, 0.0], [lo.z, hi.z, 0.0, 1.0]));
    places.retain(|v| !on_the_first(v));
    elsewhere(p, places)
}

/// The turns that the stock takes from setup `from` into the later setup `to`. None where it does not go there: a setup on the way has a
/// new block, or the way is refused.
///
/// The way of the program sim is one step where that gives the same stock ([`crate::stock_sim::route`]). For a setup that is turned back
/// into the hold of `from` that step is a clip, and the stock goes there from setup to setup. So each of the two ways shows the block.
fn stays_on(world: &World, from: Option<&str>, to: Option<&str>) -> Option<Vec<CarryTurn>> {
    turns_through(world, from, &crate::stock_sim::route::route(world, from, to)).or_else(|| {
        let names = crate::setup::names(world);
        let at = |setup: Option<&str>| names.iter().position(|n| Some(n.as_str()) == setup);
        let way: Vec<_> = names.get(at(from)? + 1..=at(to)?)?.iter().cloned().map(Some).collect();
        turns_through(world, from, &way)
    })
}

/// The turns into the setups of `way`, from `own` on. None if the stock does not stay on the table in one of them.
fn turns_through(world: &World, own: Option<&str>, way: &[Option<String>]) -> Option<Vec<CarryTurn>> {
    let from = std::iter::once(own).chain(way.iter().map(Option::as_deref));
    let mut turns = Vec::new();
    for (from, to) in from.zip(way) {
        match entry(world, from, to.as_deref()) {
            Ok(Entry::Carry(turn)) => turns.push(turn),
            // Its own stock in the same hold: nothing moves, and what stands past that stock stays. A different machine has a
            // table of its own (#404).
            Ok(Entry::Clip) if one_machine(world, from?, to.as_deref()?).is_ok() => {}
            _ => return None,
        }
    }
    Some(turns)
}

/// A turn leaves float noise where the shift has no part along an axis, and a place on the level of the first one must be on it.
fn level(v: f64) -> f64 {
    if near([v, 0.0, 0.0], [0.0; 3]) { 0.0 } else { v }
}

/// Each of `places` one time, less the ones where the operation itself is cut.
fn elsewhere(p: &Placing, mut places: Vec<V>) -> Vec<V> {
    places.retain(|v| !near(*v, [0.0; 3]) && !p.own.iter().any(|(_, c)| near(*c, *v)));
    places.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    places.dedup_by(|a, b| near(*a, *b));
    places
}
