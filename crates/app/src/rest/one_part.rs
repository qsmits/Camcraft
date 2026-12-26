//! Does a copy of a pattern folder surely stand on the part of the first place (#9212, #9319)?
//!
//! Two blocks cannot stand in each other. So a shift that is shorter than the uncut block proves one block, as long as nothing cut
//! it before this setup. After an earlier setup it proves nothing: the parts can be narrower. Then the part as the earlier setups left
//! it is laid over itself with the shift, and where it meets itself it is one part. One owner for the two readers: the program
//! ahead (`rest::copies`) and the rapids at a copy (`operation::rapid_copies`).
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::World;

use super::across::{Chain, carried_body, chain_of};
use super::copies::V;
use crate::stock_sim::carry_overlap::Solid;

pub(crate) enum OnePart {
    /// No earlier setup cut the stock: its uncut shape is the proof, and each reader has it.
    Uncut,
    /// The part as the earlier setups left it; none where it cannot be read.
    Cut(Option<Solid>),
}

impl OnePart {
    /// For a chain with its moves.
    pub(super) fn of_chain(world: &World, chain: &Chain) -> Self {
        if !chain.cut_before() {
            return Self::Uncut;
        }
        // An operation that cut and is not in the body (a folder with copy 1 off, #9101) leaves less than the body shows.
        let earlier = || chain.segments.iter().rev().skip(1).flat_map(|s| &s.ops);
        if earlier().any(|a| !a.suppressed && !a.cut) {
            return Self::Cut(None);
        }
        let min_r = earlier().map(|a| a.radius).filter(|r| *r > 0.0).fold(f64::INFINITY, f64::min);
        let body = Some(min_r).filter(|r| r.is_finite()).and_then(|r| carried_body(world, chain, r, false).ok());
        Self::Cut(body.map(|b| Solid::of(&b)))
    }

    /// For the operation `name`; a chain that is refused proves nothing.
    pub(crate) fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        chain_of(world, name, setup, true).map_or(Self::Cut(None), |chain| Self::of_chain(world, &chain))
    }

    /// The copy at `c` surely stands on the part of the first place; `uncut` is the proof for a stock that nothing cut before.
    pub(crate) fn holds(&self, c: V, uncut: impl FnOnce() -> bool) -> bool {
        match self {
            Self::Uncut => uncut(),
            Self::Cut(part) => c[2] == 0.0 && part.as_ref().is_some_and(|p| p.meets_itself([c[0], c[1]])),
        }
    }
}
