//! A vise that grips through soft jaws (#8305, `seat_check`): the part meets
//! the faces of the soft jaws, not those of the vise, and in a nest it sits
//! on the nest's floor.
//!
//! The height is judged as for a plain vise. The sides are judged where a
//! soft jaw has no nest. In a nest a part has play by design, and steel in
//! the part is `fixture_carried`'s to refuse.
//!
//! Provenance: our own geometry over `accessory::nest` and the vise frame;
//! soft jaws bored to the part are plain shop practice.

use super::vise_seat::Pair;
use super::{Finding, Scene, Steel, Step, carriers};
use crate::accessory::Accessory;
use crate::held_stock::{Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, around};

/// A soft jaw between the jaws of a vise.
pub(super) struct Soft<'a> {
    steel: &'a Steel,
    width: f64,
    height: f64,
    thickness: f64,
    nest: bool,
    /// On the side of the vise frame's +y.
    fixed_side: bool,
}

/// The soft jaws between the jaws of vise `v`, which stands on `plan`.
pub(super) fn in_the_jaws<'a>(s: &'a Scene, v: &Steel, p: &ViseParams, plan: &Plan) -> Vec<Soft<'a>> {
    let (lo, hi) = vise_grip::jaws(p);
    s.tagged
        .iter()
        .filter_map(|o| {
            let Some(Accessory::SoftJaw { width, height, thickness, spec }) = &o.def.accessory else { return None };
            // Its frame is at its clamping face, its body behind it.
            let b = o.solid?;
            let (along, across) = plan.local(0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y));
            let inside = across > lo && across < hi && along.abs() < 0.5 * (p.width + width);
            let level = o.at.pos.z < v.at.pos.z + p.jaw_height && o.at.pos.z + height > v.at.pos.z;
            (inside && level).then(|| Soft {
                steel: o,
                width: *width,
                height: *height,
                thickness: *thickness,
                nest: spec.nest.is_some(),
                fixed_side: across > 0.5 * (lo + hi),
            })
        })
        .collect()
}

/// The finding on vise `v`, whose part is between the soft jaws `soft`.
pub(super) fn judge(s: &Scene, v: &Steel, p: &ViseParams, plan: &Plan, pairs: &[Pair], soft: &[Soft]) -> Option<Finding> {
    let mut f = s.hold(&v.name);
    let mut jaws = vise_grip::jaws(p);
    for j in soft {
        if j.fixed_side { jaws.1 -= j.thickness } else { jaws.0 += j.thickness }
    }
    // What carries: the highest nest floor, else the parallels or the floor.
    let nests: Vec<(f64, f64)> = soft.iter().filter_map(|j| carriers::gap_over_top(s, j.steel)).collect();
    let up = if let Some((_, gap)) = nests.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0)) {
        gap
    } else {
        let tall = pairs.iter().max_by(|a, b| a.height.total_cmp(&b.height));
        let low = match tall {
            Some(t) => t.rails.lowest(&s.held, plan, jaws),
            None => s.held.heights(plan, (around(0.0, p.width), jaws)).map(|r| r.0),
        };
        low.unwrap_or(s.all.min.z) - v.at.pos.z - tall.map_or(0.0, |t| t.height)
    };
    let up = if up.abs() > TOL { up } else { 0.0 };
    let mut what = Vec::new();
    if up != 0.0 {
        let on = if nests.is_empty() { "where it lies in the vise" } else { "the nest of its soft jaws" };
        what.push(if up > 0.0 {
            format!("the stock that '{}' leaves starts {up:.3} mm over {on}", s.held.from)
        } else {
            format!("the stock that '{}' leaves reaches {:.3} mm under {on}", s.held.from, -up)
        });
    }
    for t in pairs.iter().filter(|t| t.over.abs() > TOL) {
        what.push(format!("the parallels '{}' stand {:.3} mm off its floor", t.steel.name, t.over.abs()));
        f.refusal = Some("set the parallels on its floor".into());
    }
    let mut touch = true;
    for j in soft.iter().filter(|j| !j.nest) {
        let z: Range = (j.steel.at.pos.z + up, j.steel.at.pos.z + up + j.height);
        let on = match s.held.faces(plan, z, around(0.0, j.width)) {
            Ok(on) => on,
            Err(why) => {
                what.push(format!("the grip of '{}' cannot be judged: {why}", j.steel.name));
                touch = false;
                continue;
            }
        };
        let gap = on.map_or(f64::INFINITY, |on| if j.fixed_side { jaws.1 - on.1 } else { on.0 - jaws.0 });
        if gap.abs() <= TOL {
            continue;
        }
        touch = false;
        what.push(if gap.is_finite() {
            format!("the soft jaw '{}' stands {:.3} mm {} the stock", j.steel.name, gap.abs(), if gap > 0.0 { "off" } else { "in" })
        } else {
            format!("the soft jaw '{}' does not reach the stock", j.steel.name)
        });
        f.refusal = Some("the soft jaws do not touch the part: place them and the vise again".into());
    }
    if what.is_empty() {
        return None;
    }
    f.what = what.join(", ");
    f.up = up;
    let steel: Vec<&Steel> = std::iter::once(v).chain(soft.iter().map(|j| j.steel)).chain(pairs.iter().map(|t| t.steel)).collect();
    if up != 0.0 {
        for t in &steel {
            let mut to = t.at;
            to.pos.z += up;
            f.steps.push(Step::Move(t.name.clone(), to));
        }
    }
    if up > TOL && touch && f.refusal.is_none() {
        let key = [jaws.0, jaws.1, p.opening, p.jaw_height].into_iter();
        f.hang = Some(s.hang(key.chain(soft.iter().flat_map(|j| [j.width, j.height, j.thickness])).collect(), &steel));
    }
    s.unless_said(f, v)
}
