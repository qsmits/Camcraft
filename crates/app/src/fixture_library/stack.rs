//! Workholding library slice 42e: a saved set-up - the stack of one setup
//! as a library entry: a built-in vise, optionally parallels in it, and the
//! stock seat (how far the stock's top stands over the jaws). It holds no
//! stock size: when it is added, the vise opens to the new stock and the
//! parallels take the height that puts the stock's top where it stood
//! (the owner question Q5, its recommendation: follow the new stock, keep
//! the seat). The fixed jaw is the vise's own (at the back).
//! Provenance: our own format over this repo's vise and parallels
//! (`vise::ViseParams`, `accessory::fit_parallels`); no vendor material.

use serde::{Deserialize, Serialize};

use flecs_ecs::prelude::World;

use crate::accessory::Accessory;
use crate::project::ViseDto;
use crate::vise::ViseParams;

/// A saved stack.
#[derive(Clone, Debug, PartialEq)]
pub struct SetupStack {
    /// The vise, with its own figures (its opening follows the stock).
    pub vise: ViseParams,
    /// Parallels under the stock inside the vise, if the stack has them.
    pub parallels: Option<Accessory>,
    /// The stock's top over the jaws (mm), the seat the parallels keep.
    /// `None` without parallels: the stock sits on the vise floor.
    pub above_jaws: Option<f64>,
}

/// The file's shape of a stack.
#[derive(Serialize, Deserialize)]
pub(super) struct StackDisk {
    vise: ViseDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parallels: Option<Accessory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    above_jaws: Option<f64>,
}

impl SetupStack {
    /// The law: the vise's own; parallels are parallels and pass theirs; the
    /// seat is a finite height, zero or more, and only with parallels.
    pub fn check(&self) -> Result<(), String> {
        self.vise.check()?;
        match (&self.parallels, self.above_jaws) {
            (Some(p @ Accessory::Parallels { .. }), Some(a)) if a.is_finite() && a >= 0.0 => p.check(),
            (Some(Accessory::Parallels { .. }), _) => Err("the stock's height over the jaws must be zero or more".into()),
            (Some(_), _) => Err("a set-up holds parallels in its vise, no other accessory".into()),
            (None, None) => Ok(()),
            (None, Some(_)) => Err("a height over the jaws needs parallels under the stock".into()),
        }
    }

    pub(super) fn to_disk(&self) -> StackDisk {
        StackDisk { vise: ViseDto::from_params(&self.vise), parallels: self.parallels.clone(), above_jaws: self.above_jaws }
    }

    pub(super) fn from_disk(d: StackDisk) -> Self {
        Self { vise: d.vise.to_params(), parallels: d.parallels, above_jaws: d.above_jaws }
    }

    /// A name for the stack: the vise, and the parallels when there are.
    #[must_use]
    pub fn name(&self) -> String {
        let p = if self.parallels.is_some() { " on parallels" } else { "" };
        format!("Set-up {}{p}", self.vise.base_name())
    }
}

/// The stack of `setup` (`None`: the implicit one): its first built-in
/// vise, the first parallels, and the seat from the stock's top and the
/// jaw top. Refused by name when the setup holds no built-in vise, or has
/// parallels but no stock.
pub fn capture(world: &World, setup: Option<&str>) -> Result<SetupStack, String> {
    let tagged = crate::fixture::tagged(world, setup);
    let defs: Vec<_> = tagged.iter().filter_map(|(_, e)| crate::fixture::def_of(world, e)).collect();
    let vise = defs.iter().find_map(|d| d.vise.clone()).ok_or_else(|| format!("{} holds no built-in vise to save", crate::vise_fit::setup_phrase(setup)))?;
    let parallels = defs.iter().find_map(|d| d.accessory.clone().filter(|a| matches!(a, Accessory::Parallels { .. })));
    let above_jaws = match &parallels {
        None => None,
        Some(_) => {
            let stock = crate::held_stock::box_to_hold(world, setup, "the parallels under").map_err(|e| format!("parallels need the stock to say how high it stands: {}", e.message()))?;
            let top = crate::vise_jaws::jaw_top_z(world, setup).ok_or_else(|| "no jaw top".to_owned())?;
            Some((stock.max.z - top).max(0.0))
        }
    };
    let stack = SetupStack { vise, parallels, above_jaws };
    stack.check()?;
    Ok(stack)
}
