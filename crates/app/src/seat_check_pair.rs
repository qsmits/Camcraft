//! Parallels in a vise that do not stand where they carry the part (#9452). A fit of
//! before #9422 put the pair of a self-centering vise half the jaw opening off the
//! middle, and a project keeps it there: the checks then read its steel in the wrong
//! place, so a drill into the real pair posts.
//!
//! - **Right is one of two**: each bar against its jaw, or both bars between the jaws
//!   and under the stock, with their top at it. The second is a pair that somebody
//!   placed by hand.
//! - **One that carries is enough.** A second pair that lies lower beside or under it is
//!   not judged, and neither is one beside a block with its top at the stock.
//! - **Only in a vise that has stock between its jaws.** A pair in a spare vise, or
//!   beside a vise, is not judged here. A vise with a grip step takes no parallels.
//! - **Also in a document that names no setup**: there the stock is read by its box.
//! - The finding is on the pair, and its steps move the pair only.
//!
//! Provenance: our own geometry; a pair against both jaws is plain vise practice
//! (machine-tool handbooks).

use flecs_ecs::prelude::World;

use super::{Finding, Level, Steel, Step, finding};
use crate::accessory::Accessory;
use crate::geometry::{Aabb, Point3};
use crate::held_stock::{Foot, Held, Plan, Range, TOL};
use crate::machine::Kind;
use crate::schema::Location;
use crate::vise::ViseParams;
use crate::vise_grip::{self, around};
use crate::{fixture, model, part_in_spindle};

/// The stable name of the finding.
pub(super) const KIND: &str = "fixture_pair_off_the_jaws";
/// The way out, after what was found.
pub(super) const WAY_OUT: &str = ". The checks read their steel in the wrong place: fit them in the vise again";

/// What is known of the stock.
pub(super) enum Stock<'a> {
    Held(&'a Held, Aabb),
    Box(Aabb),
}

impl Stock<'_> {
    fn whole(&self) -> &Aabb {
        match self {
            Stock::Held(_, b) | Stock::Box(b) => b,
        }
    }

    fn tol(&self) -> f64 {
        if let Stock::Held(h, _) = self { h.tol } else { TOL }
    }

    /// The lowest Z of the stock over `foot`; `None` when nothing is over it.
    fn low(&self, plan: &Plan, foot: Foot) -> Option<f64> {
        match self {
            Stock::Held(h, _) => h.heights(plan, foot).map(|r| r.0),
            Stock::Box(b) => {
                let (x, y) = span(b, plan);
                (shared(x, foot.0) > TOL && shared(y, foot.1) > TOL).then_some(b.min.z)
            }
        }
    }
}

/// How much two ranges share; negative with a gap between them.
fn shared(a: Range, b: Range) -> f64 {
    a.1.min(b.1) - a.0.max(b.0)
}

/// The box as `plan` sees it: along, and across.
fn span(b: &Aabb, plan: &Plan) -> (Range, Range) {
    let corners = [(b.min.x, b.min.y), (b.max.x, b.min.y), (b.min.x, b.max.y), (b.max.x, b.max.y)].map(|(x, y)| plan.local(x, y));
    let wide = |k: fn(&(f64, f64)) -> f64| corners.iter().map(k).fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(v), r.1.max(v)));
    (wide(|c| c.0), wide(|c| c.1))
}

