//! The setups that the stock passes on its way into a setup (#8770).
//!
//! The program sim and the rest go from operation to operation, so a setup
//! with no operation was in neither. Two such setups state the stock that a
//! later one stands on:
//!
//! - **The setup that an old copy was made from.** A setup that takes what the
//!   one before it leaves holds a copy of that block. When the copy is old, the
//!   stock starts on the real block.
//! - **A setup with its own stock**, between two others: a new block in a
//!   different hold, whatever its size, or a clip in the same hold to a block
//!   that the user set.
//!
//! How a stock enters a setup depends on the setup directly before it. So the
//! way is each setup, one after the other, or the one step when that step gives
//! the same stock. It never jumps over some of them.
//!
//! In each other case the way is the one step that it was, so the paths, the
//! stamps and the verdicts of such a document stay.
//! Provenance: our own design; plain re-clamp practice.

#[path = "stock_sim_old_copy.rs"]
mod old_copy;

use flecs_ecs::prelude::*;

use crate::schema::{Name, Operation, SetupDef, ToolDef};
use crate::setup_stock::{self, StockSource};

/// How a setup gets its stock from a setup before it.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Carry,
    Clip,
    NewBlock,
}

fn kind(world: &World, from: &str, to: &str) -> Kind {
    match setup_stock::between(world, from, to) {
        StockSource::FromPrevious => Kind::Carry,
        StockSource::Own if setup_stock::same_hold(world, from, to) => Kind::Clip,
        StockSource::Own => Kind::NewBlock,
    }
}

/// The setups that the stock enters after `frame`, in order; the last one is
/// `to`. With no `frame` the program starts: the first one is the setup whose
/// block it starts on.
pub(crate) fn route(world: &World, frame: Option<&str>, to: Option<&str>) -> Vec<Option<String>> {
    #[cfg(test)]
    block_tests::ASKED.with_borrow_mut(|asked| asked.push((frame.map(str::to_owned), to.map(str::to_owned))));
    let Some(name) = to else { return vec![None] };
    let way = match frame {
        None => from_the_start(world, name),
        Some(from) => between(world, from, name),
    };
    way.unwrap_or_else(|| vec![name.to_owned()]).into_iter().map(Some).collect()
}

/// Whether the stock goes from `from` into `to` in one carry (#8830). It then
/// passes no block of a setup between them, and is clipped to none.
pub(crate) fn carries_past(world: &World, from: &str, to: &str) -> bool {
    kind(world, from, to) == Kind::Carry && between(world, from, to).is_none()
}

/// Whether a clip from the block of `from` to the own block of `to` can leave
/// another stock than the block of `to` (#8911). A model that is all inside the
/// block of `from` is what the clip leaves.
pub(crate) fn blocks_differ(world: &World, from: Option<&str>, to: Option<&str>) -> bool {
    from.zip(to).is_some_and(|(from, to)| !old_copy::model_inside(world, from, to) && old_copy::differs(world, from, to))
}

/// Whether the own block of `to` is another one than the own block of `from`. This is not what a clip leaves
/// ([`blocks_differ`]): a block at another place meets no clip, so a model inside of `from` is another block there (#9445).
pub(crate) fn is_another_block(world: &World, from: &str, to: &str) -> bool {
    old_copy::differs(world, from, to)
}

fn from_the_start(world: &World, name: &str) -> Option<Vec<String>> {
    if !old_copy::is_old(world, Some(name)) {
        return None;
    }
    let mut way = vec![name.to_owned()];
    while setup_stock::uses_carried_stock(world, Some(&way[0])) {
        let Some(before) = setup_stock::previous(world, &way[0]) else { break };
        way.insert(0, before);
    }
    Some(way)
}

/// Whether `setup` takes its stock over and the saved block is not that stock
/// now (#8681). The caller already holds the origin and the turn, so the grid
/// does not walk them again. The grid then reads the real block, in this frame.
pub(crate) fn carried_copy_is_old(
    world: &World,
    setup: Option<&str>,
    origin: &str,
    turn: crate::schema::Location,
) -> bool {
    old_copy::is_old_turned(world, setup, origin, turn)
}

