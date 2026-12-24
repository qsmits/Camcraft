//! The questions to the steel of one setup (`seat_check`): each kind of
//! workholding by its own rule, then who carries the piece.
//! Provenance: our own design over the rules of its sibling files.

use flecs_ecs::prelude::World;

use super::own::{chuck_of, declared, laid, mod_vise, shank_of};
use super::{Finding, Level, Scene, Steel, carriers, other, vise_seat};
use crate::shank_stock::{Over, Own};

/// Judge the steel in `s`. The names of what has the piece: the vises, chucks
/// and plates with a mod vise, and the shank holders.
pub(super) fn steel(world: &World, s: &Scene, out: &mut Vec<Finding>) -> Vec<String> {
    // The end of a shank reads a stock of the setup's own from its mesh.
    let mesh = s.held.own.then(|| Own::of(world, declared(&s.setup))).flatten();
    let over: &dyn Over = mesh.as_ref().map_or(&s.held, |m| m);
    // What can hold the piece besides a vise: a chuck, a mod vise under it, or
    // a shank holder that it is bolted to.
    let bolted = |t: &Steel| shank_of(t).is_some_and(|h| other::on_the_shank(s, over, t, h));
    let on_a_shank = s.tagged.iter().any(bolted);
    let gripped = on_a_shank || s.tagged.iter().any(|t| chuck_of(t).is_some() || mod_vise(s, t));
    let laid = laid(s);
    let (vises, mut holders) = vise_seat::judge_all(s, gripped || laid, on_a_shank);
    out.extend(vises);
    for t in &s.tagged {
        if let Some(a) = chuck_of(t) {
            out.extend(other::chuck(s, t, &a));
            holders.push(t);
        } else if let Some(plate) = t.def.plate.plate.as_ref().filter(|_| mod_vise(s, t)) {
            out.extend(other::mod_vise(s, t, plate));
            holders.push(t);
        } else if let Some(h) = shank_of(t) {
            // The end of its shank touches the part, or it carries nothing.
            match other::shank(s, over, t, h, gripped || laid || !holders.is_empty()) {
                Some(f) => {
                    if f.level == Level::Unchecked {
                        holders.push(t); // it touches in part
                    }
                    out.push(f);
                }
                None => holders.push(t),
            }
        }
    }
    out.extend(carriers::judge(s, &holders));
    out.extend(carriers::stack(s));
    holders.iter().map(|t| t.name.clone()).collect()
}
