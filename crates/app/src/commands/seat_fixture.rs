//! Seat a fixture at the machined stock again (#8305): the vise and the
//! parallels in it, a chuck, or a plate with its mod vise, in ONE undo unit.
//! The user runs it on a finding of `seat_check`; nothing else moves a
//! placed fixture.
//!
//! Provenance: our own composition of the vise, accessory and move commands
//! over `seat_check`'s steps.

use flecs_ecs::prelude::World;

use crate::commands::{BatchCommand, Command, CommandError, MoveFixture, RefitModVise, SetAccessory, SetVise};
use crate::seat_check::{self, Finding, Step};

/// Seat a fixture again.
pub struct SeatFixture {
    batch: BatchCommand,
    finding: Finding,
}

impl SeatFixture {
    /// Refused by name: `name` stands at the stock already (or its stock is
    /// not known), it cannot hold the stock as it is, or a step is refused.
    /// Planning leaves the document as it was.
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let Some(finding) = seat_check::findings(world).into_iter().find(|f| f.fixture == name) else {
            let setup = crate::model::find_by_name(world, name)
                .ok_or_else(|| CommandError::NotFound(name.to_owned()))
                .map(|e| crate::fixture::def_of(world, &e).and_then(|d| d.setup))?;
            return Err(CommandError::Invalid(match crate::held_stock::held(world, setup.as_deref()) {
                Err(why) => format!("'{name}': {why}"),
                Ok(_) => format!("'{name}' stands at its stock already"),
            }));
        };
        if let Some(why) = &finding.refusal {
            return Err(CommandError::Invalid(format!("'{name}' cannot be seated again as it is: {why}")));
        }
        let mut steps: Vec<Box<dyn Command>> = Vec::new();
        let mut built = Ok(());
        // A refit reads the plate where it then stands; no other step does.
        let staged = finding.steps.iter().any(|s| matches!(s, Step::Refit(_)));
        for step in &finding.steps {
            match command(world, step) {
                Ok(c) => {
                    if staged {
                        c.apply(world);
                    }
                    steps.push(c);
                }
                Err(e) => {
                    built = Err(e);
                    break;
                }
            }
        }
        for c in steps.iter().rev().filter(|_| staged) {
            c.invert(world);
        }
        built?;
        Ok(Self { batch: BatchCommand::new(format!("seat {name} on the stock"), steps), finding })
    }

    /// What was found, and what the command changes.
    #[must_use]
    pub fn finding(&self) -> &Finding {
        &self.finding
    }
}

fn command(world: &World, step: &Step) -> Result<Box<dyn Command>, CommandError> {
    Ok(match step {
        Step::Vise(n, p) => Box::new(SetVise::new(world, n, (**p).clone())?),
        Step::Accessory(n, a) => Box::new(SetAccessory::new(world, n, a.clone())?),
        Step::Move(n, at) => Box::new(MoveFixture::locating(world, n, *at)?),
        Step::Refit(n) => Box::new(RefitModVise::to_partner(world, n)?),
    })
}

impl Command for SeatFixture {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}