/// Each setup after `from`, when the one step from `from` to `name` gives a
/// different stock; `None` when it gives the same.
fn between(world: &World, from: &str, name: &str) -> Option<Vec<String>> {
    let names = crate::setup::names(world);
    let at = |name: &str| names.iter().position(|n| n == name);
    let (a, b) = at(from).zip(at(name)).filter(|(a, b)| a + 1 < *b)?;
    let other = |i: usize| old_copy::own_other_block(world, &names[i - 1], &names[i]);
    let own_stock_between = (a + 1..b).any(|i| match kind(world, &names[i - 1], &names[i]) {
        Kind::NewBlock => true,
        Kind::Clip => other(i),
        Kind::Carry => false,
    });
    let last_differs = || match (kind(world, &names[b - 1], name), kind(world, from, name)) {
        (Kind::NewBlock, Kind::NewBlock) | (Kind::Clip, Kind::Clip) | (Kind::Carry, Kind::Carry) => false,
        (Kind::Clip, Kind::Carry) => other(b),
        // The own block of `name` is not read by a carry. While it is a right
        // copy, the clip to it gives the same stock.
        (Kind::Carry, Kind::Clip) => old_copy::is_old(world, Some(name)),
        _ => true,
    };
    (own_stock_between || last_differs()).then(|| names[a + 1..=b].to_vec())
}

/// The setup whose stock the block is that the program works on in `name` ([`block_setups`]).
pub(crate) fn block_setup(world: &World, name: &str) -> String {
    let chain = picks(world);
    let Some(at) = chain.iter().position(|(n, _)| n == name).filter(|at| *at > 0 && chain[*at].1 != Some(StockSource::Own)) else {
        return name.to_owned();
    };
    block_setups(world, &chain[..=at]).pop().map_or_else(|| name.to_owned(), |i| chain[i].0.clone())
}

/// For each setup of `chain`, the first setups of the document: the one whose stock the block is
/// that the program works on there (#9632). A setup that starts from its own stock has that one,
/// also where the simulation carries another block in: the page of the setup and the simulation
/// must both name another block. It is the simulation's own way, from cut to cut. A
/// carry keeps the block and a new block is another one. A clip keeps the piece, and the word of
/// its stock counts where the setup starts from that stock. On each way to the first cut the
/// block is the one that its carry starts on.
pub(crate) fn block_setups(world: &World, chain: &[(String, Option<StockSource>)]) -> Vec<usize> {
    let cut = cut_in(world, chain);
    let takes = |i: usize| chain[i].1.or_else(|| setup_stock::effective(world, &chain[i].0)) == Some(StockSource::FromPrevious);
    let states = |from: usize, to: usize| match chain[to].1 {
        Some(pick) => pick == StockSource::Own,
        None => match kind(world, &chain[from].0, &chain[to].0) {
            Kind::NewBlock => true,
            Kind::Clip => !takes(to),
            Kind::Carry => false,
        },
    };
    let mut out: Vec<usize> = Vec::with_capacity(chain.len());
    for to in 0..chain.len() {
        out.push(if let Some(from) = (0..to).rev().find(|i| cut[*i]) {
            let step = |name: &Option<String>| chain.iter().position(|(n, _)| Some(n) == name.as_ref());
            // From a setup to the next one there is nothing between, so `route` gives that one.
            let mut way = if from + 1 == to { vec![to] } else { route(world, Some(&chain[from].0), Some(&chain[to].0)).iter().filter_map(step).collect() };
            way.insert(0, from);
            way.windows(2).rev().find(|step| states(step[0], step[1])).map_or(out[from], |step| step[1])
        } else if to > 0 && takes(to) {
            out[to - 1]
        } else {
            to
        });
    }
    // Both must name another block: the page of the setup and the simulation.
    (0..chain.len()).map(|i| if i > 0 && takes(i) { out[i] } else { i }).collect()
}

/// The setups in the order of the program, each with the stock source that the user picked.
pub(crate) fn picks(world: &World) -> Vec<(String, Option<StockSource>)> {
    let mut all = Vec::new();
    world.each_entity::<(&Name, &SetupDef)>(|_, (n, d)| all.push((d.order, n.0.clone(), d.stock_source)));
    all.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    all.into_iter().map(|(_, name, pick)| (name, pick)).collect()
}

/// Does the program cut in each of `setups`, the first setups of the document?
fn cut_in(world: &World, setups: &[(String, Option<StockSource>)]) -> Vec<bool> {
    let mut idle = Vec::new();
    world.each_entity::<(&Name, &ToolDef)>(|_, (n, t)| {
        if super::left_out(t.tool.kind) {
            idle.push((n.0.clone(), t.tool.kind));
        }
    });
    let mut cut = vec![false; setups.len()];
    world.each_entity::<&Operation>(|_, op| {
        // No setup is the first one.
        let at = op.setup.as_ref().map_or(Some(0), |s| setups.iter().position(|(n, _)| n == s));
        let Some(cut) = at.and_then(|i| cut.get_mut(i)).filter(|cut| !**cut && !op.suppressed) else { return };
        let kind = idle.iter().find(|(n, _)| *n == op.tool).map(|(_, kind)| *kind);
        *cut = super::cut_by(op, kind) == super::Cut::Counted;
    });
    cut
}

#[cfg(test)]
#[path = "stock_sim_block_tests.rs"]
mod block_tests;
