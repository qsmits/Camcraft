//! A turn of the part in the vise: a quarter turn about Z, or the part turned over.
//! The stock that follows the part turns with it. Each built-in vise that holds the
//! stock closes on it again where it stands, with the parallels in it. The turn and
//! the refits are one undo step.
//!
//! - **The vise stands, the part turns.** A vise keeps its own turn and its height
//!   under the stock. It goes along its jaws with the middle of the stock.
//! - **Refused by name when it cannot be right**: the vise is tilted or does not
//!   touch the stock now, the turned stock is wider than it opens, or the part
//!   would lie at another height in it, or tip.
//! - **Other steel stays** ([`TurnInVise::left`]): the document knows no seat of an
//!   imported fixture, and a plate or a clamp has its own place on the table. The
//!   caller names it.
//! - **A stock that waits for an operation** of an earlier setup is not known yet:
//!   the part turns, nothing else moves, and `seat_check` says so.
//!
//! Provenance: our own composition of this repo's part turn, stock reader and vise
//! fit; holding a part in a vise on parallels is public shop practice.

use flecs_ecs::prelude::World;

use crate::accessory::Accessory;
use crate::commands::{AlignPartToSetup, BatchCommand, Command, CommandError, MoveFixture, SetAccessory, SetVise};
use crate::held_stock::{self, Held, Plan, Range, TOL};
use crate::schema::{FixtureDef, Location};
use crate::setup_turn::TurnPivot;
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails, around};
use crate::{fixture, model};

/// What the turn did to one vise, as it was and as it is, mm: the caller shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Closed {
    pub vise: String,
    pub opening: (f64, f64),
    /// How far the top of the stock stands over the jaws.
    pub above: (f64, f64),
    /// Where the lowest face of the stock lies.
    pub low: (f64, f64),
    pub parallels: Option<ClosedPair>,
}

impl Closed {
    /// Did the jaws or the height change? The vise can also have gone along only.
    #[must_use]
    pub fn moved(&self) -> bool {
        [self.opening, self.above, self.low].iter().any(|(a, b)| (a - b).abs() > TOL)
    }
}

/// The parallels that went with it: real bars, so their height does not change.
#[derive(Clone, Debug, PartialEq)]
pub struct ClosedPair {
    pub name: String,
    pub height: f64,
    pub gap: (f64, f64),
}

/// The part turned, with every vise of the setup closed on it again.
pub struct TurnInVise {
    batch: BatchCommand,
    refitted: Vec<Closed>,
    left: Vec<String>,
}

/// A fixture of the setup, as it stands.
pub(super) struct Placed {
    pub name: String,
    pub def: FixtureDef,
    pub at: Location,
}

/// The fixtures of `setup`, as they stand.
pub(super) fn placed_in(world: &World, setup: Option<&str>) -> Vec<Placed> {
    let read = |(name, e)| Some(Placed { name, def: fixture::def_of(world, &e)?, at: model::transform_of(world, &e).unwrap_or_default() });
    fixture::tagged(world, setup).into_iter().filter_map(read).collect()
}

/// The stock that stands in setup `name` before its first cut: the one that it takes
/// over, or its own as it is. `None` without a stock.
///
/// # Errors
/// It is not known, by name.
pub(super) fn before_the_cut(world: &World, name: &str) -> Result<Option<Held>, String> {
    match held_stock::taken(world, Some(name)) {
        Some(_) => held_stock::rough(world, Some(name)),
        None => held_stock::own(world, Some(name)),
    }
}

/// Does `o` stand between the jaws of vise `p`, which stands at `at` on `plan`?
pub(super) fn inside(p: &ViseParams, at: &Location, plan: &Plan, o: &Placed) -> bool {
    let (jaws, (along, across)) = (vise_grip::jaws(p), plan.local(o.at.pos.x, o.at.pos.y));
    (o.at.pos.z - at.pos.z).abs() <= p.jaw_height && across > jaws.0 && across < jaws.1 && along.abs() < 0.5 * p.jaw_width
}

/// A pair of parallels against both jaws of a vise.
struct Pair {
    name: String,
    height: f64,
    rails: Rails,
    /// Its middle across the frame of the vise is that of the jaws.
    at: Location,
}

/// One vise with the stock between its jaws, before the turn.
pub(super) struct Holding {
    name: String,
    params: ViseParams,
    at: Location,
    pair: Option<Pair>,
    /// The middle of the stock along the jaws, its lowest Z, and the Z where it
    /// lies in the vise.
    middle: f64,
    low: f64,
    high: f64,
    seat: f64,
}

impl TurnInVise {
    /// Turn the part of `setup` by `deg` (about X, then Y, then Z) from where it lies.
    pub fn new(world: &World, setup: &str, deg: [f64; 3], pivot: TurnPivot) -> Result<Self, CommandError> {
        let turn = AlignPartToSetup::turn_by(world, setup, deg, pivot)?;
        let (refits, refitted, left) = refits_after(world, setup, &turn)?;
        let mut steps: Vec<Box<dyn Command>> = vec![Box::new(turn)];
        steps.extend(refits);
        Ok(Self { batch: BatchCommand::new("turn the part", steps), refitted, left })
    }

