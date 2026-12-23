//! Workholding library slice 42e: a saved set-up - the stack of one setup
//! as a library entry: a built-in vise, optionally parallels in it, and the
//! stock seat (how far the stock's top stands over the jaws). On another
//! stock a chosen pair keeps its physical height. A setup saved with a
//! typed projection, or in an older version, keeps that projection and
//! fits the height to suit. The fixed jaw stays at the back.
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
    /// A chosen height travels with the vise. Older stacks keep above.
    pub fixed_parallels: bool,
}

/// The file's shape of a stack.
#[derive(Serialize, Deserialize)]
pub(super) struct StackDisk {
    vise: ViseDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parallels: Option<Accessory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    above_jaws: Option<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    fixed_parallels: bool,
}

impl SetupStack {
    /// Validate both pieces of steel. A projection must be finite.
    /// Only a physical pair can leave the stock below the jaw top.
    pub fn check(&self) -> Result<(), String> {
        self.vise.check()?;
        match (&self.parallels, self.above_jaws) {
            (Some(p @ Accessory::Parallels { .. }), Some(a)) if a.is_finite() && (self.fixed_parallels || a >= 0.0) => p.check(),
            (Some(Accessory::Parallels { .. }), _) => Err("the stock's height over the jaws must be zero or more".into()),
            (Some(_), _) => Err("a set-up holds parallels in its vise, no other accessory".into()),
            (None, _) if self.fixed_parallels => Err("a fixed height needs parallels".into()),
            (None, None) => Ok(()),
            (None, Some(_)) => Err("a height over the jaws needs parallels under the stock".into()),
        }
    }

    pub(super) fn to_disk(&self) -> StackDisk {
        StackDisk {
            vise: ViseDto::from_params(&self.vise),
            parallels: self.parallels.clone(),
            above_jaws: self.above_jaws,
            fixed_parallels: self.fixed_parallels,
        }
    }

    pub(super) fn from_disk(d: StackDisk) -> Self {
        Self {
            vise: d.vise.to_params(),
            parallels: d.parallels,
            above_jaws: d.above_jaws,
            fixed_parallels: d.fixed_parallels,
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
    let pair = crate::commands::accessory::existing(world, setup, name).map_err(|why| why.to_string())?;
    let (parallels, fixed_parallels, above_jaws) = match pair {
        None => (None, false, None),
        Some((_, pair, fixed)) => {
            let view = crate::commands::accessory::preview(world, setup, name)?;
            let above = if fixed { view.current_above } else { view.current_above.max(0.0) };
            (Some(pair), fixed, Some(above))
        }
    };
    let stack = SetupStack {
        vise,
        parallels,
        above_jaws,
        fixed_parallels,
    };
    stack.check()?;
    Ok(stack)
}
