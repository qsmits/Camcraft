//! Workholding library slice 42e: a saved set-up - the stack of one setup
//! as a library entry: a built-in vise, optionally parallels in it, and the
//! stock seat (how far the stock's top stands over the jaws). On another
//! stock the parallels are fitted again to the same seat. The fixed jaw
//! stays at the back.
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
    /// The stock's top over the jaws (mm) when the setup was saved.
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
    /// Validate both pieces of steel. A projection must be finite.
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
        StackDisk {
            vise: ViseDto::from_params(&self.vise),
            parallels: self.parallels.clone(),
            above_jaws: self.above_jaws,
        }
    }

    pub(super) fn from_disk(d: StackDisk) -> Self {
        Self {
            vise: d.vise.to_params(),
            parallels: d.parallels,
            above_jaws: d.above_jaws,
        }
    }

    /// A name for the stack: the vise, and the parallels when there are.
    #[must_use]
    pub fn name(&self) -> String {
        let p = if self.parallels.is_some() { " on parallels" } else { "" };
        format!("Set-up {}{p}", self.vise.base_name())
    }
}

/// The stack of `setup` (`None`: the implicit one): its first built-in
/// vise, its own pair and the seat from the stock's top and the jaw top.
/// Refused when no vise is present, the pair is ambiguous, or there
/// are parallels but no stock.
pub fn capture(world: &World, setup: Option<&str>) -> Result<SetupStack, String> {
    let tagged = crate::fixture::tagged(world, setup);
    let (name, vise) = tagged
        .iter()
        .find_map(|(name, e)| Some((name, crate::fixture::def_of(world, e)?.vise?)))
        .ok_or_else(|| format!("{} holds no built-in vise to save", crate::vise_fit::setup_phrase(setup)))?;
    let (parallels, above_jaws) = match pair_in(world, setup, name)? {
        None => (None, None),
        Some(pair) => {
            let above = above_jaws(world, setup, name, &vise, &pair)?;
            (Some(pair), Some(above))
        }
    };
    let stack = SetupStack {
        vise,
        parallels,
        above_jaws,
    };
    stack.check()?;
    Ok(stack)
}

/// The parallels that stand in vise `vise`: the one accessory of the setup
/// that is a pair of parallels. Refused when there are two or more.
fn pair_in(world: &World, setup: Option<&str>, vise: &str) -> Result<Option<Accessory>, String> {
    let pairs: Vec<Accessory> = crate::fixture::tagged(world, setup)
        .iter()
        .filter_map(|(_, e)| crate::fixture::def_of(world, e)?.accessory)
        .filter(|a| matches!(a, Accessory::Parallels { .. }))
        .collect();
    match pairs.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one.clone())),
        _ => Err(format!("{} holds more than one pair of parallels, so it is not clear which one '{vise}' keeps", crate::vise_fit::setup_phrase(setup))),
    }
}

/// How far the stock's top stands over the jaws (mm) with `pair` under it:
/// the pair's height and the jaw height, less the stock's height.
fn above_jaws(world: &World, setup: Option<&str>, vise: &str, params: &ViseParams, pair: &Accessory) -> Result<f64, String> {
    let Accessory::Parallels { height, .. } = *pair else {
        return Err("a set-up holds parallels in its vise, no other accessory".into());
    };
    let stock = crate::model::stock_world_aabb_for(world, setup)
        .ok_or_else(|| crate::vise_fit::no_stock_message(setup, "the parallels under"))?;
    let tall = stock.max.z - stock.min.z;
    let above = params.jaw_height + height - tall;
    if above.is_finite() && above >= 0.0 {
        Ok(above)
    } else {
        Err(format!("'{vise}' holds the stock {} mm under the jaws: that set-up is not saved", -above))
    }
}
