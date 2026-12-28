//! SetStockMaterial (#2015): state the workpiece material of the active
//! setup's stock (the one that it takes over, #9632) - and seed it: every operation on it takes its
//! tool's seeds for the material now in force there (the feed of a row
//! naming it, the row's stepdown / stepover; `cutting_rows`), all in one
//! undo step. `None` clears it, and the document's material speaks for
//! the setup again. #8143: the spindle speed of each operation is read from
//! its tool's row for the material in force there (`cutting_rows::rpm_in`),
//! so a tool shared by two setups runs each setup's row; nothing on the
//! tool entity moves.
//!
//! Provenance: our own command; the shape follows `SetStockSourceOnly`
//! (resolve the stock at construction, snapshot, pure world writes in
//! apply/invert) and `SetWorkMaterial`'s composite of op edits.

use flecs_ecs::prelude::World;

use crate::commands::operation::{follow_material, said};
use crate::commands::{Command, CommandError, Move};
use crate::model;
use crate::operation::numbers::Cut;
use crate::setup;
use crate::stock_material;
use crate::tools::WorkMaterial;

#[derive(Clone)]
pub struct SetStockMaterial {
    /// The stock entity that the active setup works on, at construction.
    stock_name: String,
    prev: Option<WorkMaterial>,
    /// The setups on this block that ran a material of their own since a project of before.
    own: Vec<String>,
    next: Option<WorkMaterial>,
    /// How many operations have other numbers in the material (`commands::follow` moves them).
    moved: usize,
    kept: Vec<(String, String)>,
    /// The operations with a speed or a feed that the user typed: the label, "S2400 F600".
    typed: Vec<(String, String)>,
}

impl SetStockMaterial {
    /// Refused by name when the active setup has no stock yet, or the
    /// stock already states `next`.
    pub fn new(world: &World, next: Option<WorkMaterial>) -> Result<Self, CommandError> {
        let active = setup::active(world);
        let stock_name = stock_material::block_of(world, active.as_deref());
        let Some(stock) = model::find_by_name(world, &stock_name).filter(|e| model::is_stock(world, e)) else {
            return Err(CommandError::Invalid(format!("no stock '{stock_name}' - set the stock first")));
        };
        let prev = stock_material::of_entity(world, &stock);
        let mut own = setup::names(world);
        own.retain(|name| stock_material::keeps_its_own(world, Some(name)) && stock_material::block_of(world, Some(name)) == stock_name);
        if prev == next && own.is_empty() {
            return Err(CommandError::Invalid(format!("'{stock_name}' already states that workpiece material")));
        }
        let material = next.or_else(|| crate::cutting::material_of(world));
        let (mut moved, mut kept, mut typed) = (0, Vec::new(), Vec::new());
        for (name, e) in model::named_entities(world) {
            let Some(op) = model::operation_of(world, &e) else { continue };
            // #8143: keyed on the stock entity, so setups that share a stock all follow it.
            if stock_material::block_of(world, op.setup.as_deref()) != stock_name {
                continue;
            }
            let Some(tool) = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t)) else {
                continue;
            };
            let prev_in_force = stock_material::in_force(world, op.setup.as_deref());
            let cut = Cut::of_op(world, &op, &op.tool, &tool);
            let (moves, line) = follow_material(world, &name, &op, &Cut { material: prev_in_force, ..cut }, &Cut { material, ..cut })?;
            moved += usize::from(moves);
            typed.extend(super::follow::typed_pair(world, &name, &op, &tool));
            kept.extend(line);
        }
        Ok(Self { stock_name, prev, own, next, moved, kept, typed })
    }

    /// How many operations the material's rows re-seeded.
    #[must_use]
    pub fn seeded(&self) -> usize {
        self.moved
    }

    /// What the operations kept, for the status line; what moved is in the history
    /// (`History::followed`).
    #[must_use]
    pub fn said(&self) -> String {
        said("", &self.kept)
    }

    /// Each operation that kept a number, and the words on it.
    #[must_use]
    pub fn kept(&self) -> &[(String, String)] {
        &self.kept
    }

    /// What happened, for the user, after the command ran: which operations have other numbers,
    /// whose path is old, and which of his own numbers stand or went down. `moved`:
    /// `History::moves`.
    #[must_use]
    pub fn message(&self, moved: &[Move]) -> String {
        let label = self.next.map_or_else(|| "no material".to_owned(), |m| m.label().to_lowercase());
        let mut out = vec![if self.next.is_some() { format!("Stock is now {label}.") } else { "The stock has no material now.".to_owned() }];
        let (his, others): (Vec<&Move>, Vec<&Move>) = moved.iter().partition(|m| m.typed_feed);
        let many = |n: usize| if n == 1 { "1 operation has a new speed and feed.".to_owned() } else { format!("{n} operations have new speeds and feeds.") };
        if !others.is_empty() {
            out.push(many(others.len()));
        }
        out.extend(his.iter().take(2).map(|m| {
            if let Some((a, b)) = &m.plunge {
                format!("{}: the plunge feed went from F{a} to F{b}, and your F{} stays.", m.name, m.to.1)
            } else if m.from.1 == m.to.1 { format!("{}: the speed went from S{} to S{}, and your F{} stays.", m.name, m.from.0, m.to.0, m.to.1) } else { format!("{}: your feed went from F{} to F{} for {label}.", m.name, m.from.1, m.to.1) }
        }));
        let old = moved.iter().filter(|m| m.had_path).count();
        if old > 0 {
            out.push(if old == 1 { "Generate it again.".to_owned() } else { "Generate them again.".to_owned() });
        }
        let stand: Vec<&(String, String)> = self.typed.iter().filter(|(name, _)| !moved.iter().any(|m| m.name == *name)).collect();
        out.extend(stand.iter().take(2).map(|(name, pair)| format!("{name} keeps your {pair}. Check them for {label}.")));
        let rest = his.len().saturating_sub(2) + stand.len().saturating_sub(2);
        if rest > 0 {
            out.push(format!("{rest} more with your own numbers: check them."));
        }
        out.join(" ")
    }

    /// The stock entity the material was stated on.
    #[must_use]
    pub fn stock_name(&self) -> &str {
        &self.stock_name
    }
}

impl Command for SetStockMaterial {
    fn apply(&self, world: &World) {
        stock_material::land(world, &self.stock_name, self.next);
        self.own.iter().for_each(|name| stock_material::set_own(world, name, false));
    }

    fn invert(&self, world: &World) {
        stock_material::land(world, &self.stock_name, self.prev);
        self.own.iter().for_each(|name| stock_material::set_own(world, name, true));
    }
}
