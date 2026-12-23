//! A shank holder in a setup with a stock of its own (`seat_check`): the part
//! is bolted to the end of the shank, so a gap there means that nothing holds
//! it, whatever stock it is. The stock, the part or the holder can change
//! after the holder was placed. No other fixture is judged here.
//! Provenance: our own geometry over `shank_stock`.

use flecs_ecs::prelude::World;

use super::{Finding, Level, Scene, Steel, finding, other, shank_of};
use crate::held_stock::Held;
use crate::setup;
use crate::shank_stock::Own;

/// The findings on the shank holders of `declared`, which takes over no stock.
pub(super) fn judge(world: &World, declared: Option<&str>, out: &mut Vec<Finding>) {
    let tagged = super::steel_in(world, declared);
    if !tagged.iter().any(|t| shank_of(t).is_some()) {
        return;
    }
    let name = setup::effective(world, declared).unwrap_or_default();
    let Some(own) = Own::of(world, declared) else {
        let who = if name.is_empty() { "the document".to_owned() } else { format!("'{name}'") };
        for t in tagged.iter().filter(|t| shank_of(t).is_some()) {
            let what = format!("its seat cannot be judged: {who} has no stock");
            out.push(finding(&t.name, &name, &name, Level::Hold, "fixture_seat_not_known", what));
        }
        return;
    };
    let s = Scene { held: Held::own(name.clone(), own.all), all: own.all, tagged, setup: name };
    let lies_on = |t: &Steel| shank_of(t).is_some_and(|h| other::on_the_shank(&s, &own, t, h));
    // What else has the piece makes a holder beside it a spare one.
    let has_it = s.tagged.iter().any(|t| super::chuck_of(t).is_some() || super::mod_vise(&s, t) || lies_on(t))
        || super::laid(&s)
        || !super::vise_seat::judge_all(&s, true).1.is_empty();
    for t in &s.tagged {
        let Some(h) = shank_of(t) else { continue };
        if has_it && !lies_on(t) {
            out.push(super::note(&s, t, other::SPARE_SHANK));
        } else {
            out.extend(other::stands(s.hold(&t.name), &own, t, h));
        }
    }
}
