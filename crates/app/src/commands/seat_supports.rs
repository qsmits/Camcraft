//! What a vise stands on, when "Seat on the stock" moves it (#8387): the plate or the
//! riser under it goes along, or it stays and the command says why.
//!
//! - **The stack moves as one, or it stays.** The stack is all that the moved vises rest on
//!   or are bolted to, down to the lowest fixture, with all that stands on those. No
//!   part of it moves alone: that would move a gap to another place, or lift a fixture off.
//! - **Nothing at the stock goes along.** A clamp on the part or a vise that holds it stands
//!   right where it is. A plate under it then stays.
//! - **The limit of the carriers holds here too** (`seat_check::most_lift`): over what was cut
//!   off under the part, a fixture can be missing.
//! - **Down only where the machine states its table**, and not below it. No fixture and no
//!   other fact of the document says what is under the lowest fixture.
//! - **What stays is said**, with each gap that the step leaves. The stack check of the post
//!   (`fixture_stack`) holds that gap as before.
//!
//! Provenance: our own design; a vise that is bolted to a subplate or stands on a riser is
//! plain shop practice (machine-tool handbooks).

use flecs_ecs::prelude::World;

use super::rehearsal::Rehearsal;
use crate::commands::{CommandError, MoveFixture};
use crate::fixture_stack::rests::{open_gaps, rests};
use crate::geometry::{Aabb, Point3};
use crate::held_stock::{self, TOL};
use crate::plate::mount;
use crate::schema::Location;
use crate::seat_check::{Finding, Step, most_lift};
use crate::{fixture, model};

/// The stack under a vise, and how far it goes.
pub(super) struct Stack {
    /// Every fixture of it.
    names: Vec<String>,
    /// Those that no other fixture of the stack carries by its bolts.
    lead: Vec<String>,
    by: Point3,
}

/// What comes along with a vise.
pub(super) enum Along {
    /// Nothing is under it, or it keeps its height.
    Nothing,
    Moves(Stack),
    /// Why the stack stays.
    Stays(String),
}

fn pose(world: &World, name: &str) -> Option<Location> {
    model::find_by_name(world, name).and_then(|e| model::transform_of(world, &e))
}

fn bolted_to(world: &World, name: &str) -> Option<String> {
    let e = model::find_by_name(world, name)?;
    fixture::def_of(world, &e)?.plate.mount.map(|m| m.plate)
}

/// `'a'`, or `'a', 'b'`.
fn quoted(names: &[String]) -> String {
    format!("'{}'", names.join("', '"))
}

fn stays(names: &[String], why: &str) -> String {
    format!(
        "{} {}: {why}",
        quoted(names),
        if names.len() == 1 {
            "stays where it is"
        } else {
            "stay where they are"
        }
    )
}

/// The stack under the vise that `finding` moves in `setup`.
pub(super) fn of(world: &World, setup: Option<&str>, finding: &Finding) -> Along {
    let name = finding.fixture.as_str();
    let vise = model::find_by_name(world, name)
        .and_then(|e| fixture::def_of(world, &e))
        .is_some_and(|d| d.vise.is_some());
    if !vise {
        return Along::Nothing;
    }
    let moves: Vec<(&str, Location)> = finding
        .steps
        .iter()
        .filter_map(|s| {
            if let Step::Move(n, at) = s {
                Some((n.as_str(), *at))
            } else {
                None
            }
        })
        .collect();
    let Some((from, to)) = pose(world, name).zip(moves.iter().find(|m| m.0 == name).map(|m| m.1))
    else {
        return Along::Nothing;
    };
    if (to.pos.z - from.pos.z).abs() <= TOL {
        return Along::Nothing;
    }
    let here: Vec<String> = fixture::tagged(world, setup)
        .into_iter()
        .map(|(n, _)| n)
        .collect();
    let Some(mut on) = rests(world, setup) else {
        return Along::Stays(format!(
            "what stands under '{name}' stays where it is: the fixtures have too many faces to read what stands on what"
        ));
    };
    on.extend(
        here.iter()
            .filter_map(|n| bolted_to(world, n).map(|p| (n.clone(), p))),
    );
    let own = |n: &str| moves.iter().any(|m| m.0 == n);
    let mut names: Vec<String> = Vec::new();
    // The vises are asked for what is under them only, the rest for both ways.
    let mut ask: Vec<String> = moves.iter().map(|m| m.0.to_owned()).collect();
    while let Some(n) = ask.pop() {
        let under = on.iter().filter(|(up, _)| *up == n).map(|(_, low)| low);
        let over = on
            .iter()
            .filter(|(_, low)| *low == n && !own(&n))
            .map(|(up, _)| up);
        for next in under.chain(over) {
            if !own(next) && !names.contains(next) {
                names.push(next.clone());
                ask.push(next.clone());
            }
        }
    }
    names.sort();
    if names.is_empty() {
        return Along::Nothing;
    }
    let bolted = |n: &str| bolted_to(world, n).is_some_and(|p| names.contains(&p));
    // Bolts keep their hole: the plate goes the whole way of its vise, not only up.
    let whole = bolted(name) && from.rot == to.rot;
    let by = Point3::new(
        if whole { to.pos.x - from.pos.x } else { 0.0 },
        if whole { to.pos.y - from.pos.y } else { 0.0 },
        to.pos.z - from.pos.z,
    );
    if let Some(why) = stopped(world, setup, &here, &names, by) {
        return Along::Stays(stays(&names, &why));
    }
    let lead = names.iter().filter(|n| !bolted(n)).cloned().collect();
    Along::Moves(Stack { names, lead, by })
}

