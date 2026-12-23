//! Stock dimensions for work zero and cutting heights. Provenance: CamCraft's
//! carried-stock and workholding rules, including the piece kept after a cut.

use flecs_ecs::prelude::World;

use super::{Held, held, taken, untouched};
use crate::geometry::Aabb;
use crate::{model, setup_stock};

/// Bounds in the receiving setup. Keep the piece for contact checks.
pub struct Reference {
    pub bounds: Aabb,
    pub machined: Option<Held>,
}

/// The original placement for an own or untouched block, including its
/// exact floating-point values. If there is no local copy, use the carried
/// blank. A missing or unreadable carry is never a request for the copy.
///
/// # Errors
/// A preceding operation needs generating or the remaining piece is unknown.
pub fn reference(world: &World, ctx: Option<&str>) -> Result<Option<Reference>, String> {
    let own = || model::stock_world_aabb_for(world, ctx);
    let plain = |bounds| Reference { bounds, machined: None };
    let Some((name, from)) = taken(world, ctx) else {
        return Ok(own().map(plain));
    };
    let original = || {
        let blank = setup_stock::effective_stock_aabb(world, ctx)
            .ok_or_else(|| setup_stock::carry_refusal(world, &name)
                .unwrap_or_else(|| format!("The stock left by {from} is not known.")))?;
        Ok(Some(plain(own().unwrap_or(blank))))
    };
    if untouched(world, &name) {
        return original();
    }
    let piece = held(world, ctx).map_err(|why| {
        if let Some(op) = super::waits(world, &name) {
            let source = model::find_by_name(world, &op)
                .and_then(|e| crate::program_entry::effective_setup(world, &e));
            format!("Generate {} first ({op} has no current toolpath).", source.as_deref().unwrap_or(&from))
        } else {
            why
        }
    })?.ok_or_else(|| format!("The stock left by {from} is not known."))?;
    if !piece.cut() {
        return original();
    }
    Ok(Some(Reference { bounds: piece.whole()?, machined: Some(piece) }))
}

impl Reference {
    /// Is the point on material in the kept piece? Probe just inside the
    /// measured walls to avoid a tangency on the cutter's swept boundary.
    #[must_use]
    pub fn touches(&self, point: [f64; 3]) -> bool {
        let Some(piece) = &self.machined else { return true };
        // The compass and footer read these same 27 points every frame.
        // Keep each answer with the immutable piece that supplied it.
        let b = &self.bounds;
        let axis = |v, lo, hi| [lo, (lo + hi) * 0.5, hi].iter().position(|&a| v == a);
        let [x, y, z] = point;
        let read = || self.contact(piece, point);
        match (axis(x, b.min.x, b.max.x), axis(y, b.min.y, b.max.y), axis(z, b.min.z, b.max.z)) {
            (Some(i), Some(j), Some(k)) => *piece.kept.anchors[i + 3 * j + 9 * k].get_or_init(read),
            _ => read(),
        }
    }

    fn contact(&self, piece: &Held, [x, y, z]: [f64; 3]) -> bool {
        let b = &self.bounds;
        let inside = |v: f64, lo: f64, hi: f64| {
            let inset = 1e-6_f64.min(0.25 * (hi - lo));
            (v >= lo - 1e-6 && v <= hi + 1e-6).then(|| v.max(lo + inset).min(hi - inset))
        };
        let (Some(x), Some(y)) = (inside(x, b.min.x, b.max.x), inside(y, b.min.y, b.max.y)) else {
            return false;
        };
        let d = &piece.body().dex;
        let Some(k) = d.col(crate::geo2d::Point2::new(x, y)) else { return false };
        let Ok(spans) = piece.body().continuous_spans_at(x, y) else { return false };
        let around = |i: usize, n: usize| i.saturating_sub(1)..i.saturating_add(2).min(n);
        spans.iter().any(|&(lo, hi)| {
            z >= lo - 1e-6 && z <= hi + 1e-6 && around(k / d.nx, d.ny).any(|j| {
                around(k % d.nx, d.nx).any(|i| {
                    piece.kept.columns.get(j * d.nx + i).is_some_and(|col| {
                        col.iter().any(|&(a, b)| b.min(hi) - a.max(lo) > super::TOL)
                    })
                })
            })
        })
    }

    /// Keep a calculated corner available without suggesting it can be touched.
    #[must_use]
    pub fn corner_note(&self, point: [f64; 3]) -> Option<String> {
        let piece = self.machined.as_ref()?;
        (!self.touches(point)).then(|| format!(
            "corner of the box round what {} leaves: no steel there to touch. Choose a side, the top or a point on the part.",
            piece.from
        ))
    }
}

pub(crate) fn datum_signature(world: &World, name: &str) -> Option<[f64; 2]> {
    let (origin, _, _) = setup_stock::carried_origin_stock(world, Some(name))?;
    let ops = super::ahead(world, Some(&origin), name);
    let key = super::memo::digest(world, &origin, name, &ops, true)?;
    Some([f64::from((key >> 32) as u32), f64::from(key as u32)])
}
