//! A playback's seed for a setup that takes the stock over: the operations of
//! the setups before it on the first block, and the turn into each next setup.
//! The order, the stock source and the turn are read as the program simulation
//! reads them (`stock_sim_carry::entry`), so the picture starts from the same
//! body as the checks. Display only.
//! Provenance: our own playback design (see `stock_play`).

use flecs_ecs::prelude::World;

use super::{op_plan, PlayInputs, PlaySeed, PlayStage};
use crate::stock_sim::carry::{entry, Entry};
use crate::stock_sim::{CarryTurn, Planned};
use crate::stock_view::display_inputs_of;

/// Up to this many moves in the setups before, the field has the cells of each
/// other playback.
const FINE_MOVES: usize = 100_000;

/// Above that, this many times fewer cells: a cell 1.6 times as long.
const FEWER_CELLS: f64 = 4.0;

/// The cells of a job whose setups before have `moves` moves. The rule reads the
/// job alone, never the clock or the computer: a job has one picture.
fn cells_for(texels: f64, moves: usize) -> f64 {
    if moves > FINE_MOVES { texels / FEWER_CELLS } else { texels }
}

/// Why the view cannot start from the carried stock, as a refusal.
fn refuse<T>(setup: &str, why: &str) -> Result<T, String> {
    Err(format!("the view does not cut the stock that {setup} takes over: {why}"))
}

/// The program up to `setup`, one entry for each setup in program order.
fn groups(world: &World, planned: Vec<Planned>, setup: &str) -> Result<Vec<(String, Vec<Planned>)>, String> {
    let mut out: Vec<(String, Vec<Planned>)> = Vec::new();
    for p in planned {
        let Some(of) = crate::setup::effective(world, p.setup.as_deref()) else { return refuse(setup, "an operation has no setup") };
        if let Some((_, ops)) = out.last_mut().filter(|(last, _)| *last == of) {
            ops.push(p);
            continue;
        }
        if out.last().is_some_and(|(last, _)| last == setup) {
            break;
        }
        if out.iter().any(|(name, _)| *name == of) {
            return refuse(setup, &format!("the program goes back to {of}"));
        }
        let last = out.last().map(|(name, _)| name.as_str());
        let sources = crate::stock_sim::held::uncut_sources(world, last, &of);
        out.extend(sources.into_iter().map(|name| (name, Vec::new())));
        out.push((of, vec![p]));
    }
    if out.last().is_none_or(|(last, _)| last != setup) {
        return refuse(setup, "it has no operation with a toolpath");
    }
    Ok(out)
}

impl PlaySeed {
    /// The part of a program that runs in `setup`, on the body that the setups
    /// before it leave, in the frame of `setup`. Material only: the colours of a
    /// judged picture belong to the checks' own stock, which this field is not.
    ///
    /// # Errors
    /// A program or a turn that this view does not carry; the caller shows the
    /// checks' body without the cuts then.
    pub fn gather_carried(world: &World, texels: f64, setup: &str) -> Result<Self, String> {
        let (planned, rest) = crate::stock_sim::plan_program_until_ungenerated(world)?;
        let mut before = Vec::new();
        let (mut block, mut cell) = (None, f64::INFINITY);
        let mut ops = Vec::new();
        let mut from: Option<String> = None;
        let groups = groups(world, planned, setup)?;
        let moves = groups.iter().rev().skip(1).flat_map(|(_, ops)| ops).map(|p| p.moves.len()).fold(0usize, usize::saturating_add);
        let texels = cells_for(texels, moves);
        for (name, planned) in groups {
            let turn = match entry(world, from.as_deref(), Some(&name)) {
                _ if from.is_none() => None,
                Ok(Entry::Carry(CarryTurn::Lattice(turn))) => Some(turn),
                Ok(Entry::Carry(CarryTurn::Side(_))) => return refuse(setup, "the part is put on its side"),
                Ok(Entry::Carry(CarryTurn::Tilted(_))) => return refuse(setup, "the part is tilted between setups"),
                // A block of its own: nothing of the setups before is in it.
                Ok(Entry::NewBlock) => None,
                Ok(Entry::Clip) => return refuse(setup, &format!("{name} cuts the rest down to a block of its own")),
                Err(why) => return refuse(setup, &why),
            };
            let (own, planned, fine) = display_inputs_of(world, texels, planned, Some(name.clone()))?;
            match turn {
                Some(turn) => {
                    before.push(PlayStage { ops: std::mem::take(&mut ops), turn });
                    cell = cell.min(fine);
                }
                None => {
                    before.clear();
                    (block, cell) = (Some(own), fine);
                }
            }
            ops = planned.into_iter().map(op_plan).collect();
            from = Some(name);
        }
        let Some(stock_facets) = block else { return refuse(setup, "there is no first block") };
        let tol = crate::model_fidelity::program_tol(world);
        let here = |e: &flecs_ecs::prelude::Entity| {
            let of = crate::model::operation_of(world, e).and_then(|op| op.setup);
            crate::setup::effective(world, of.as_deref()).as_deref() == Some(setup)
        };
        let rest = rest.into_iter().filter(|(_, e)| here(e)).map(|(name, _)| name).collect();
        Ok(PlaySeed(PlayInputs { stock_facets, before, ops, cell, part: None, tol, rest, clock: crate::clock::monotonic }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cells_come_from_the_job() {
        assert_eq!(cells_for(8.0e6, 0), 8.0e6);
        assert_eq!(cells_for(8.0e6, FINE_MOVES), 8.0e6);
        assert_eq!(cells_for(8.0e6, FINE_MOVES + 1), 2.0e6);
    }
}
