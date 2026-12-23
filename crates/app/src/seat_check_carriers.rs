//! A part that lies on plates, blocks or parallels with no vise (#8305,
//! `seat_check`): each fixture whose top is under the held piece, seen from
//! above, can carry it.
//!
//! - One that touches the piece over its own footprint carries it. When none
//!   does, the one with the smallest gap holds the post.
//! - A fixture beside the piece, or over it, plays no part.
//! - A fixture under the piece whose top the document does not know (an
//!   imported vise, a step block) can be what carries it: that is said, and a
//!   plate far below it does not hold. A tilted one carries nothing.
//! - A shank holder is judged by the end of its shank (`other::shank`).
//!
//! Not judged here: what a carrier or a vise stands on, and whether the part
//! tips on the ones that touch. A gap in such a stack is said ([`stack`]).
//!
//! Provenance: our own geometry; a part on parallels, blocks or a plate under
//! clamps is plain shop practice (machine-tool handbooks).

use super::{Finding, Scene, Steel, Step};
use crate::accessory::Accessory;
use crate::held_stock::{Foot, Plan, TOL};
use crate::vise_grip::around;

/// The top of a carrier, and where it is seen from above.
struct Top {
    z: f64,
    plan: Plan,
    feet: Vec<Foot>,
}

/// The top of `t` when it stands upright and the document knows it.
fn top_of(t: &Steel) -> Option<Top> {
    let plan = Plan::of(&t.at)?;
    let z = t.at.pos.z;
    let slab = t.solid.map(|b| vec![((b.min.x, b.max.x), (b.min.y, b.max.y))]);
    if let Some(plate) = &t.def.plate.plate {
        return Some(Top { z: z + plate.top_z, plan: Plan::WORLD, feet: slab? });
    }
    match *t.def.accessory.as_ref()? {
        Accessory::Block { length, width, height } => {
            Some(Top { z: z + height, plan, feet: vec![(around(0.0, length), around(0.0, width))] })
        }
        Accessory::Parallels { height, thickness, length, spacing } => {
            let bar = |side: f64| (around(0.0, length), around(side * 0.5 * (spacing + thickness), thickness));
            Some(Top { z: z + height, plan, feet: vec![bar(-1.0), bar(1.0)] })
        }
        Accessory::RotarySubplate { .. } => Some(Top { z: t.solid?.max.z, plan: Plan::WORLD, feet: slab? }),
        _ => None,
    }
}

/// Is this a fixture whose top the document knows?
pub(super) fn has_top(d: &crate::schema::FixtureDef) -> bool {
    d.plate.plate.is_some()
        || matches!(
            d.accessory,
            Some(Accessory::Block { .. } | Accessory::Parallels { .. } | Accessory::RotarySubplate { .. })
        )
}

/// Is the held piece over the box of `t`, seen from above, and not under it?
pub(super) fn under_the_piece(s: &Scene, t: &Steel) -> bool {
    t.solid.is_some_and(|b| {
        b.min.z < s.all.min.z - TOL && s.held.heights(&Plan::WORLD, ((b.min.x, b.max.x), (b.min.y, b.max.y))).is_some()
    })
}

