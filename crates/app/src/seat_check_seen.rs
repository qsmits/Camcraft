//! What the document cannot judge, the user can check at the machine (#8305,
//! `seat_check`): the word that he did, and when it ends.
//! Provenance: our own design, the `Hang` word of a part that hangs in the jaws.

use flecs_ecs::prelude::World;
use serde::{Deserialize, Serialize};

use super::{Finding, Steel};
use crate::geometry::Aabb;
use crate::{held_stock, model};

/// The user's word that the part hangs in the jaws with a gap under it: the
/// setup, and every number that the word was given for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hang {
    pub setup: String,
    pub at: Vec<f64>,
}

impl Hang {
    /// Is this the word for `now`? The numbers may differ by file dust only.
    #[must_use]
    pub fn stands_for(&self, now: &Hang) -> bool {
        self.setup == now.setup
            && self.at.len() == now.at.len()
            && self.at.iter().zip(&now.at).all(|(a, b)| (a - b).abs() <= 1e-4)
    }
}

/// The word that the user checked the seat of what stands in `setup` by eye.
/// It ends when the stock, a part or one of the fixtures changes.
pub(super) fn seen_word(world: &World, setup: &str, tagged: &[Steel]) -> Option<Hang> {
    let mut at = held_stock::signature(world, setup)?.to_vec();
    let corners = |b: Aabb| [b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z];
    for s in tagged {
        let (p, q) = (s.at.pos, s.at.rot);
        at.extend([p.x, p.y, p.z, q[0], q[1], q[2], q[3]]);
        at.extend(s.solid.map(corners).into_iter().flatten());
    }
    let parts = model::model_entities(world).into_iter().filter(|(_, e)| crate::setup_align::is_part(world, e));
    at.extend(parts.filter_map(|(_, e)| model::entity_world_aabb(world, &e)).flat_map(corners));
    Some(Hang { setup: setup.to_owned(), at })
}

/// `f` with `word` for an answer; `None` when `steel` has that word.
pub(super) fn unless_seen(mut f: Finding, word: Option<&Hang>, steel: &Steel) -> Option<Finding> {
    f.hang = word.cloned();
    let said = steel.def.hangs.as_ref().zip(word).is_some_and(|(said, now)| said.stands_for(now));
    (!said).then_some(f)
}
