//! A vise that CamCraft put on the stock goes with a changed stock. The change and
//! the vises that close on the new stock are one undo step.
//!
//! - **Only a fitted vise** (`FixtureDef::fitted`): the fit of a new vise and "Seat on
//!   the stock" set the mark, a place that the user types takes it away.
//! - **Only a vise that holds the stock now**: an opening that the user typed is not
//!   written over.
//! - **The stock is never refused for a vise.** A vise that cannot hold the new stock
//!   stays as it is, with its reason ([`StockInVise::stayed`]), and `seat_check` holds
//!   the post.
//! - **The window's own act.** MCP `set_stock` and scripts move no fixture.
//!
//! Provenance: our own composition of this repo's stock commands and vise refit.

use flecs_ecs::core::EntityViewGet;
use flecs_ecs::prelude::World;

use super::vise_refit::{Closed, holding, placed_in, refit};
use crate::commands::{BatchCommand, Command};
use crate::schema::FixtureDef;
use crate::{held_stock, model};

/// See the module.
pub struct StockInVise {
    batch: BatchCommand,
    closed: Vec<Closed>,
    stayed: Vec<(String, String)>,
}

impl StockInVise {
    /// `stock`, a planned change of the stock of `setup`, and the vises that go with
    /// it. Planning leaves the document as it was.
    #[must_use]
    pub fn new(world: &World, setup: Option<&str>, stock: impl Command + 'static) -> Self {
        let (mut steps, mut closed, mut stayed): (Vec<Box<dyn Command>>, _, _) = (Vec::new(), Vec::new(), Vec::new());
        if let Some(setup) = setup {
            let placed = placed_in(world, Some(setup));
            let mut held = Vec::new();
            if placed.iter().any(|v| v.def.fitted)
                && let Ok(Some(before)) = held_stock::before_the_cut(world, setup)
            {
                for v in placed.iter().filter(|v| v.def.fitted) {
                    match holding(&before, v, &placed) {
                        Ok(Some(h)) => held.push((v.name.clone(), h)),
                        // A spare vise: nothing lies in it.
                        Ok(None) => {}
                        Err(why) => stayed.push((v.name.clone(), why)),
                    }
                }
            }
            if !held.is_empty() {
                stock.apply(world);
                let after = held_stock::before_the_cut(world, setup).and_then(|h| h.ok_or_else(|| "the setup has no stock".to_owned()));
                for (name, v) in held {
                    let mut own = Vec::new();
                    match after.as_ref().map_err(Clone::clone).and_then(|h| refit(world, h, &v, &mut own).map_err(|e| e.to_string())) {
                        Ok(c) => {
                            steps.extend(own);
                            closed.push(c);
                        }
                        Err(why) => stayed.push((name, why)),
                    }
                }
                stock.invert(world);
            }
        }
        steps.insert(0, Box::new(stock));
        Self { batch: BatchCommand::new("change the stock", steps), closed, stayed }
    }

    /// The vises that closed on the new stock.
    #[must_use]
    pub fn closed(&self) -> &[Closed] {
        &self.closed
    }

    /// The fitted vises that did not go with the stock, and why.
    #[must_use]
    pub fn stayed(&self) -> &[(String, String)] {
        &self.stayed
    }
}

impl Command for StockInVise {
    fn undo_refusal(&self) -> Option<&'static str> {
        self.batch.undo_refusal()
    }

    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

/// The mark of a vise that CamCraft put on the stock (`SeatFixture`).
pub(super) struct MarkFitted {
    name: String,
    was: bool,
}

impl MarkFitted {
    /// `None` for a fixture that is no built-in vise.
    pub(super) fn of_vise(world: &World, name: &str) -> Option<Self> {
        let def = model::find_by_name(world, name).and_then(|e| crate::fixture::def_of(world, &e)).filter(|d| d.vise.is_some())?;
        Some(Self { name: name.to_owned(), was: def.fitted })
    }

    /// Only the mark: the steps before it wrote the rest of the record.
    fn write(&self, world: &World, fitted: bool) {
        if let Some(e) = model::find_by_name(world, &self.name) {
            e.entity_view(world).try_get::<&mut FixtureDef>(|d| d.fitted = fitted);
        }
    }
}

impl Command for MarkFitted {
    fn apply(&self, world: &World) {
        self.write(world, true);
    }

    fn invert(&self, world: &World) {
        self.write(world, self.was);
    }
}

#[cfg(test)]
#[path = "vise_follow_tests.rs"]
mod tests;
