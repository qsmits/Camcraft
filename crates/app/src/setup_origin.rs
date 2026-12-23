//! Issue #870: where the setup's WCS origin sits, said in words ("top of stock, front-left corner") for the WCS page and the setup sheet - our own wording of the shop's usual program-zero points (a corner, an edge or the centre of the stock, on its top or bottom); no vendor material consulted.
//!
//! The words read the origin against the box the WCS page anchors on:
//! the stock box, or the model's bounds when there is no stock (the
//! page's fallback, `interact::anchor_reference`). X runs left to right,
//! Y front to back (the operator stands at -Y) and Z bottom to top. A
//! point on one of the box's 27 anchor points is named; any other point
//! is given as signed distances from the box's left side, front and top,
//! so the words never claim a corner the origin is not on.

use flecs_ecs::prelude::{Entity, World};
use flecs_ecs::core::EntityViewGet;
use crate::schema::ZeroSource;
use crate::held_stock;

use crate::geometry::{Aabb, Point3};
use crate::{model, setup, setup_align};

/// How near an anchor point the origin must be to be named by it, mm.
/// The page's anchor buttons write the exact point.
const NEAR: f64 = 1e-3;

pub(crate) type Snapshot = (String, crate::schema::Location, [bool; 3], Option<ZeroSource>);

pub(crate) fn source(world: &World, e: &Entity) -> Option<ZeroSource> {
    e.entity_view(world).try_get::<&ZeroSource>(|s| *s)
}

pub(crate) fn set_source(world: &World, e: &Entity, source: Option<ZeroSource>) {
    if let Some(s) = source {
        e.entity_view(world).set(s);
    } else {
        e.entity_view(world).remove(world.component::<ZeroSource>());
    }
}

/// A signature belongs to the stock choice, never the pose. Replaying a
/// command or loading a file must restore the signature taken at placement.
pub(crate) fn stock_source(world: &World, ctx: Option<&str>) -> ZeroSource {
    let signature = held_stock::taken(world, ctx)
        .and_then(|(name, _)| held_stock::datum_signature(world, &name));
    ZeroSource { stock: true, signature }
}

fn on_boundary(p: Point3, b: &Aabb) -> bool {
    let axes = [(p.x, b.min.x, b.max.x), (p.y, b.min.y, b.max.y), (p.z, b.min.z, b.max.z)];
    axes.iter().all(|&(v, lo, hi)| v >= lo - NEAR && v <= hi + NEAR)
        && axes.iter().any(|&(v, lo, hi)| (v - lo).abs() <= NEAR || (v - hi).abs() <= NEAR)
}

/// An old file has no placement source. Only infer a missing touch on
/// the surface of a former blank. Never infer one for typed or part points.
#[must_use]
pub fn review(world: &World, ctx: Option<&str>) -> Option<String> {
    let e = setup::wcs_entity(world, ctx)?;
    let saved = source(world, &e);
    if saved.is_some_and(|s| !s.stock) {
        return None;
    }
    let p = model::transform_of(world, &e)?.pos;
    let stamp = saved.and_then(|s| s.signature);
    let Some((name, from)) = held_stock::taken(world, ctx) else {
        // Placed on what a setup before it left, and that is gone: this setup starts
        // from its own block now.
        let own = stamp.and_then(|_| model::stock_world_aabb_for(world, ctx)).filter(|b| !on_boundary(p, b))?;
        return Some(format!("The work zero was placed on what an earlier setup left. It is {} of the stock now.", off(p, &own)));
    };
    let was_raw = || {
        model::stock_world_aabb_for(world, ctx).is_some_and(|b| on_boundary(p, &b))
            || crate::setup_stock::effective_stock_aabb(world, ctx).is_some_and(|b| on_boundary(p, &b))
    };
    let stock = match held_stock::reference(world, ctx) {
        Ok(Some(s)) => s,
        Err(why) if stamp.is_some() || was_raw() => return Some(format!("Check the work zero. {why}")),
        _ => return None,
    };
    let b = &stock.bounds;
    if let Some(old) = stamp {
        if held_stock::datum_signature(world, &name) == Some(old) {
            return None;
        }
    } else if stock.machined.is_none() || !was_raw() || stock.touches([p.x, p.y, p.z]) {
        return None;
    }
    Some(format!("Check what {from} leaves. The work zero is {}.", off(p, b)))
}

/// Where `p` is against the box `b`, in words.
fn off(p: Point3, b: &Aabb) -> String {
    let gap = |v: f64, lo: f64, hi: f64| (lo - v).max(v - hi).max(0.0);
    let dx = gap(p.x, b.min.x, b.max.x);
    let dy = gap(p.y, b.min.y, b.max.y);
    let mut distances = Vec::new();
    if dx >= NEAR {
        distances.push(format!("{dx:.3} mm beside it in X"));
    }
    if dy >= NEAR {
        distances.push(format!("{dy:.3} mm beside it in Y"));
    }
    if p.z > b.max.z + NEAR {
        distances.push(format!("{:.3} mm above it", p.z - b.max.z));
    } else if p.z < b.min.z - NEAR {
        distances.push(format!("{:.3} mm below it", b.min.z - p.z));
    }
    if distances.is_empty() {
        distances.push(format!("X {:.3}, Y {:.3}, Z {:.3} mm ({:.3} mm below the top)", p.x, p.y, p.z, (b.max.z - p.z).abs()));
    }
    distances.join(" and ")
}

