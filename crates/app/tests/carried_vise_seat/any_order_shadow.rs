//! What `any_order` reads by itself: the dice, a picture of the fixtures of a setup, and
//! the boxes, spaces and jaws in it by plain numbers. None of it asks the code under test.
//! Provenance: our own tests.

use std::collections::BTreeMap;

use super::super::*;
use camcraft_app::fixture_clash;
use camcraft_app::vise::ViseStyle;

pub(super) struct Dice(pub(super) u64);

impl Dice {
    pub(super) fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    /// A number on a grid of half a millimetre, so that some are met twice.
    pub(super) fn mm(&mut self, low: i64, high: i64) -> f64 {
        (low * 2 + self.roll((2 * (high - low) + 1) as u64) as i64) as f64 * 0.5
    }

    pub(super) fn of<T: Clone>(&mut self, all: &[T]) -> Option<T> {
        if all.is_empty() { None } else { all.get(self.roll(all.len() as u64) as usize).cloned() }
    }
}

/// A fixture as it stands: its place, its record without the marks, and its steel.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Stands {
    pub(super) at: Location,
    pub(super) vise: Option<ViseParams>,
    pub(super) bars: Option<Accessory>,
    pub(super) steel: Vec<Triangle>,
}

pub(super) type Picture = BTreeMap<String, Stands>;

pub(super) fn picture(w: &World, setup: &str) -> Picture {
    let read = |(n, e)| {
        let d = fixture::def_of(w, &e)?;
        Some((n, Stands { at: model::transform_of(w, &e)?, vise: d.vise, bars: d.accessory, steel: model::facets_of(w, &e)?.to_vec() }))
    };
    fixture::tagged(w, Some(setup)).into_iter().filter_map(read).collect()
}

/// The stock of `setup` as the check reads it, and its box.
pub(super) fn stock(w: &World, setup: &str) -> Option<([f64; 6], bool)> {
    let h = held_stock::standing(w, Some(setup)).ok()??;
    let b = h.whole().ok()?;
    Some(([b.min.x, b.min.y, b.min.z, b.max.x, b.max.y, b.max.z], h.is_own()))
}

/// The place in the frame of an upright fixture that stands in quarter turns: (along,
/// across) of the box `b`.
pub(super) fn across(at: &Location, b: &[f64; 6]) -> Option<((f64, f64), (f64, f64))> {
    let x = camcraft_app::geometry::quat_rotate_point(at.rot, Point3::new(1.0, 0.0, 0.0));
    let span = |v: [f64; 2]| (v[0].min(v[1]), v[0].max(v[1]));
    let (dx, dy) = ([b[0] - at.pos.x, b[3] - at.pos.x], [b[1] - at.pos.y, b[4] - at.pos.y]);
    let along = |s: f64, d: [f64; 2]| span([s * d[0], s * d[1]]);
    if x.x.abs() > 1.0 - 1e-9 {
        Some((along(x.x, dx), along(x.x, dy)))
    } else if x.y.abs() > 1.0 - 1e-9 {
        Some((along(x.y, dy), along(-x.y, dx)))
    } else {
        None
    }
}

pub(super) fn placed(s: &Stands) -> Vec<Triangle> {
    s.steel.iter().map(|t| fixture_clash::place(*t, s.at)).collect()
}

/// The pairs of fixtures that share a space.
pub(super) fn clashes(p: &Picture) -> Vec<(String, String)> {
    let all: Vec<(&String, Vec<Triangle>)> = p.iter().map(|(n, s)| (n, placed(s))).collect();
    let mut out = Vec::new();
    for (i, (a, x)) in all.iter().enumerate() {
        for (b, y) in &all[i + 1..] {
            if fixture_clash::clash(x, y).is_some() {
                out.push(((*a).clone(), (*b).clone()));
            }
        }
    }
    out
}

/// The parallels that reach between the jaws of vise `v`, by their boxes.
pub(super) fn bars_in(p: &Picture, v: &Stands) -> Vec<String> {
    let Some(q) = &v.vise else { return Vec::new() };
    let jaws = if matches!(q.style, ViseStyle::Standard) { (-q.opening, 0.0) } else { (-0.5 * q.opening, 0.5 * q.opening) };
    let wide = 0.5 * q.width.max(q.jaw_width);
    let meets = |a: (f64, f64), b: (f64, f64)| a.1.min(b.1) - a.0.max(b.0) > 1e-3;
    let of = |s: &Stands| {
        let t = placed(s);
        let pts: Vec<Point3> = t.iter().flat_map(|t| [t.a, t.b, t.c]).collect();
        let span = |f: fn(&Point3) -> f64| pts.iter().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |o, v| (o.0.min(v), o.1.max(v)));
        let (x, y, z) = (span(|p| p.x), span(|p| p.y), span(|p| p.z));
        across(&v.at, &[x.0, y.0, z.0, x.1, y.1, z.1]).is_none_or(|(a, c)| meets(a, (-wide, wide)) && meets(c, jaws) && meets(z, (v.at.pos.z, v.at.pos.z + q.jaw_height)))
    };
    p.iter().filter(|(_, s)| s.bars.is_some() && of(s)).map(|(n, _)| n.clone()).collect()
}

/// The names that differ between two pictures.
pub(super) fn differ(a: &Picture, b: &Picture) -> Vec<String> {
    let mut out: Vec<String> = a.iter().filter(|(n, s)| b.get(*n) != Some(s)).map(|(n, _)| n.clone()).collect();
    out.extend(b.keys().filter(|n| !a.contains_key(*n)).cloned());
    out.sort();
    out
}

/// The vises whose steel is not the one of their sizes: an import put it there.
pub(super) fn imported(p: &Picture) -> impl Iterator<Item = (&String, &Stands)> {
    p.iter().filter(|(_, s)| s.vise.as_ref().is_some_and(|v| v.mesh().is_ok_and(|m| m != s.steel)))
}
