//! The placed built-in vises of a setup, with the parallels in them, against
//! the machined stock (#8305, `seat_check`).
//! Provenance: our own geometry over `vise_grip` and the vise frame.

use super::{Finding, Scene, Steel, Step};
use crate::accessory::Accessory;
use crate::held_stock::{ALL, Foot, Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, Rails, around};

/// Parallels between the jaws of a vise.
pub(super) struct Pair<'a> {
    pub(super) steel: &'a Steel,
    pub(super) height: f64,
    spacing: f64,
    pub(super) rails: Rails,
    /// How far they stand over the vise floor.
    pub(super) over: f64,
    /// Do they run along the jaws?
    along: bool,
}

/// The parallels between the jaws of the vise `v` that stands on `plan`.
fn pairs<'a>(s: &'a Scene, v: &Steel, p: &ViseParams, plan: &Plan) -> Vec<Pair<'a>> {
    let jaws = vise_grip::jaws(p);
    s.tagged
        .iter()
        .filter_map(|o| {
            let Some(Accessory::Parallels { height, thickness, length, spacing }) = o.def.accessory else { return None };
            let (along, across) = plan.local(o.at.pos.x, o.at.pos.y);
            let inside = across > jaws.0 && across < jaws.1 && along.abs() < 0.5 * (p.width + length);
            let bottom = o.at.pos.z - v.at.pos.z;
            // Under the vise, or over the part, they are not in it.
            let level = bottom > -p.base_height && bottom < p.jaw_height + (s.all.max.z - s.all.min.z);
            (inside && level).then(|| Pair {
                steel: o,
                height,
                spacing,
                rails: Rails { thickness, length, along },
                over: bottom,
                along: Plan::of(&o.at).is_some_and(|q| q.parallel_to(plan)),
            })
        })
        .collect()
}

const SPARE: &str = "it holds nothing: no stock stands between its jaws";

/// What was seen of one vise.
struct Seen<'a> {
    steel: &'a Steel,
    finding: Option<Finding>,
    /// Nothing of the stock is over its jaw opening, at any height.
    spare: bool,
}

/// The findings on the vises, and the vises that have the piece. `other`:
/// other steel can hold it, so a vise with nothing in it is a spare one.
pub(super) fn judge_all(s: &Scene, other: bool) -> (Vec<Finding>, Vec<&Steel>) {
    let mut seen: Vec<Seen> = s.tagged.iter().filter_map(|v| v.def.vise.as_ref().map(|p| judge(s, v, p))).collect();
    // A spare vise stands on the same table: it goes up with the one that
    // holds the part. Its own height says nothing when another one holds it.
    let holders: Vec<&Steel> = seen.iter().filter(|v| !v.spare).map(|v| v.steel).collect();
    if !holders.is_empty() || other {
        let mut spare: Vec<&Steel> = Vec::new();
        seen.retain_mut(|v| {
            if v.spare {
                spare.push(v.steel);
            }
            !v.spare
        });
        let mut notes: Vec<Finding> = spare.iter().map(|v| super::note(s, v, SPARE)).collect();
        for v in &mut seen {
            let Some(f) = v.finding.as_mut().filter(|f| f.up != 0.0 && !f.steps.is_empty()) else { continue };
            for o in spare.iter().filter(|o| (o.at.pos.z - v.steel.at.pos.z).abs() <= TOL) {
                let mut to = o.at;
                to.pos.z += f.up;
                f.steps.push(Step::Move(o.name.clone(), to));
            }
        }
        notes.extend(seen.into_iter().filter_map(|v| v.finding));
        return (notes, holders);
    }
    (seen.into_iter().filter_map(|v| v.finding).collect(), holders)
}

/// The floors of the other vises that have the piece between their jaws: the
/// part lies on all of them.
fn floors(s: &Scene, but: &Steel) -> Vec<(Plan, Foot)> {
    let others = s.tagged.iter().filter(|o| o.name != but.name);
    others
        .filter_map(|o| {
            let (p, plan) = (o.def.vise.as_ref()?, Plan::of(&o.at)?);
            let foot = (around(0.0, p.width), vise_grip::jaws(p));
            s.held.heights(&plan, foot).map(|_| (plan, foot))
        })
        .collect()
}