/// The pairs of `steel` that do not stand right, each with the vise it lies in.
pub(super) fn judge(setup: &str, from: &str, steel: &[Steel], stock: &Stock) -> Vec<(Finding, String)> {
    let vises = || steel.iter().filter_map(|v| v.def.vise.as_ref().map(|p| (v, p)));
    let mut out = Vec::new();
    // The vises in which something is shown to carry the part.
    let mut carried: Vec<&str> = vises().filter(|(v, p)| steel.iter().any(|t| block_carries(t, v, p, stock))).map(|(v, _)| v.name.as_str()).collect();
    for t in steel {
        let Some(Accessory::Parallels { height, thickness, length, spacing }) = t.def.accessory else { continue };
        let own = Plan::of(&t.at);
        // By each vise that it lies in: right in one of them is right.
        let mut wrong: Option<(Finding, String)> = None;
        let mut right = false;
        for (v, p) in vises().filter(|(_, p)| p.seat_height() <= 0.0) {
            let Some(plan) = Plan::of(&v.at).filter(|q| own.is_some_and(|o| o.parallel_to(q))) else { continue };
            let jaws = vise_grip::jaws(p);
            let (along, across) = plan.local(t.at.pos.x, t.at.pos.y);
            let bars = [-1.0, 1.0].map(|side| around(across + side * 0.5 * (spacing + thickness), thickness));
            let over = t.at.pos.z - v.at.pos.z;
            let lies = bars.iter().any(|b| shared(*b, jaws) > TOL) && along.abs() < 0.5 * (p.jaw_width + length) && over > -p.base_height && over < p.jaw_height;
            let (x, y) = span(stock.whole(), &plan);
            let holds = shared(y, jaws) > TOL && shared(x, around(0.0, p.jaw_width)) > TOL;
            if !lies || !holds {
                continue;
            }
            let off = (bars[0].0 - jaws.0).abs().max((bars[1].1 - jaws.1).abs());
            let top = t.at.pos.z + height;
            let carries = |b: &Range| {
                let between = b.0 >= jaws.0 - TOL && b.1 <= jaws.1 + TOL;
                between && stock.low(&plan, (around(along, length), *b)).is_some_and(|low| (low - top).abs() <= stock.tol())
            };
            if off <= TOL || bars.iter().all(carries) {
                carried.push(&v.name);
                right = true;
                break;
            }
            let what = format!("they lie in the vise '{}' and stand {off:.3} mm off their place against its jaws, and do not carry the stock there", v.name);
            let mut f = finding(&t.name, setup, from, Level::Hold, KIND, what);
            let pair = Accessory::Parallels { height, thickness, length, spacing: p.opening - 2.0 * thickness };
            match pair.check() {
                Ok(()) => {
                    let (px, py) = plan.world(along, 0.5 * (jaws.0 + jaws.1));
                    // Sizes that do not change are not written: that asks for a review.
                    if (p.opening - 2.0 * thickness - spacing).abs() > TOL {
                        f.steps.push(Step::Accessory(t.name.clone(), pair));
                    }
                    f.steps.push(Step::Move(t.name.clone(), Location { pos: Point3::new(px, py, v.at.pos.z), rot: t.at.rot }));
                }
                Err(why) => f.refusal = Some(why),
            }
            wrong = Some((f, v.name.clone()));
        }
        out.extend(wrong.filter(|_| !right));
    }
    out.retain(|(_, vise)| !carried.contains(&vise.as_str()));
    out
}

/// Is `t` a block between the jaws of the vise `v` with its top at the stock over it?
fn block_carries(t: &Steel, v: &Steel, p: &ViseParams, stock: &Stock) -> bool {
    let Some(Accessory::Block { length, width, height }) = t.def.accessory else { return false };
    let (Some(plan), Some(own)) = (Plan::of(&v.at), Plan::of(&t.at)) else { return false };
    let (along, across) = plan.local(t.at.pos.x, t.at.pos.y);
    let jaws = vise_grip::jaws(p);
    let inside = across > jaws.0 && across < jaws.1 && along.abs() < 0.5 * (p.jaw_width + length);
    let low = stock.low(&own, (around(0.0, length), around(0.0, width)));
    inside && low.is_some_and(|low| (low - t.at.pos.z - height).abs() <= stock.tol())
}

/// The pairs of a document that names no setup: its one stock, by its box.
pub(super) fn of_no_setup(world: &World, out: &mut Vec<Finding>) {
    let Some(stock) = model::stock_world_aabb_for(world, None).filter(|_| part_in_spindle::work_kind(world, None) == Kind::Mill) else { return };
    let read = |(name, e)| {
        let at = model::transform_of(world, &e).unwrap_or_default();
        Some(Steel { name, def: fixture::def_of(world, &e)?, at, solid: None, outline: None, mesh: None })
    };
    let steel: Vec<Steel> = fixture::tagged(world, None).into_iter().filter_map(read).collect();
    out.extend(judge("", "", &steel, &Stock::Box(stock)).into_iter().map(|(f, _)| f));
}
