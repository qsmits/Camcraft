//! What the operations ahead in a setup cut where one copy of a pattern folder is (#9281).
//!
//! The grid of the program ahead covers the block of the first place. Over that block or beside it a copy meets stock which that
//! grid does not have, and there each cut counts where the program makes it: an operation of the same folder at this copy, one
//! of another folder at each of its copies, and each other one at its own place.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::across::chain_of;
use super::ahead::Ahead;
use super::copies::{MOST_MOVES, Placing, V, moved, reach, sub};
use super::{atoms, nose_tips};
use crate::stock_sim::{self, Dexel, SimOp};

pub(crate) struct CutsThere {
    ops: Vec<Ahead>,
    placing: Option<Placing>,
}

impl CutsThere {
    /// # Errors
    /// A refused carry.
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Result<Self, String> {
        Self::read(world, name, setup, true)
    }

    fn read(world: &World, name: &str, setup: Option<&str>, with_moves: bool) -> Result<Self, String> {
        let own = chain_of(world, name, setup, with_moves)?.segments.pop();
        let ops = own.map_or_else(Vec::new, |s| s.ops.into_iter().filter(|a| a.cut).collect());
        Ok(Self { ops, placing: Placing::of(world, name) })
    }

    /// Where the program cuts `a`, as the copy at `at` sees it.
    fn places(&self, a: &Ahead, at: V) -> Vec<V> {
        match &self.placing {
            Some(p) if !p.with(a) => p.places(a).into_iter().map(|s| sub(s, at)).collect(),
            _ => vec![[0.0; 3]],
        }
    }

    /// `dex`, in the frame of the path, less what is surely cut from it before the copy at `at`. A cut that cannot be read, or
    /// too many of them, count as not there.
    pub(crate) fn cut(&self, at: V, dex: Dexel) -> Dexel {
        if dex.nx == 0 || dex.ny == 0 {
            return dex;
        }
        let (lo, hi) = (dex.center(0, 0), dex.center(dex.nx - 1, dex.ny - 1));
        let (mut here, mut moves) = (Vec::new(), 0usize);
        for a in &self.ops {
            let Some(r) = reach(a, &[]) else { continue };
            for v in self.places(a, at) {
                if r[0] + v[0] > hi.x + dex.cell || r[1] + v[0] < lo.x - dex.cell || r[2] + v[1] > hi.y + dex.cell || r[3] + v[1] < lo.y - dex.cell {
                    continue;
                }
                moves = moves.saturating_add(a.moves.len());
                if moves > MOST_MOVES {
                    return dex;
                }
                here.extend(moved(a, v));
            }
        }
        let tips = nose_tips(&here);
        let ops: Vec<SimOp> = atoms(&here, &tips).iter().map(|(op, _)| *op).collect();
        let mut out = dex.clone();
        match stock_sim::simulate_sure(&mut out, &ops) {
            Ok(_) => out,
            Err(_) => dex,
        }
    }
}

/// Where the program cuts the operations ahead, for the stamp of a path that is read at each copy.
pub(crate) fn write_places_ahead(world: &World, name: &str, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    let Ok(cuts) = CutsThere::read(world, name, setup, false) else { return h.write(b"the program ahead is refused") };
    for a in &cuts.ops {
        let places = cuts.places(a, [0.0; 3]);
        h.write_usize(places.len());
        places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
    }
}
