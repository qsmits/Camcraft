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
//! - **A second vise with nothing in it** goes up with the vise that is seated (the check
//!   gives that step). On the same stack it goes the whole way of the stack and keeps its
//!   hole. On a stack of its own that stack goes up with it, never sideways, and each stack
//!   goes or stays by itself.
//! - **What stays is said**, with all that the step leaves wrong (`seat_left`). The stack
//!   check of the post (`fixture_stack`) holds a gap as before.
//!
//! Provenance: our own design; a vise that is bolted to a subplate or stands on a riser is
//! plain shop practice (machine-tool handbooks).

use flecs_ecs::prelude::World;

use super::rehearsal::Rehearsal;
use super::seat_left::bolted_to;
use crate::commands::{CommandError, MoveFixture};
use crate::fixture_stack::rests::rests;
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
    /// The vises of it that the finding moves also when the stack stays.
    spare: Vec<String>,
    by: Point3,
}

fn pose(world: &World, name: &str) -> Option<Location> {
    model::find_by_name(world, name).and_then(|e| model::transform_of(world, &e))
}

/// Who stands on whom in one setup, by contact and by bolts: the upper one first.
struct Tree {
    on: Vec<(String, String)>,
    /// What the finding moves itself, the vise that is seated first of all.
    own: Vec<String>,
}

impl Tree {
    /// All that `seeds` stand on, with what stands on that. What the finding moves for the
    /// seated vise is asked for what is under it only, and is no part of the answer.
    fn stack(&self, seeds: &[String]) -> Vec<String> {
        let own = |n: &String| self.own.contains(n);
        let mut names: Vec<String> = seeds.iter().filter(|n| !own(n)).cloned().collect();
        let mut ask = seeds.to_vec();
        while let Some(n) = ask.pop() {
            let under = self.on.iter().filter(|(up, _)| *up == n).map(|(_, low)| low);
            let over = self.on.iter().filter(|(_, low)| *low == n && !own(&n)).map(|(up, _)| up);
            for next in under.chain(over) {
                if !own(next) && !names.contains(next) {
                    names.push(next.clone());
                    ask.push(next.clone());
                }
            }
        }
        names.sort();
        names
    }
}

/// The stacks that go along with the vise that `finding` moves in `setup`, its own one
/// first, and why each other one stays.
pub(super) fn of(world: &World, setup: Option<&str>, finding: &Finding) -> (Vec<Stack>, Vec<String>) {
    let (mut go, mut stay) = (Vec::new(), Vec::new());
    let name = finding.fixture.as_str();
    let is_vise = |n: &str| model::find_by_name(world, n).and_then(|e| fixture::def_of(world, &e)).is_some_and(|d| d.vise.is_some());
    if !is_vise(name) {
        return (go, stay);
    }
    let moves: Vec<(&str, Location)> = finding.steps.iter().filter_map(|s| if let Step::Move(n, at) = s { Some((n.as_str(), *at)) } else { None }).collect();
    let Some((from, to)) = pose(world, name).zip(moves.iter().find(|m| m.0 == name).map(|m| m.1)) else { return (go, stay) };
    // Bolts keep their hole: the plate goes the whole way of its vise, not only up.
    let whole = bolted_to(world, name).is_some() && from.rot == to.rot;
    let up = Point3::new(0.0, 0.0, to.pos.z - from.pos.z);
    let by = if whole { Point3::new(to.pos.x - from.pos.x, to.pos.y - from.pos.y, up.z) } else { up };
    if [by.x, by.y, by.z].iter().all(|d| d.abs() <= TOL) {
        return (go, stay);
    }
    let here: Vec<String> = fixture::tagged(world, setup).into_iter().map(|(n, _)| n).collect();
    let Some(mut on) = rests(world, setup) else {
        stay.push(format!("what stands under '{name}' stays where it is: the fixtures have too many faces to read what stands on what"));
        return (go, stay);
    };
    on.extend(here.iter().filter_map(|n| bolted_to(world, n).map(|p| (n.clone(), p))));
    let (spare, own): (Vec<String>, Vec<String>) = moves.iter().map(|m| m.0.to_owned()).partition(|n| n != name && is_vise(n));
    let tree = Tree { on, own };
    let mut add = |names: Vec<String>, by: Point3| {
        let bolted = |n: &str| bolted_to(world, n).is_some_and(|p| names.contains(&p));
        let lead = names.iter().filter(|n| !bolted(n)).cloned().collect();
        let spare = names.iter().filter(|n| spare.contains(n)).cloned().collect();
        let stack = Stack { names, lead, spare, by };
        match stack.stopped(world, setup, &here) {
            Some(why) => stay.push(stack.stays(&why)),
            None => go.push(stack),
        }
    };
    let first = tree.stack(&tree.own);
    let mut done = first.clone();
    if !first.is_empty() {
        add(first, by);
    }
    // It goes up with the vise. That gives its own plate no reason to go sideways.
    for s in &spare {
        if done.contains(s) || !tree.on.iter().any(|(n, _)| n == s) {
            continue;
        }
        let names = tree.stack(std::slice::from_ref(s));
        done.extend(names.iter().cloned());
        add(names, up);
    }
    (go, stay)
}