/// How far the faces `on` stand inside the jaws at `jaws`, on each side:
/// positive when the jaw does not touch.
fn gaps(jaws: Range, on: Range) -> (f64, f64) {
    (on.0 - jaws.0, jaws.1 - on.1)
}

fn touches(g: (f64, f64)) -> bool {
    g.0.abs() <= TOL && g.1.abs() <= TOL
}

fn judge<'a>(s: &Scene, v: &'a Steel, p: &ViseParams) -> Seen<'a> {
    let seen = |finding, spare| Seen { steel: v, finding, spare };
    let mut f = s.hold(&v.name);
    let Some(plan) = Plan::of(&v.at) else {
        f.what = "its seat cannot be judged: it is tilted".into();
        f.refusal = Some("stand it upright, or give the setup its own stock".into());
        return seen(Some(f), false);
    };
    let (jaws, reach, floor, wide) = (vise_grip::jaws(p), vise_grip::jaw_reach(p), v.at.pos.z, around(0.0, p.jaw_width));
    let unread = |mut f: Finding, why: String| {
        f.what = format!("its seat cannot be judged: {why}");
        f
    };
    // In plan view, over the whole height: jaws that end under the stock
    // still grip it once it lies down on the floor.
    match s.held.faces(&plan, (s.all.min.z, s.all.max.z), wide) {
        Ok(Some(on)) if on.1.min(jaws.1) - on.0.max(jaws.0) > TOL => {}
        Ok(_) => {
            let up = s.all.min.z - floor;
            if up.abs() <= TOL {
                return seen(Some(super::note(s, v, SPARE)), true);
            }
            f.what = format!("no stock stands between its jaws, and its floor is {:.3} mm {} the stock", up.abs(), if up > 0.0 { "under" } else { "over the lowest face of" });
            f.up = up;
            let mut to = v.at;
            to.pos.z += up;
            f.steps.push(Step::Move(v.name.clone(), to));
            return seen(Some(f), true);
        }
        Err(why) => return seen(Some(unread(f, why)), false),
    }

    let pairs = pairs(s, v, p, &plan);
    let soft = super::soft::in_the_jaws(s, v, p, &plan);
    if !soft.is_empty() {
        return seen(super::soft::judge(s, v, p, &plan, &pairs, &soft), false);
    }
    let tall = pairs.iter().max_by(|a, b| a.height.total_cmp(&b.height));
    let under = tall.map_or(0.0, |t| t.height);
    // Where the vise floor goes: the part comes down on the floor or on the
    // parallels, and what then stands between the jaws can be another section.
    let mut to = s.held.heights(&plan, (around(0.0, p.width), ALL)).map_or(s.all.min.z, |r| r.0) - under;
    let mut on = jaws;
    for _ in 0..3 {
        on = match s.held.faces(&plan, (to, to + reach), wide) {
            Ok(Some(on)) => on,
            Ok(None) => {
                f.what = format!("its jaws do not reach the stock that '{}' leaves", s.held.from);
                f.refusal = Some("the part stands higher than the jaws on these parallels".into());
                return seen(Some(f), false);
            }
            Err(why) => return seen(Some(unread(f, why)), false),
        };
        let low = match tall {
            Some(t) => t.rails.lowest(&s.held, &plan, on),
            None => s.held.heights(&plan, (around(0.0, p.width), on)).map(|r| r.0),
        };
        to = low.unwrap_or(s.all.min.z) - under;
    }
    let up = to - floor;
    let side = gaps(jaws, on);
    let loose: Vec<&Pair> = pairs.iter().filter(|t| t.over.abs() > TOL || !t.along).collect();
    if up.abs() <= TOL && touches(side) && loose.is_empty() {
        return seen(None, false);
    }

    let mut what = Vec::new();
    if up.abs() > TOL {
        let on_what = if tall.is_some() { "the parallels on its floor" } else { "its floor" };
        what.push(if up > 0.0 {
            format!("the stock that '{}' leaves starts {up:.3} mm over {on_what}", s.held.from)
        } else {
            format!("the stock that '{}' leaves reaches {:.3} mm under the top of {on_what}", s.held.from, -up)
        });
    }
    for t in &loose {
        what.push(if t.along {
            format!("the parallels '{}' stand {:.3} mm off its floor", t.steel.name, t.over.abs())
        } else {
            format!("the parallels '{}' do not run along its jaws", t.steel.name)
        });
    }
    let (off, into) = (side.0.max(side.1), -side.0.min(side.1));
    if off > TOL {
        what.push(format!("a jaw stands {off:.3} mm off the stock"));
    }
    if into > TOL {
        what.push(format!("a jaw stands {into:.3} mm in the stock"));
    }
    f.what = what.join(", ");
    f.up = if up.abs() > TOL { up } else { 0.0 };

    // The word that the part hangs: a gap under it, and jaws that touch it
    // where they stand now.
    let now = s.held.faces(&plan, (floor, floor + reach), wide).ok().flatten();
    if up > TOL && loose.is_empty() && let Some(now) = now.filter(|n| touches(gaps(jaws, *n))) {
        let mut key = vec![now.0, now.1, reach, p.opening, p.jaw_width, under];
        key.extend(pairs.iter().flat_map(|t| [t.height, t.spacing, t.rails.thickness, t.rails.length]));
        let steel: Vec<&Steel> = std::iter::once(v).chain(pairs.iter().map(|t| t.steel)).collect();
        f.hang = Some(s.hang(key, &steel));
    }
    steps(&mut f, v, p, &plan, &pairs, on, (to, touches(side)));
    let seat = match tall {
        Some(t) if t.along => t.rails.seat(&s.held, &plan, on, &floors(s, v)),
        Some(_) => Err("the parallels do not run along the jaws: place them again".into()),
        None => vise_grip::floor_seat(&s.held, p, &plan, 0.0, on, &floors(s, v)),
    };
    if let Err(why) = seat {
        f.refusal = Some(why);
    }
    seen(s.unless_said(f, v), false)
}

