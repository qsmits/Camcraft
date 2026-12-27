//! A step of several commands, tried out on a twin of the document
//! (`document_copy::twin`) and judged there as a whole setup. The document sees it only
//! when it is right: a refused step leaves nothing behind.
//!
//! - **Each command is built on the twin as the commands before it left it.**
//! - **No two fixtures in one space.** Two that stand clear of each other before the
//!   step stand clear after it. Two that overlap already are the user's own.
//! - **The seat check has the last word** ([`Rehearsal::wrong`]): a vise that the step
//!   moves holds the stock, and nothing holds the post there. What the check cannot
//!   judge (a look at the machine) is asked after the step, as before it.
//! - **What moved is read from the result** ([`Rehearsal::moved`]), so that a message
//!   can name every fixture.
//!
//! Provenance: our own composition of this repo's document twin, clash and seat check.

use std::sync::Arc;

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use crate::commands::{Command, CommandError};
use crate::document_copy::twin;
use crate::fixture_clash::{PENETRATION_MM, Solid, place};
use crate::geometry::Triangle;
use crate::schema::{FixtureDef, Location};
use crate::seat_check::facts::vise_facts;
use crate::vise_print::Fit;
use crate::{fixture, model, vise_print};

type Steps = Vec<Box<dyn Command>>;

/// A fixture of the setup, as it stands.
#[derive(Clone)]
pub(super) struct Placed {
    pub name: String,
    pub def: FixtureDef,
    pub at: Location,
    mesh: Arc<[Triangle]>,
}

impl Placed {
    fn same(&self, o: &Self) -> bool {
        self.at == o.at && self.def.vise == o.def.vise && self.def.accessory == o.def.accessory && self.mesh[..] == o.mesh[..]
    }

    fn body(&self) -> Vec<Triangle> {
        self.mesh.iter().map(|t| place(*t, self.at)).collect()
    }
}

/// The fixtures of `setup`, as they stand.
pub(super) fn placed_in(world: &World, setup: Option<&str>) -> Vec<Placed> {
    let read = |(name, e)| {
        let (at, mesh) = (model::transform_of(world, &e).unwrap_or_default(), model::facets_of(world, &e).unwrap_or_default());
        Some(Placed { name, def: fixture::def_of(world, &e)?, at, mesh })
    };
    fixture::tagged(world, setup).into_iter().filter_map(read).collect()
}

/// See the module.
pub(super) struct Rehearsal {
    twin: World,
    setup: Option<String>,
    before: Vec<Placed>,
    /// The vises that stood as CamCraft placed them.
    fitted: Vec<String>,
    steps: Steps,
}

impl Rehearsal {
    pub(super) fn of(world: &World, setup: Option<&str>) -> Self {
        let before = placed_in(world, setup);
        let fitted = before.iter().filter(|p| p.def.fitted.is_some() && Fit::stands(world, &p.name)).map(|p| p.name.clone()).collect();
        Self { twin: twin::of(world), setup: setup.map(str::to_owned), before, fitted, steps: Vec::new() }
    }

    /// The document as the steps so far leave it.
    pub(super) fn world(&self) -> &World {
        &self.twin
    }

    /// Add one step.
    pub(super) fn run(&mut self, command: impl Command + 'static) {
        command.apply(&self.twin);
        self.steps.push(Box::new(command));
    }

    /// The fixtures that stand, look or are there in another way than before the step.
    pub(super) fn moved(&self) -> Vec<String> {
        let now = placed_in(&self.twin, self.setup.as_deref());
        let was = |n: &str| self.before.iter().find(|p| p.name == n);
        let mut out: Vec<String> = now.iter().filter(|p| was(&p.name).is_none_or(|w| !w.same(p))).map(|p| p.name.clone()).collect();
        out.extend(self.before.iter().filter(|p| !now.iter().any(|n| n.name == p.name)).map(|p| p.name.clone()));
        out.sort();
        out
    }

    /// Refuses a change of the size of fixture `name` when an import put another shape in
    /// place of the built-in one: the change would take that shape away.
    pub(super) fn keeps_its_shape(&self, name: &str) -> Result<(), CommandError> {
        match model::find_by_name(&self.twin, name) {
            Some(e) if vise_print::is_generated(&self.twin, &e) => Ok(()),
            _ => Err(CommandError::Invalid(format!("'{name}' has an imported shape, and its size cannot be changed: place it again"))),
        }
    }

    pub(super) fn is_vise(&self, name: &str) -> bool {
        self.before.iter().any(|p| p.name == name && p.def.vise.is_some())
    }

