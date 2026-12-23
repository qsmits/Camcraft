//! Where a built-in vise meets the machined stock of a later setup (#8305):
//! the box that its jaws close on and that its floor, or the parallels in
//! it, carry. The fits (`vise_fit`, `commands::accessory`) and the check of
//! a placed vise (`seat_check`) read the same figures here.
//!
//! Provenance: our own geometry over `held_stock` and the vise frame of
//! `vise`; parallels stand against the jaws and carry the part on their
//! tops, as machine-tool handbooks show it.

use crate::geometry::{Aabb, Point3, quat_rotate_point};
use crate::held_stock::{ALL, Held, Range, TOL, boxed};
use crate::schema::Location;
use crate::vise::ViseParams;

/// The whole quarter turn about Z that an upright frame stands at; `None`
/// for each other pose.
#[must_use]
pub fn quarter_of(pose: &Location) -> Option<u8> {
    let up = quat_rotate_point(pose.rot, Point3::new(0.0, 0.0, 1.0));
    let x = quat_rotate_point(pose.rot, Point3::new(1.0, 0.0, 0.0));
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    if !near(up.z, 1.0) {
        return None;
    }
    [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)].iter().zip(0u8..).find(|((cx, cy), _)| near(x.x, *cx) && near(x.y, *cy)).map(|(_, q)| q)
}

/// `(across the jaws, along the jaws)` of an X and a Y value for a vise at
/// quarter turn `q`; its own inverse.
#[must_use]
pub fn across_along<T>(q: u8, x: T, y: T) -> (T, T) {
    if q.is_multiple_of(2) { (y, x) } else { (x, y) }
}

/// +1 when the vise frame's +y runs along the world axis across the jaws,
/// else -1.
#[must_use]
pub fn across_sign(q: u8) -> f64 {
    if matches!(q % 4, 0 | 3) { 1.0 } else { -1.0 }
}

fn around(c: f64, width: f64) -> Range {
    (c - 0.5 * width, c + 0.5 * width)
}

/// How far the jaws reach over the frame's origin: the floor, or the ledge
/// of a grip jaw.
#[must_use]
pub fn jaw_reach(p: &ViseParams) -> f64 {
    p.jaw_height - p.seat_height()
}

/// The widest section across the jaws at the heights `z`, of what stands
/// between the jaws `width` wide, centred at `along`.
pub fn between(h: &Held, q: u8, along: f64, width: f64, z: Range) -> Result<Option<Range>, String> {
    let (x_in, y_in) = across_along(q, ALL, around(along, width));
    Ok(h.section(z, x_in, y_in)?.map(|(x, y)| across_along(q, x, y).0))
}

/// The lowest Z of the material over the vise's floor.
#[must_use]
pub fn lowest(h: &Held, q: u8, along: f64, width: f64) -> Option<f64> {
    let (x, y) = across_along(q, ALL, around(along, width));
    h.heights(x, y).map(|r| r.0)
}

/// Where a part lies on two parallels against the faces of `jaws`.
#[derive(Clone, Copy, Debug)]
pub struct Rails {
    pub thickness: f64,
    pub length: f64,
    /// Their middle along the jaws.
    pub along: f64,
}

impl Rails {
    /// The two footprints as X and Y ranges, and the lowest Z over each.
    fn feet(self, h: &Held, q: u8, jaws: Range) -> [((Range, Range), Option<f64>); 2] {
        [(jaws.0, jaws.0 + self.thickness), (jaws.1 - self.thickness, jaws.1)].map(|a| {
            let (x, y) = across_along(q, a, around(self.along, self.length));
            ((x, y), h.heights(x, y).map(|r| r.0))
        })
    }

    /// The lowest Z that the pair touches first.
    #[must_use]
    pub fn lowest(self, h: &Held, q: u8, jaws: Range) -> Option<f64> {
        let [(_, a), (_, b)] = self.feet(h, q, jaws);
        match (a, b) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// The Z at which the part lies flat on both parallels, or why not.
    pub fn seat(self, h: &Held, q: u8, jaws: Range) -> Result<f64, String> {
        let [(ra, a), (rb, b)] = self.feet(h, q, jaws);
        let (Some(a), Some(b)) = (a, b) else {
            return Err(format!("what '{}' leaves does not reach over both parallels", h.from));
        };
        if (a - b).abs() > TOL {
            return Err(format!(
                "what '{}' leaves is not flat over the parallels: Z {a:.3} mm over one and Z {b:.3} mm over the other",
                h.from
            ));
        }
        let seat = a.min(b);
        if h.steady(seat, &[ra, rb]) { Ok(seat) } else { Err(tips(h, seat)) }
    }
}

fn tips(h: &Held, seat: f64) -> String {
    format!(
        "what '{}' leaves does not lie flat: at its lowest face (Z {seat:.3} mm) its weight is not over what touches the vise, so the part tips",
        h.from
    )
}

/// The box that vise `p` turned by `q` quarters closes on, standing under
/// the lowest face of `h` and centred on it along the jaws.
pub fn on_floor(h: &Held, p: &ViseParams, q: u8) -> Result<Aabb, String> {
    let all = h.whole()?;
    let long = across_along(q, (all.min.x, all.max.x), (all.min.y, all.max.y)).1;
    let along = 0.5 * (long.0 + long.1);
    let nothing = || format!("nothing of what '{}' leaves stands between the jaws", h.from);
    let seat = lowest(h, q, along, p.width).ok_or_else(nothing)?;
    let across = between(h, q, along, p.jaw_width, (seat, seat + jaw_reach(p)))?.ok_or_else(nothing)?;
    let floor = across_along(q, across, around(along, p.width));
    if !h.steady(seat, &[floor]) {
        return Err(tips(h, seat));
    }
    let (x, y) = across_along(q, across, long);
    Ok(boxed(x, y, (seat, all.max.z)))
}

/// The box that the jaws of vise `p`, standing at `pose`, close on.
pub fn as_it_stands(h: &Held, p: &ViseParams, pose: &Location) -> Result<Aabb, String> {
    let q = quarter_of(pose).ok_or("the vise does not stand upright at a quarter turn: type the jaw opening")?;
    let all = h.whole()?;
    let (_, along) = across_along(q, pose.pos.x, pose.pos.y);
    let across = between(h, q, along, p.jaw_width, (pose.pos.z, pose.pos.z + jaw_reach(p)))?
        .ok_or_else(|| format!("nothing of what '{}' leaves stands between the jaws", h.from))?;
    let long = across_along(q, (all.min.x, all.max.x), (all.min.y, all.max.y)).1;
    let (x, y) = across_along(q, across, long);
    Ok(boxed(x, y, (all.min.z, all.max.z)))
}

/// The box that vise `p` closes on when the part lies on parallels with its
/// top `above` mm over the jaws, with the middle of the jaws at `along`.
pub fn on_parallels(h: &Held, p: &ViseParams, q: u8, rails: Rails, above: f64) -> Result<Aabb, String> {
    let all = h.whole()?;
    let across = between(h, q, rails.along, p.jaw_width, (all.min.z, all.max.z - above))?
        .ok_or_else(|| format!("with its top {above:.3} mm over the jaws, what '{}' leaves is not between them", h.from))?;
    let seat = rails.seat(h, q, across)?;
    let long = across_along(q, (all.min.x, all.max.x), (all.min.y, all.max.y)).1;
    let (x, y) = across_along(q, across, long);
    Ok(boxed(x, y, (seat, all.max.z)))
}
