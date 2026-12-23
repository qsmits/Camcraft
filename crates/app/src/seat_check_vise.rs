//! A placed built-in vise, with the parallels in it, against the machined
//! stock of its setup (#8305, `seat_check`).
//! Provenance: our own geometry over `vise_grip` and the vise frame.

use super::{Finding, Scene, Step, Why};
use crate::accessory::Accessory;
use crate::held_stock::{Range, TOL};
use crate::schema::Location;
use crate::vise::{ViseParams, ViseStyle};
use crate::vise_grip::{self, Rails, across_along, across_sign};

/// Parallels that stand on the floor of the vise.
struct Pair {
    name: String,
    height: f64,
    spacing: f64,
    rails: Rails,
    at: Location,
}

/// The faces of the jaws along the world axis across them.
fn faces(p: &ViseParams, q: u8, across: f64) -> Range {
    let s = across_sign(q);
    let (a, b) = match p.style {
        ViseStyle::Standard => (across, across - s * p.opening),
        ViseStyle::SelfCentering(_) => (across - 0.5 * p.opening, across + 0.5 * p.opening),
    };
    (a.min(b), a.max(b))
}

fn pairs(s: &Scene, at: &Location, q: u8, jaws: Range, p: &ViseParams) -> Vec<Pair> {
    let (_, along) = across_along(q, at.pos.x, at.pos.y);
    s.tagged
        .iter()
        .filter_map(|(name, _, def, pose)| {
            let Some(Accessory::Parallels { height, thickness, length, spacing }) = def.accessory else { return None };
            let (across, middle) = across_along(q, pose.pos.x, pose.pos.y);
            let inside = across > jaws.0 && across < jaws.1 && (middle - along).abs() < 0.5 * (p.width + length);
            let square = vise_grip::quarter_of(pose).is_some_and(|k| k % 2 == q % 2);
            (inside && square && (pose.pos.z - at.pos.z).abs() <= TOL).then(|| Pair {
                name: name.clone(),
                height,
                spacing,
                rails: Rails { thickness, length, along: middle },
                at: *pose,
            })
        })
        .collect()
}

/// The finding on vise `name`, when it does not stand at the stock.
pub(super) fn judge(s: &Scene, name: &str, p: &ViseParams, at: &Location) -> Option<Finding> {
    let q = vise_grip::quarter_of(at)?;
    let (across, along) = across_along(q, at.pos.x, at.pos.y);
    let jaws = faces(p, q, across);
    let pairs = pairs(s, at, q, jaws, p);
    let tall = pairs.iter().max_by(|a, b| a.height.total_cmp(&b.height));
    let support = at.pos.z + tall.map_or(0.0, |t| t.height);
    let top = at.pos.z + vise_grip::jaw_reach(p);

    // The part comes down on the floor or on the parallels; what then stands
    // between the jaws can be another section, so read it once more there.
    let own: Vec<&str> = pairs.iter().map(|t| t.name.as_str()).chain([name]).collect();
    let floor = vise_grip::lowest(&s.held, q, along, p.width).unwrap_or(s.all.min.z);
    let other = floor - support > TOL && s.carried_by_other(&own);
    let section = |up: f64| vise_grip::between(&s.held, q, along, p.jaw_width, (at.pos.z + up, top + up));
    let mut up = if other { 0.0 } else { floor - support };
    let mut grip = section(up);
    if let (Some(t), false) = (tall, other) {
        for _ in 0..2 {
            let Ok(Some(on)) = grip else { break };
            up = t.rails.lowest(&s.held, q, on).unwrap_or(floor) - support;
            grip = section(up);
        }
    }
    let grip = match grip {
        Ok(Some(g)) => g,
        // No stock between the jaws, or it cannot be read: said, never passed over.
        none => {
            let mut f = s.finding(name);
            f.up = if up.abs() > TOL { up } else { 0.0 };
            if up > TOL && s.at_raw(support, |b| b.min.z) {
                f.why = Why::RawBlock;
            }
            f.refusal = Some(none.err().unwrap_or_else(|| format!("nothing of what '{}' leaves stands between its jaws", s.held.from)));
            return Some(f);
        }
    };
    // Positive: the jaw stands off the stock.
    let gaps = (grip.0 - jaws.0, jaws.1 - grip.1);
    let jaws_move = gaps.0.abs() > TOL || gaps.1.abs() > TOL;
    if up.abs() <= TOL && !jaws_move {
        return None;
    }

    let mut f = s.finding(name);
    f.up = if up.abs() > TOL { up } else { 0.0 };
    let side = |b: &crate::geometry::Aabb| across_along(q, (b.min.x, b.max.x), (b.min.y, b.max.y)).0;
    let raw = (up > TOL && s.at_raw(support, |b| b.min.z))
        || (gaps.0 > TOL && s.at_raw(jaws.0, |b| side(b).0))
        || (gaps.1 > TOL && s.at_raw(jaws.1, |b| side(b).1));
    if raw {
        f.why = Why::RawBlock;
    }
    let mut next = *at;
    next.pos.z += f.up;
    let mut middle = None;
    if jaws_move {
        let fixed = match p.style {
            ViseStyle::Standard if across_sign(q) > 0.0 => grip.1,
            ViseStyle::Standard => grip.0,
            ViseStyle::SelfCentering(_) => 0.5 * (grip.0 + grip.1),
        };
        (next.pos.x, next.pos.y) = across_along(q, fixed, along);
        let opening = grip.1 - grip.0;
        if (opening - p.opening).abs() > TOL {
            f.opening = Some((p.opening, opening));
        }
        let closed = p.with_opening(opening);
        if let Err(why) = closed.check() {
            f.refusal = Some(why);
        }
        f.steps.push(Step::Vise(name.to_owned(), Box::new(closed)));
        middle = Some((0.5 * (grip.0 + grip.1), opening));
    }
    f.steps.push(Step::Move(name.to_owned(), next));
    for t in &pairs {
        let mut to = t.at;
        to.pos.z += f.up;
        if let Some((mid, opening)) = middle {
            let (_, along) = across_along(q, t.at.pos.x, t.at.pos.y);
            (to.pos.x, to.pos.y) = across_along(q, mid, along);
            let Rails { thickness, length, .. } = t.rails;
            // A pair that stood against both jaws does so again.
            if (t.spacing + 2.0 * thickness - p.opening).abs() <= TOL {
                let pair = Accessory::Parallels { height: t.height, thickness, length, spacing: opening - 2.0 * thickness };
                if let Err(why) = pair.check() {
                    f.refusal = Some(why);
                }
                f.steps.push(Step::Accessory(t.name.clone(), pair));
            }
        }
        f.steps.push(Step::Move(t.name.clone(), to));
    }
    if let Some(t) = tall
        && let Err(why) = t.rails.seat(&s.held, q, grip)
    {
        f.refusal = Some(why);
    }
    Some(f)
}
