//! Seat a fixture at the machined stock again (#8305): the vise and the
//! parallels in it, a chuck, or a plate with its mod vise, in ONE undo unit.
//! The user runs it on a finding of `seat_check`; nothing else moves a
//! placed fixture. The other answer to a finding is [`ConfirmHang`]: the part
//! hangs in the jaws at the height that the document shows.
//!
//! Provenance: our own composition of the vise, accessory and move commands
//! over `seat_check`'s steps.

use flecs_ecs::prelude::World;

use crate::commands::{BatchCommand, Command, CommandError, MoveFixture, RefitModVise, SetAccessory, SetVise};
use crate::schema::FixtureDef;
use crate::seat_check::{self, Finding, Level, Step};

/// Seat a fixture again.
pub struct SeatFixture {
    batch: BatchCommand,
    finding: Finding,
}

/// The finding that holds fixture `name`, or why there is none.
fn found(world: &World, name: &str) -> Result<Finding, CommandError> {
    if let Some(f) = seat_check::findings(world).into_iter().find(|f| f.fixture == name && f.level == Level::Hold) {
        return Ok(f);
    }
    let e = crate::model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
    let def = crate::fixture::def_of(world, &e).ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a fixture")))?;
    Err(CommandError::Invalid(match crate::held_stock::held(world, def.setup.as_deref()) {
        Err(why) => format!("'{name}': {why}"),
        Ok(None) if crate::model::stock_world_aabb_for(world, def.setup.as_deref()).is_none() => {
            format!("'{name}' is in a setup with no stock: set the stock first (Stock page)")
        }
        // Not judged is not seated (#8378).
        Ok(_) => match seat_check::findings(world).into_iter().find(|f| f.fixture == name && f.level == Level::Unchecked) {
            Some(f) => format!("the seat of '{name}' is not known, so there is nothing to seat: {}", f.what),
            None if !seat_check::has_seat(&def) => format!("the document does not know the seat of '{name}', so there is nothing to seat"),
            None => format!("'{name}' stands at its stock already"),
        },
    }))
}

impl SeatFixture {
    /// Refused by name: `name` stands at the stock already (or its stock is
    /// not known), it cannot hold the stock as it is, or a step is refused.
    /// Planning leaves the document as it was.
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        let finding = found(world, name)?;
        if !finding.seats() {
            let why = finding.refusal.clone().unwrap_or_else(|| finding.what.clone());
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
        // CamCraft puts it there: it goes with a later change of the stock.
        if let Some(mark) = super::vise_follow::MarkFitted::of_vise(world, name) {
            steps.push(Box::new(mark));
        }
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

/// The user's word that the part hangs in the jaws of a fixture with a gap
/// under it, as the document shows it: one undo step. It stands for the
/// numbers of now only (`seat_check::Hang`). For a seat that the document cannot
/// judge it is the word that the user looked at the machine.
pub struct ConfirmHang {
    name: String,
    unseen: bool,
    prev: FixtureDef,
    next: FixtureDef,
}

impl ConfirmHang {
    /// Refused by name: there is no gap under the part, or a jaw does not
    /// touch it (then no height makes the model right).
    pub fn new(world: &World, name: &str) -> Result<Self, CommandError> {
        // A hold first, then what is only said.
        let mut all = seat_check::findings(world);
        all.retain(|f| f.fixture == name && f.hang.is_some());
        all.sort_by_key(|f| f.level != Level::Hold);
        let finding = all.into_iter().next().map_or_else(|| found(world, name), Ok)?;
        let unseen = finding.held_unseen();
        let Some(hang) = finding.hang else {
            return Err(CommandError::Invalid(format!("'{name}': the word covers only a gap under the part: {}", finding.what)));
        };
        let e = crate::model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        let prev = crate::fixture::def_of(world, &e).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
        Ok(Self { name: name.to_owned(), unseen, next: FixtureDef { hangs: Some(hang), ..prev.clone() }, prev })
    }

    /// The word is that something which is not in the model holds the part.
    #[must_use]
    pub fn held_unseen(&self) -> bool {
        self.unseen
    }

    fn write(&self, world: &World, def: &FixtureDef) {
        if let Some(e) = crate::model::find_by_name(world, &self.name) {
            e.entity_view(world).set(def.clone());
        }
    }
}

impl Command for ConfirmHang {
    fn apply(&self, world: &World) {
        self.write(world, &self.next);
    }

    fn invert(&self, world: &World) {
        self.write(world, &self.prev);
    }
}