    /// The vises that closed on the turned stock.
    #[must_use]
    pub fn refitted(&self) -> &[Closed] {
        &self.refitted
    }

    /// The fixtures of the setup that did not move.
    #[must_use]
    pub fn left(&self) -> &[String] {
        &self.left
    }
}

impl Command for TurnInVise {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

type Refits = (Vec<Box<dyn Command>>, Vec<Closed>, Vec<String>);

/// The refits of the vises of `setup` once `turn`, which is not applied yet, has
/// turned the part. Planning leaves the document as it was.
fn refits_after(world: &World, setup: &str, turn: &dyn Command) -> Result<Refits, CommandError> {
    let placed = placed_in(world, Some(setup));
    let all = || placed.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    if placed.iter().all(|p| p.def.vise.is_none()) {
        return Ok((Vec::new(), Vec::new(), all()));
    }
    // Not known yet, or no stock: nothing says where a jaw goes.
    let Ok(Some(before)) = before_the_cut(world, setup) else {
        return Ok((Vec::new(), Vec::new(), all()));
    };
    let held = placed.iter().filter_map(|v| holding(&before, v, &placed).transpose()).collect::<Result<Vec<_>, String>>().map_err(CommandError::Invalid)?;
    turn.apply(world);
    let built = before_the_cut(world, setup)
        .and_then(|h| h.ok_or_else(|| "the setup has no stock".to_owned()))
        .map_err(CommandError::Invalid)
        .and_then(|after| held.iter().try_fold((Vec::new(), Vec::new()), |(mut steps, mut closed), v| {
            closed.push(refit(world, &after, v, &mut steps)?);
            Ok((steps, closed))
        }));
    turn.invert(world);
    let moved: Vec<String> = held.iter().flat_map(|h| std::iter::once(h.name.clone()).chain(h.pair.iter().map(|p| p.name.clone()))).collect();
    let left = all().into_iter().filter(|n| !moved.contains(n)).collect();
    let (steps, closed) = built?;
    Ok((steps, closed, left))
}

/// What vise `v` holds; `None` for a vise with nothing between its jaws.
///
/// # Errors
/// The vise does not stand right now, so nothing says how it stands after the turn.
pub(super) fn holding(h: &Held, v: &Placed, placed: &[Placed]) -> Result<Option<Holding>, String> {
    let Some(p) = v.def.vise.as_ref() else { return Ok(None) };
    let named = |why: String| format!("'{}' {why}", v.name);
    if v.def.plate.mount.is_some() {
        return Err(named("stands on the grid of a plate: take it off, turn the part, and place it again".into()));
    }
    let plan = Plan::of(&v.at).ok_or_else(|| named("is tilted: stand it upright first".into()))?;
    let all = h.whole()?;
    let (jaws, wide) = (vise_grip::jaws(p), around(0.0, p.jaw_width));
    let over = h.faces(&plan, (all.min.z, all.max.z), wide)?;
    if over.is_none_or(|on| on.1.min(jaws.1) - on.0.max(jaws.0) <= TOL) {
        return Ok(None);
    }
    let on = h.faces(&plan, (v.at.pos.z, v.at.pos.z + vise_grip::jaw_reach(p)), wide)?;
    let touches = |on: Range| (on.0 - jaws.0).abs() <= h.tol && (jaws.1 - on.1).abs() <= h.tol;
    // An opening that is not the stock's is the user's own, or the stock changed:
    // it is not written over.
    if !on.is_some_and(touches) {
        let wide = on.map_or_else(String::new, |on| format!(" (open {:.3} mm, and the stock there is {:.3} mm)", jaws.1 - jaws.0, on.1 - on.0));
        return Err(named(format!("does not touch the stock now{wide}, and its opening is not changed by a turn: open it to the stock or seat it on the stock first")));
    }
    let mut pair = None;
    for o in placed.iter().filter(|o| o.name != v.name) {
        match o.def.accessory {
            Some(Accessory::Parallels { height, thickness, length, spacing })
                if inside(p, &v.at, &plan, o) && (spacing + 2.0 * thickness - p.opening).abs() <= TOL && Plan::of(&o.at).is_some_and(|q| q.parallel_to(&plan)) && pair.is_none() =>
            {
                let along = plan.local(o.at.pos.x, o.at.pos.y).0;
                pair = Some(Pair { name: o.name.clone(), height, rails: Rails { thickness, length, along }, at: o.at });
            }
            Some(_) if inside(p, &v.at, &plan, o) => return Err(format!("'{}' stands in '{}' and does not turn with the part: take it out first", o.name, v.name)),
            _ => {}
        }
    }
    let seat = lies_at(h, p, &plan, pair.as_ref(), jaws).map_err(named)?;
    let middle = plan.local(0.5 * (all.min.x + all.max.x), 0.5 * (all.min.y + all.max.y)).0;
    Ok(Some(Holding { name: v.name.clone(), params: p.clone(), at: v.at, pair, middle, low: all.min.z, high: all.max.z, seat }))
}

/// The Z where the stock lies in the vise: on its floor, or on the pair in it.
fn lies_at(h: &Held, p: &ViseParams, plan: &Plan, pair: Option<&Pair>, on: Range) -> Result<f64, String> {
    match pair {
        Some(pair) => pair.rails.seat(h, plan, on, &[]),
        None => vise_grip::floor_seat(h, p, plan, 0.0, on, &[]),
    }
    .map_err(|why| format!("cannot hold it: {why}"))
}

/// The steps that close vise `v` on the turned stock `h`, and what they change.
pub(super) fn refit(world: &World, h: &Held, v: &Holding, out: &mut Vec<Box<dyn Command>>) -> Result<Closed, CommandError> {
    let refused = |why: String| CommandError::Invalid(format!("'{}' cannot hold the new stock: {why}", v.name));
    let all = h.whole().map_err(refused)?;
    let up = all.min.z - v.low;
    let raised = |at: Location, along: f64, plan: &Plan| {
        let (to, from) = (plan.world(along, 0.0), plan.world(0.0, 0.0));
        let mut at = at;
        (at.pos.x, at.pos.y, at.pos.z) = (at.pos.x + to.0 - from.0, at.pos.y + to.1 - from.1, at.pos.z + up);
        at
    };
    let plan = Plan::of(&v.at).ok_or_else(|| refused("it is tilted".into()))?;
    let along = plan.local(0.5 * (all.min.x + all.max.x), 0.5 * (all.min.y + all.max.y)).0 - v.middle;
    let stood = raised(v.at, along, &plan);
    let plan = Plan::of(&stood).ok_or_else(|| refused("it is tilted".into()))?;
    let z = (stood.pos.z, stood.pos.z + vise_grip::jaw_reach(&v.params));
    let on = h.faces(&plan, z, around(0.0, v.params.jaw_width)).map_err(refused)?.ok_or_else(|| refused("its jaws do not reach it".into()))?;
    let (closed, at) = vise_grip::closed_on(&v.params, &plan, &stood, on);
    closed.check().map_err(refused)?;
    let seat = lies_at(h, &closed, &plan, v.pair.as_ref(), on).map_err(refused)?;
    if ((seat - all.min.z) - (v.seat - v.low)).abs() > h.tol {
        return Err(refused(format!("it would lie {:.3} mm higher or lower in the vise: place the vise again after the turn", ((seat - all.min.z) - (v.seat - v.low)).abs())));
    }
    out.push(Box::new(SetVise::new(world, &v.name, closed.clone())?));
    out.push(Box::new(MoveFixture::locating(world, &v.name, at)?));
    let reach = vise_grip::jaw_reach(&v.params);
    let mut said = Closed {
        vise: v.name.clone(),
        opening: (v.params.opening, closed.opening),
        above: (v.high - v.at.pos.z - reach, all.max.z - at.pos.z - reach),
        low: (v.low, all.min.z),
        parallels: None,
    };
    if let Some(pair) = &v.pair {
        let Rails { thickness, length, .. } = pair.rails;
        let spacing = closed.opening - 2.0 * thickness;
        let params = Accessory::Parallels { height: pair.height, thickness, length, spacing };
        params.check().map_err(|why| refused(format!("the parallels do not fit in it: {why}")))?;
        let mut to = raised(pair.at, 0.0, &plan);
        (to.pos.x, to.pos.y) = plan.world(pair.rails.along, 0.5 * (on.0 + on.1));
        out.push(Box::new(SetAccessory::new(world, &pair.name, params)?));
        out.push(Box::new(MoveFixture::locating(world, &pair.name, to)?));
        said.parallels = Some(ClosedPair { name: pair.name.clone(), height: pair.height, gap: (v.params.opening - 2.0 * thickness, spacing) });
    }
    Ok(said)
}

/// A self-centering vise with a grip step `deep` mm high in its jaws.
#[cfg(test)]
pub(super) fn grip_step(deep: f64) -> ViseParams {
    let mut all = crate::vise::presets().map(|s| s.half_open());
    let mut p = all.find(|p| matches!(p.style, crate::vise::ViseStyle::SelfCentering(_)) && p.max_opening >= 100.0).expect("a self-centering vise");
    if let crate::vise::ViseStyle::SelfCentering(sc) = &mut p.style {
        (sc.lip_height, sc.lip_depth, sc.grip_depth, sc.grip_width) = (0.0, 0.0, deep, 1.5);
    }
    p
}

#[cfg(test)]
#[path = "vise_refit_tests.rs"]
mod tests;