/// The findings of a setup in which no vise and no chuck holds the piece.
pub(super) fn judge(s: &Scene) -> Vec<Finding> {
    let mut known: Vec<(&Steel, f64)> = Vec::new();
    let mut tilted: Vec<&Steel> = Vec::new();
    let mut unknown: Vec<&Steel> = Vec::new();
    // Bars that stand wider than the part: it lies on neither.
    let mut past: Vec<&Steel> = Vec::new();
    for t in s.tagged.iter().filter(|t| t.def.vise.is_none() && super::shank_of(t).is_none() && under_the_piece(s, t)) {
        let Some(top) = top_of(t) else {
            if has_top(&t.def) { tilted.push(t) } else { unknown.push(t) }
            continue;
        };
        let low = top.feet.iter().filter_map(|f| s.held.heights(&top.plan, *f)).map(|r| r.0).reduce(f64::min);
        match low {
            Some(low) => known.push((t, low - top.z)),
            None => past.push(t),
        }
    }
    if known.iter().any(|(_, gap)| gap.abs() <= TOL) {
        return Vec::new();
    }
    if !unknown.is_empty() {
        // An imported fixture has its own line already.
        let said = unknown.iter().filter(|t| !super::is_plain(&t.def));
        return said
            .map(|t| s.unchecked(&t.name, "its seat is not checked: the document does not know its top, and no other fixture touches the part".into()))
            .collect();
    }
    if let (true, true, Some(t)) = (known.is_empty(), tilted.is_empty(), past.first()) {
        let mut f = s.hold(&t.name);
        f.what = format!("the stock that '{}' leaves does not lie on it, and nothing else carries it", s.held.from);
        f.refusal = Some("it stands past the part: set it under the part".into());
        f.hang = Some(s.hang(Vec::new(), &past));
        return s.unless_said(f, t).into_iter().collect();
    }
    let Some(&(nearest, up)) = known.iter().min_by(|a, b| a.1.total_cmp(&b.1)) else {
        return tilted
            .iter()
            .map(|t| {
                let mut f = s.hold(&t.name);
                f.what = "its seat cannot be judged: it is tilted, and no other fixture carries the part".into();
                f.refusal = Some("stand it upright, or give the setup its own stock".into());
                f
            })
            .collect();
    };
    let mut f = s.hold(&nearest.name);
    f.up = up;
    f.what = if up > 0.0 {
        format!("the stock that '{}' leaves starts {up:.3} mm over its top, and nothing else carries it", s.held.from)
    } else {
        format!("the stock that '{}' leaves reaches {:.3} mm under its top", s.held.from, -up)
    };
    // The stack goes up as one; what is bolted to a plate goes with the plate.
    let names: Vec<&str> = known.iter().map(|(t, _)| t.name.as_str()).collect();
    for (t, _) in &known {
        if t.def.plate.mount.as_ref().is_some_and(|m| names.contains(&m.plate.as_str())) {
            continue;
        }
        let mut to = t.at;
        to.pos.z += up;
        f.steps.push(Step::Move(t.name.clone(), to));
    }
    if up > TOL {
        let steel: Vec<&Steel> = known.iter().map(|(t, _)| *t).collect();
        f.hang = Some(s.hang(known.iter().map(|(_, gap)| *gap).collect(), &steel));
    }
    s.unless_said(f, nearest).into_iter().collect()
}

/// One warning for a setup in which a vise, or a carrier under the piece,
/// stands over another fixture with a gap: on the machine it stands on it, so
/// the lower one is higher than the checks read. Said, not judged.
pub(super) fn stack(s: &Scene) -> Option<Finding> {
    let upper = s.tagged.iter().filter(|t| t.def.vise.is_some() || under_the_piece(s, t));
    upper.filter_map(|t| {
        let a = t.solid?;
        let below = s.tagged.iter().filter(|o| o.name != t.name).filter_map(|o| {
            let b = o.solid?;
            let over = a.min.x < b.max.x && a.max.x > b.min.x && a.min.y < b.max.y && a.max.y > b.min.y;
            (over && a.min.z - b.max.z > TOL).then_some((o, a.min.z - b.max.z))
        });
        below.min_by(|x, y| x.1.total_cmp(&y.1)).map(|(o, gap)| (t, o, gap))
    })
    .next()
    .map(|(t, o, gap)| {
        let mut f = s.unchecked(
            &t.name,
            format!(
                "check the heights of the fixtures that stand on each other: CamCraft does not check them yet (it stands {gap:.3} mm over '{}')",
                o.name
            ),
        );
        f.kind = "fixture_stack_not_checked";
        f
    })
}