    /// CamCraft placed vise `name` with these steps (`whole`), or the steel in it only:
    /// write down what stands.
    pub(super) fn record(&mut self, name: &str, whole: bool) {
        if let Some(mark) = SetFit::now(&self.twin, name, whole) {
            self.run(mark);
        }
    }

    /// Two fixtures that share a space after the step and not before it: one that moved,
    /// and why that is wrong.
    pub(super) fn clash(&self) -> Option<(String, String)> {
        let (moved, now) = (self.moved(), placed_in(&self.twin, self.setup.as_deref()));
        for a in now.iter().filter(|p| moved.contains(&p.name)) {
            let body = a.body();
            let solid = Solid::new(&body);
            for b in now.iter().filter(|b| b.name != a.name) {
                let other = b.body();
                if meet(&solid, &Solid::new(&other)) && !self.met(&a.name, &b.name) {
                    let why = format!("'{}' would stand in the space of '{1}': move or delete '{1}' first", a.name, b.name);
                    return Some((a.name.clone(), why));
                }
            }
        }
        None
    }

    /// Did the two share a space before the step?
    fn met(&self, a: &str, b: &str) -> bool {
        let body = |n: &str| self.before.iter().find(|p| p.name == n).map(Placed::body);
        body(a).zip(body(b)).is_some_and(|(a, b)| meet(&Solid::new(&a), &Solid::new(&b)))
    }

    /// Why the setup is not right after the step, with the fixture at fault. `vises`:
    /// the ones that must hold the stock then.
    pub(super) fn wrong(&self, vises: &[String]) -> Option<(String, String)> {
        if let Some(clash) = self.clash() {
            return Some(clash);
        }
        let facts = vise_facts(&self.twin, self.setup.as_deref());
        for name in vises {
            let Some(f) = facts.iter().find(|f| f.vise == *name) else { return Some((name.clone(), format!("'{name}' is not there"))) };
            if let Some(found) = f.held() {
                return Some((name.clone(), format!("'{}': {}", found.fixture, found.what)));
            }
            if f.spare || f.seat.is_none() {
                return Some((name.clone(), format!("'{name}' would not hold the stock")));
            }
        }
        None
    }

    /// The steps. Each of `vises` that stood as CamCraft placed it does so again: its
    /// record is the one of the result. Of another one, the parallels in it are on record:
    /// a step ends only with parallels of CamCraft in its vises.
    pub(super) fn into_steps(mut self, vises: &[String]) -> Steps {
        for name in vises {
            let whole = self.fitted.contains(name);
            if !(whole && Fit::stands(&self.twin, name)) {
                self.record(name, whole);
            }
        }
        self.steps
    }
}

/// Do two solids share a space? One that has no inside is judged by its box.
fn meet(a: &Solid, b: &Solid) -> bool {
    a.unread(b, PENETRATION_MM) || a.clash(b, PENETRATION_MM).is_some()
}

/// Writes the record of what CamCraft placed ([`Fit`]): a vise, as it stands on the
/// world that the command was built on.
pub(super) struct SetFit {
    name: String,
    was: Option<Fit>,
    fit: Option<Fit>,
}

impl SetFit {
    /// `None` for a fixture that is no built-in vise.
    pub(super) fn now(world: &World, name: &str, whole: bool) -> Option<Self> {
        let def = model::find_by_name(world, name).and_then(|e| fixture::def_of(world, &e)).filter(|d| d.vise.is_some())?;
        Some(Self { name: name.to_owned(), was: def.fitted, fit: if whole { Fit::now(world, name) } else { Fit::of_the_steel(world, name) } })
    }

    /// The mark for `name` once `steps` ran, which the document has not seen.
    pub(super) fn after(world: &World, name: &str, whole: bool, steps: &[&dyn Command]) -> Option<Self> {
        let twin = twin::of(world);
        steps.iter().for_each(|s| s.apply(&twin));
        Self::now(&twin, name, whole)
    }

    pub(super) fn into_fit(self) -> Option<Fit> {
        self.fit
    }

    /// Only the record: the steps before it wrote the rest.
    fn write(&self, world: &World, fit: &Option<Fit>) {
        if let Some(e) = model::find_by_name(world, &self.name) {
            e.entity_view(world).try_get::<&mut FixtureDef>(|d| d.fitted.clone_from(fit));
        }
    }
}

impl Command for SetFit {
    fn apply(&self, world: &World) {
        self.write(world, &self.fit);
    }

    fn invert(&self, world: &World) {
        self.write(world, &self.was);
    }
}

#[cfg(test)]
#[path = "vise_hold_tests.rs"]
mod tests;