/// Why the stack `names` must not go `by`, read from the document as it stands.
fn stopped(
    world: &World,
    setup: Option<&str>,
    here: &[String],
    names: &[String],
    by: Point3,
) -> Option<String> {
    let away = |n: &String| !here.contains(n);
    let foreign = names.iter().find(|n| away(n)).cloned().or_else(|| {
        names
            .iter()
            .flat_map(|n| mount::riders(world, n))
            .find(away)
    });
    if let Some(n) = foreign {
        return Some(format!(
            "'{n}' is bolted to the stack and stands in another setup"
        ));
    }
    let held = match held_stock::standing(world, setup) {
        Ok(Some(held)) => held,
        Ok(None) => return Some("the setup has no stock".to_owned()),
        Err(why) => return Some(why),
    };
    let stock = match held.whole() {
        Ok(stock) => stock,
        Err(why) => return Some(why),
    };
    let at_stock = |n: &&String| {
        let Some(b) =
            model::find_by_name(world, n).and_then(|e| model::entity_world_aabb(world, &e))
        else {
            return true;
        };
        near(&b, Point3::ZERO, &stock) || near(&b, by, &stock)
    };
    if let Some(n) = names.iter().find(at_stock) {
        return Some(format!("'{n}' stands at the stock"));
    }
    if by.z > most_lift(&stock, &held) {
        return Some(format!(
            "a lift of {:.3} mm is more than was cut off under the part, so a fixture can be missing",
            by.z
        ));
    }
    (by.z < 0.0 && fixture::table_box(world, setup).is_none()).then(|| {
        "the machine states no table, so nothing shows what is under the lowest fixture".to_owned()
    })
}

/// Does box `b`, moved `by`, touch the box of the stock?
fn near(b: &Aabb, by: Point3, stock: &Aabb) -> bool {
    let meets = |lo: f64, hi: f64, by: f64, low: f64, high: f64| {
        lo + by <= high + TOL && hi + by >= low - TOL
    };
    meets(b.min.x, b.max.x, by.x, stock.min.x, stock.max.x)
        && meets(b.min.y, b.max.y, by.y, stock.min.y, stock.max.y)
        && meets(b.min.z, b.max.z, by.z, stock.min.z, stock.max.z)
}

impl Stack {
    /// Move it on the twin. What is bolted to a plate goes with that plate.
    pub(super) fn run(&self, r: &mut Rehearsal) -> Result<(), CommandError> {
        for n in &self.lead {
            let Some(at) = pose(r.world(), n) else {
                return Err(CommandError::NotFound(n.clone()));
            };
            let to = Point3::new(
                at.pos.x + self.by.x,
                at.pos.y + self.by.y,
                at.pos.z + self.by.z,
            );
            r.run(MoveFixture::locating(
                r.world(),
                n,
                Location { pos: to, ..at },
            )?);
        }
        Ok(())
    }

    /// Why it must not stand there, once all steps ran.
    pub(super) fn wrong(&self, r: &Rehearsal, setup: Option<&str>) -> Option<String> {
        if let Some((_, why)) = r.clash() {
            return Some(stays(&self.names, &why));
        }
        if self.by.z >= 0.0 {
            return None;
        }
        let below = fixture::below_the_table(r.world(), setup)
            .into_iter()
            .find(|(n, _)| self.names.contains(n));
        below.map(|(n, by)| {
            stays(
                &self.names,
                &format!("'{n}' would end {by:.3} mm below the table"),
            )
        })
    }
}

/// The gaps that the steps made, in words: a fixture that had none before.
pub(super) fn new_gaps(world: &World, r: &Rehearsal, setup: Option<&str>) -> Vec<String> {
    let was = open_gaps(world, setup);
    let new = open_gaps(r.world(), setup)
        .into_iter()
        .filter(|g| !was.iter().any(|w| w.fixture == g.fixture));
    new.map(|g| match g.word.gap {
        Some(gap) if gap > 0.0 => format!(
            "'{}' then stands {gap:.3} mm over '{}'",
            g.fixture, g.word.over
        ),
        _ => format!(
            "the gap between '{}' and '{}' is then not known",
            g.fixture, g.word.over
        ),
    })
    .collect()
}