/// Where the active WCS origin of setup `ctx` sits, in words, lengths
/// written by `len` (mm in, text out). An unplaced WCS is at the world
/// origin and is read there.
pub fn origin_words(world: &World, ctx: Option<&str>, len: &dyn Fn(f64) -> String) -> String {
    let pos = setup::wcs_entity(world, ctx)
        .and_then(|e| model::transform_of(world, &e))
        .map_or(Point3::new(0.0, 0.0, 0.0), |l| l.pos);
    let stock = match held_stock::reference(world, ctx) {
        Err(why) => return format!("Stock position unknown. {why}"),
        Ok(Some(s)) if s.machined.is_some() => {
            let b = &s.bounds;
            if on_boundary(pos, b) && !s.touches([pos.x, pos.y, pos.z]) {
                let corner = [(pos.x, b.min.x, b.max.x), (pos.y, b.min.y, b.max.y)]
                    .iter().all(|&(v, lo, hi)| (v - lo).abs() <= NEAR || (v - hi).abs() <= NEAR);
                let what = if corner { "corner" } else { "point" };
                let from = s.machined.as_ref().map_or("", |h| h.from.as_str());
                return format!("{what} of the box round what {from} leaves: no steel there to touch");
            }
            if let Some(why) = review(world, ctx) {
                return why;
            }
            Some((s.bounds, "remaining stock"))
        }
        Ok(s) => {
            if let Some(why) = review(world, ctx) {
                return why;
            }
            s.map(|r| (r.bounds, "stock"))
        }
    };
    match stock.or_else(|| setup_align::solid_aabb_in(world, ctx).map(|b| (b, "model"))) {
        Some((b, what)) => words_on(pos, &b, what, len),
        None => "no stock or model to place it against".to_owned(),
    }
}

/// `pos` against box `b` (named `what`: "stock" or "model").
pub fn words_on(pos: Point3, b: &Aabb, what: &str, len: &dyn Fn(f64) -> String) -> String {
    let finite = [pos.x, pos.y, pos.z, b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z];
    if !finite.iter().all(|v| v.is_finite()) {
        return format!("not known (the origin or the {what} box is not finite)");
    }
    let side = |v: f64, lo: f64, hi: f64| {
        if (v - lo).abs() <= NEAR {
            Some(0)
        } else if (v - hi).abs() <= NEAR {
            Some(2)
        } else if (v - (lo + hi) * 0.5).abs() <= NEAR {
            Some(1)
        } else {
            None
        }
    };
    let at = (side(pos.x, b.min.x, b.max.x), side(pos.y, b.min.y, b.max.y), side(pos.z, b.min.z, b.max.z));
    let (Some(x), Some(y), Some(z)) = at else {
        return format!(
            "off the {what}'s corners: X {} from its left side, Y {} from its front, Z {} from its top",
            signed(pos.x - b.min.x, len),
            signed(pos.y - b.min.y, len),
            signed(pos.z - b.max.z, len),
        );
    };
    let level = ["bottom", "mid-height", "top"][z];
    let xs = ["left", "centre", "right"][x];
    let ys = ["front", "middle", "back"][y];
    let plan = match (x, y) {
        (1, 1) => "centre".to_owned(),
        (1, _) => format!("{ys} edge, centred"),
        (_, 1) => format!("{xs} edge, centred"),
        _ => format!("{ys}-{xs} corner"),
    };
    format!("{level} of {what}, {plan}")
}

fn signed(v: f64, len: &dyn Fn(f64) -> String) -> String {
    let v = if v.abs() < NEAR { 0.0 } else { v };
    if v > 0.0 { format!("+{}", len(v)) } else { len(v) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mm(v: f64) -> String {
        format!("{v:.2} mm")
    }

    fn block() -> Aabb {
        Aabb { min: Point3::new(-50.0, -25.0, 0.0), max: Point3::new(50.0, 25.0, 20.0) }
    }

    #[test]
    fn every_anchor_point_is_named() {
        let b = block();
        let w = |x, y, z| words_on(Point3::new(x, y, z), &b, "stock", &mm);
        assert_eq!(w(-50.0, -25.0, 20.0), "top of stock, front-left corner");
        assert_eq!(w(50.0, 25.0, 0.0), "bottom of stock, back-right corner");
        assert_eq!(w(0.0, 0.0, 20.0), "top of stock, centre");
        assert_eq!(w(0.0, -25.0, 10.0), "mid-height of stock, front edge, centred");
        assert_eq!(w(50.0, 0.0, 20.0), "top of stock, right edge, centred");
        // Within the tolerance the anchor buttons' exact writes sit in.
        assert_eq!(w(-50.0004, -25.0, 20.0), "top of stock, front-left corner");
    }

    #[test]
    fn a_point_off_the_anchors_is_given_as_distances_never_as_a_corner() {
        let b = block();
        let w = words_on(Point3::new(-38.0, -25.0, 21.5), &b, "model", &mm);
        assert_eq!(w, "off the model's corners: X +12.00 mm from its left side, Y 0.00 mm from its front, Z +1.50 mm from its top");
        let below = words_on(Point3::new(-50.0, -25.0, 0.5), &b, "stock", &mm);
        assert!(below.contains("Z -19.50 mm from its top"), "{below}");
    }

    #[test]
    fn a_non_finite_origin_or_box_says_so() {
        let b = block();
        assert!(words_on(Point3::new(f64::NAN, 0.0, 0.0), &b, "stock", &mm).starts_with("not known"));
        let bad = Aabb { min: Point3::new(0.0, 0.0, f64::INFINITY), ..block() };
        assert!(words_on(Point3::new(0.0, 0.0, 0.0), &bad, "stock", &mm).starts_with("not known"));
    }
}
