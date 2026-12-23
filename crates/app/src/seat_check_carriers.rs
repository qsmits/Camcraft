//! A part that lies on plates, blocks or parallels with no vise (#8305,
//! `seat_check`): each fixture whose top is under the held piece, seen from
//! above, can carry it.
//!
//! - One that touches the piece over its own footprint carries it. When none
//!   does, the one with the smallest gap holds the post.
//! - A fixture beside the piece, or over it, plays no part, and a clamp never
//!   carries: [`carry`] is the one table of that.
//! - When one touches and another under the piece is lower with nothing on it,
//!   that is said: the part may lie on the lower one.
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
use crate::geometry::Aabb;
use crate::held_stock::{Foot, Plan, TOL};
use crate::schema::FixtureDef;
use crate::vise_grip::around;

/// The top of a carrier, and where it is seen from above.
struct Top {
    z: f64,
    plan: Plan,
    feet: Vec<Foot>,
}

/// Can a fixture carry the part from below?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Carry {
    /// Yes, on a flat top that the document knows.
    Top,
    /// Perhaps: the document does not know at what height.
    Unknown,
    /// No: it holds from the side or from above, or it is judged elsewhere.
    Never,
}

/// The one table of what can carry. A new kind of accessory must decide here.
pub(super) fn carry(d: &FixtureDef) -> Carry {
    if d.plate.plate.is_some() {
        return Carry::Top;
    }
    // A vise and its jaw blocks have their own rule (`seat_check_vise`, `seat_check_other`).
    if d.vise.is_some() || d.mod_jaw.is_some() {
        return Carry::Never;
    }
    let Some(kind) = &d.accessory else {
        return Carry::Unknown; // a mesh: an imported vise, a riser, a clamp
    };
    match kind {
        Accessory::Block { .. } | Accessory::Parallels { .. } | Accessory::RotarySubplate { .. } => Carry::Top,
        // Several tops; the part lies on one of them.
        Accessory::StepBlock { .. } => Carry::Unknown,
        // It presses on the part from above; its foot stands beside it.
        Accessory::StrapClamp { .. } => Carry::Never,
        // It grips from the side. In a nest the part can sit on the floor of it.
        Accessory::SoftJaw { spec, .. } if spec.nest.is_some() => Carry::Unknown,
        Accessory::SoftJaw { .. } => Carry::Never,
        // Judged as chucks.
        Accessory::ThreeJawChuck(_) | Accessory::FourJawChuck(_) | Accessory::ColletChuck(_) => Carry::Never,
        // The end of its shank carries, not its box: judged by that end
        // (`other::shank`), and it has the piece as a chuck has.
        Accessory::ShankHolder(_) => Carry::Never,
    }
}

/// The top of `t`, a fixture that carries on one, when it stands upright.
fn top_of(t: &Steel) -> Option<Top> {
    let plan = Plan::of(&t.at)?;
    let z = t.at.pos.z;
    let slab = t.solid.map(|b| vec![((b.min.x, b.max.x), (b.min.y, b.max.y))]);
    if let Some(plate) = &t.def.plate.plate {
        return Some(Top { z: z + plate.top_z, plan: Plan::WORLD, feet: slab? });
    }
    match t.def.accessory.as_ref()? {
        Accessory::Block { length, width, height } => {
            Some(Top { z: z + height, plan, feet: vec![(around(0.0, *length), around(0.0, *width))] })
        }
        Accessory::Parallels { height, thickness, length, spacing } => {
            let bar = |side: f64| (around(0.0, *length), around(side * 0.5 * (spacing + thickness), *thickness));
            Some(Top { z: z + height, plan, feet: vec![bar(-1.0), bar(1.0)] })
        }
        _ => Some(Top { z: t.solid?.max.z, plan: Plan::WORLD, feet: slab? }),
    }
}

/// Is this a fixture whose top the document knows?
pub(super) fn has_top(d: &FixtureDef) -> bool {
    carry(d) == Carry::Top
}