/// The steps that stand vise `v` and its parallels at the floor height
/// `to.0`, closed on the faces `on` (unless they touch already, `to.1`).
fn steps(f: &mut Finding, v: &Steel, p: &ViseParams, plan: &Plan, pairs: &[Pair], on: Range, to: (f64, bool)) {
    let (closed, mut at) = if to.1 { (p.clone(), v.at) } else { vise_grip::closed_on(p, plan, &v.at, on) };
    at.pos.z = to.0;
    if !to.1 {
        if (closed.opening - p.opening).abs() > TOL {
            f.opening = Some((p.opening, closed.opening));
        }
        if let Err(why) = closed.check() {
            f.refusal = Some(why);
        }
        f.steps.push(Step::Vise(v.name.clone(), Box::new(closed.clone())));
    }
    f.steps.push(Step::Move(v.name.clone(), at));
    for t in pairs {
        let mut pose = t.steel.at;
        pose.pos.z = to.0;
        let Rails { thickness, length, along } = t.rails;
        if !to.1 {
            (pose.pos.x, pose.pos.y) = plan.world(along, 0.5 * (on.0 + on.1));
            // A pair that stood against both jaws does so again.
            if (t.spacing + 2.0 * thickness - p.opening).abs() <= TOL {
                let pair = Accessory::Parallels { height: t.height, thickness, length, spacing: closed.opening - 2.0 * thickness };
                if let Err(why) = pair.check() {
                    f.refusal = Some(why);
                }
                f.steps.push(Step::Accessory(t.steel.name.clone(), pair));
            }
        }
        f.steps.push(Step::Move(t.steel.name.clone(), pose));
    }
}
