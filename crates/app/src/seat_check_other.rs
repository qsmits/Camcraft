//! A placed chuck, a shank holder, and a fixture plate with the mod vise on it, against the
//! machined stock of their setup (#8305, `seat_check`).
//! Provenance: our own geometry over `accessory::chuck` and `modvise`.

use super::{Finding, Scene, Step, Why};
use crate::accessory::shank::seat_under;
use crate::accessory::{Accessory, chuck};
use crate::commands::shank_turn;
use crate::geometry::{Aabb, Point3, transform_point};
use crate::held_stock::{ALL, TOL, boxed};
use crate::modvise::{JawParams, JawSide, reach};
use crate::plate::PlateDef;
use crate::schema::Location;
use crate::vise_grip;

/// The diameter that a chuck holds.
fn grip_of(a: &Accessory) -> Option<f64> {
    match a {
        Accessory::ThreeJawChuck(c) | Accessory::FourJawChuck(c) => Some(c.grip_diameter),
        Accessory::ColletChuck(c) => Some(c.collet_bore),
        _ => None,
    }
}

/// The finding on chuck `name`. One that does not fit the stock (an inside
/// grip, a section that is not round) was placed by hand: none.
pub(super) fn chuck(s: &Scene, name: &str, a: &Accessory, at: &Location) -> Option<Finding> {
    vise_grip::quarter_of(at)?;
    let (fit, to) = chuck::fit_to_stock(a, &chuck::box_in(a, &s.held).ok()?).ok()?;
    let (now, then) = (grip_of(a)?, grip_of(&fit)?);
    let (up, shift) = (to.z - at.pos.z, (to.x - at.pos.x).hypot(to.y - at.pos.y));
    if up.abs() <= TOL && shift <= TOL && (then - now).abs() <= TOL {
        return None;
    }
    let mut f = s.finding(name);
    f.up = if up.abs() > TOL { up } else { 0.0 };
    f.opening = ((then - now).abs() > TOL).then_some((now, then));
    let was_raw = s.raw.iter().filter_map(|b| chuck::fit_to_stock(a, b).ok()).any(|(raw, p)| {
        (up > TOL && (p.z - at.pos.z).abs() <= TOL) || (now - then > TOL && grip_of(&raw).is_some_and(|d| (d - now).abs() <= TOL))
    });
    if was_raw {
        f.why = Why::RawBlock;
    }
    f.steps = vec![Step::Accessory(name.to_owned(), fit), Step::Move(name.to_owned(), Location { pos: to, rot: at.rot })];
    Some(f)
}

/// The finding on shank holder `name`: the end of its shank against the
/// middle of the stock's lowest face. A tilted one was placed by hand: none.
pub(super) fn shank(s: &Scene, name: &str, at: &Location) -> Option<Finding> {
    let to = seat_under(&s.all).ok()?;
    if !shank_turn::upright(at) || shank_turn::stands_at(to, at) {
        return None;
    }
    let mut f = s.finding(name);
    let up = to.z - at.pos.z;
    f.up = if up.abs() > TOL { up } else { 0.0 };
    if up > TOL && s.at_raw(at.pos.z, |b| b.min.z) {
        f.why = Why::RawBlock;
    }
    f.steps = vec![Step::Move(name.to_owned(), Location { pos: to, rot: at.rot })];
    Some(f)
}

/// The finding on plate `name`: its top under the stock, and the faces of the
/// mod vise blocks that stand on it.
pub(super) fn plate(s: &Scene, name: &str, def: &PlateDef, at: &Location) -> Option<Finding> {
    vise_grip::quarter_of(at)?;
    let top = transform_point(Point3::new(0.0, 0.0, def.top_z), at.pos, at.rot).z;
    let jaws: Vec<(&String, &JawParams, &Location)> = s
        .tagged
        .iter()
        .filter(|(_, _, d, _)| d.plate.mount.as_ref().is_some_and(|m| m.plate == name))
        .filter_map(|(n, _, d, pose)| d.mod_jaw.as_ref().map(|j| (n, j, pose)))
        .collect();
    let mut own: Vec<&str> = jaws.iter().map(|(n, ..)| n.as_str()).collect();
    own.push(name);
    let up = s.all.min.z - top;
    let up = if up.abs() <= TOL || s.carried_by_other(&own) { 0.0 } else { up };
    let raw_floor = up > TOL && s.at_raw(top, |b| b.min.z);
    // A plate with no blocks can carry a vise, or stand beside the part.
    if jaws.is_empty() && !raw_floor {
        return None;
    }
    let mut f = s.finding(name);
    f.up = up;
    let mut raw = raw_floor;
    if up != 0.0 {
        let mut to = *at;
        to.pos.z += up;
        f.steps.push(Step::Move(name.to_owned(), to));
    }
    let tall = jaws.iter().map(|(_, j, _)| j.jaw_height).fold(f64::INFINITY, f64::min);
    let (x, y) = if tall.is_finite() { s.held.section((top + up, top + up + tall), ALL, ALL).ok()?? } else { ((0.0, 0.0), (0.0, 0.0)) };
    let grip: Aabb = boxed(x, y, (s.all.min.z, s.all.max.z));
    for (n, j, pose) in &jaws {
        let mut lifted = **pose;
        lifted.pos.z += up;
        let Some(gap) = reach::face_gap(j, lifted, &grip).filter(|g| g.abs() > TOL) else { continue };
        raw |= gap > TOL && s.raw.iter().any(|b| reach::face_gap(j, **pose, b).is_some_and(|g| g.abs() <= TOL));
        if j.side == JawSide::Adjustable {
            f.steps.push(Step::Refit((*n).clone()));
        } else {
            f.refusal = Some(format!("the fixed block '{n}' stands {gap:.3} mm off the stock in its hole: place the pair again"));
        }
    }
    if raw {
        f.why = Why::RawBlock;
    }
    (!f.steps.is_empty() || f.refusal.is_some()).then_some(f)
}