/// Does box `b`, moved `by`, touch the box of the stock?
fn near(b: &Aabb, by: Point3, stock: &Aabb) -> bool {
    let meets = |lo: f64, hi: f64, by: f64, low: f64, high: f64| lo + by <= high + TOL && hi + by >= low - TOL;
    meets(b.min.x, b.max.x, by.x, stock.min.x, stock.max.x)
        && meets(b.min.y, b.max.y, by.y, stock.min.y, stock.max.y)
        && meets(b.min.z, b.max.z, by.z, stock.min.z, stock.max.z)
}

impl Stack {
    /// Does it take fixture `name` along?
    pub(super) fn has(&self, name: &str) -> bool {
        self.names.iter().any(|n| n == name)
    }

    /// The words that it stays. A vise that the finding moves does not stay with it.
    pub(super) fn stays(&self, why: &str) -> String {
        let names: Vec<&str> = self.names.iter().filter(|n| !self.spare.contains(n)).map(String::as_str).collect();
        format!("'{}' {}: {why}", names.join("', '"), if names.len() == 1 { "stays where it is" } else { "stay where they are" })
    }

    /// Why it must not go, read from the document as it stands. `here`: the fixtures of the setup.
    fn stopped(&self, world: &World, setup: Option<&str>, here: &[String]) -> Option<String> {
        let (names, by) = (&self.names, self.by);
        let away = |n: &String| !here.contains(n);
        let foreign = names.iter().find(|n| away(n)).cloned().or_else(|| names.iter().flat_map(|n| mount::riders(world, n)).find(away));
        if let Some(n) = foreign {
            return Some(format!("'{n}' is bolted to the stack and stands in another setup"));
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
        // The finding moves a spare vise up also without the stack, but never sideways.
        let level = by.x.abs() <= TOL && by.y.abs() <= TOL;
        let at_stock = |n: &&String| {
            let Some(b) = model::find_by_name(world, n).and_then(|e| model::entity_world_aabb(world, &e)) else { return true };
            !(level && self.spare.contains(n)) && (near(&b, Point3::ZERO, &stock) || near(&b, by, &stock))
        };
        if let Some(n) = names.iter().find(at_stock) {
            return Some(format!("'{n}' stands at the stock"));
        }
        if by.z > most_lift(&stock, &held) {
            return Some(format!("a lift of {:.3} mm is more than was cut off under the part, so a fixture can be missing", by.z));
        }
        (by.z < -TOL && fixture::table_box(world, setup).is_none())
            .then(|| "the machine states no table, so nothing shows what is under the lowest fixture".to_owned())
    }

    /// Move it on the twin. What is bolted to a plate goes with that plate.
    pub(super) fn run(&self, r: &mut Rehearsal) -> Result<(), CommandError> {
        for n in &self.lead {
            let Some(at) = pose(r.world(), n) else { return Err(CommandError::NotFound(n.clone())) };
            let to = Point3::new(at.pos.x + self.by.x, at.pos.y + self.by.y, at.pos.z + self.by.z);
            r.run(MoveFixture::locating(r.world(), n, Location { pos: to, ..at })?);
        }
        Ok(())
    }
}

/// Why `stacks` must not stand where they went, once all steps ran.
pub(super) fn wrong(stacks: &[&Stack], r: &Rehearsal, setup: Option<&str>) -> Option<String> {
    if let Some((_, why)) = r.clash() {
        return Some(why);
    }
    let down = |n: &str| stacks.iter().any(|s| s.by.z < -TOL && s.has(n));
    let below = fixture::below_the_table(r.world(), setup).into_iter().find(|(n, _)| down(n));
    below.map(|(n, by)| format!("'{n}' would end {by:.3} mm below the table"))
}