/// Do two fixtures lie over each other, seen from above?
fn over(a: &Aabb, b: &Aabb) -> bool {
    a.min.x < b.max.x - TOL && a.max.x > b.min.x + TOL && a.min.y < b.max.y - TOL && a.max.y > b.min.y + TOL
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
    for t in s.tagged.iter().filter(|t| under_the_piece(s, t)) {
        match carry(&t.def) {
            Carry::Never => continue,
            Carry::Unknown => {
                unknown.push(t);
                continue;
            }
            Carry::Top => {}
        }
        let Some(top) = top_of(t) else {
            tilted.push(t);
            continue;
        };
        let low = top.feet.iter().filter_map(|f| s.held.heights(&top.plan, *f)).map(|r| r.0).reduce(f64::min);
        match low {
            Some(low) => known.push((t, low - top.z)),
            None => past.push(t),
        }
    }
    if known.iter().any(|(_, gap)| gap.abs() <= TOL) {
        return lower_ones(s, &known);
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

/// Something touches the part. A carrier under it that is lower, and on which
/// nothing stands, can be the one that really carries it: said, not judged.
fn lower_ones(s: &Scene, known: &[(&Steel, f64)]) -> Vec<Finding> {
    let stood_on = |low: &Steel| s.tagged.iter().any(|t| t.name != low.name && stands_on(t, low));
    let lower: Vec<String> = known
        .iter()
        .filter(|(t, gap)| *gap > TOL && !stood_on(t))
        .map(|(t, gap)| format!("'{}' by {gap:.3} mm", t.name))
        .collect();
    let Some((touching, _)) = known.iter().find(|(_, gap)| gap.abs() <= TOL).filter(|_| !lower.is_empty()) else {
        return Vec::new();
    };
    let what = format!(
        "the part touches it, and other fixtures under the part are lower: {}. Check which one carries the part: CamCraft does not check yet if the part tips",
        lower.join(", ")
    );
    let mut f = s.unchecked(&touching.name, what);
    f.kind = "fixture_carrier_lower";
    vec![f]
}

/// Does `a` stand on `b`: its underside at the top of `b`, or in a vise?
fn stands_on(a: &Steel, b: &Steel) -> bool {
    let (Some(p), Some(q)) = (a.solid, b.solid) else { return false };
    if !over(&p, &q) {
        return false;
    }
    let top = top_of(b).map_or(q.max.z, |t| t.z);
    // What is between the jaws of a vise stands on its floor, inside its box.
    let in_vise = b.def.vise.is_some() && p.min.z >= q.min.z && p.min.z < q.max.z;
    in_vise || (p.min.z - top).abs() <= TOL
}

/// One warning for a setup in which a vise, or a carrier under the piece,
/// stands on nothing and has another fixture below it with a gap: on the
/// machine it stands on that one, which is then higher than the checks read.
/// Said, not judged.
pub(super) fn stack(s: &Scene) -> Option<Finding> {
    let upper = s.tagged.iter().filter(|t| t.def.vise.is_some() || (has_top(&t.def) && under_the_piece(s, t)));
    let floats = |t: &&Steel| !s.tagged.iter().any(|o| o.name != t.name && stands_on(t, o));
    let (t, low, gap) = upper.filter(floats).find_map(|t| {
        let a = t.solid?;
        s.tagged
            .iter()
            .filter(|o| o.name != t.name)
            .filter_map(|o| o.solid.filter(|b| over(&a, b)).map(|b| (o, a.min.z - b.max.z)))
            .filter(|(_, gap)| *gap > TOL)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(o, gap)| (t, o, gap))
    })?;
    let mut f = s.unchecked(
        &t.name,
        format!(
            "check the heights of the fixtures that stand on each other: CamCraft does not check them yet (it stands {gap:.3} mm over '{}')",
            low.name
        ),
    );
    f.kind = "fixture_stack_not_checked";
    Some(f)
}
