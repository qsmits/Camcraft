//! The stock that a workholding fit closes on in a later setup (#8305): the
//! body that the setup before it leaves, read where steel meets it. A face
//! that is cut off does not carry the part and a side that is cut off does
//! not touch a jaw, so the raw block's box is the wrong thing to stand a
//! vise under once the setup takes over the machined stock.
//!
//! Provenance: our own reading of this repo's program simulation
//! (`stock_sim::carry`); seating a part on its lowest face and closing the
//! jaws on the width between them is plain vise practice (machine-tool
//! handbooks).
//!
//! ## The laws here
//!
//! - **The incoming body, or a refusal by name.** A setup that takes over
//!   the stock never falls back to the raw block ([`held`]).
//! - **Only the program ahead counts.** An operation of this setup or a
//!   later one that is out of date does not make the stock unknown.
//! - **A film is no material.** A cut that ends exactly on the far face
//!   leaves columns of no height; nothing is held by them ([`TOL`]).
//! - **The jaws close on what stands between them**, not on a wider
//!   section above them ([`Held::section`]).

use std::sync::Arc;

use flecs_ecs::prelude::World;

use crate::geometry::{Aabb, Point3};
use crate::operation::{self, OpStatus};
use crate::setup;
use crate::setup_stock::{self, StockSource};
use crate::stock_sim::{self, Body};
use crate::vise_fit::FitRefusal;

/// Less than this is contact, mm: over the chord error of a contoured wall.
pub const TOL: f64 = 0.02;

/// A closed range along one axis.
pub type Range = (f64, f64);
/// No limit along an axis.
pub const ALL: Range = (f64::NEG_INFINITY, f64::INFINITY);

#[path = "held_stock_memo.rs"]
mod memo;
pub use memo::clear;

/// The stock that a setup takes over from the setups before it.
#[derive(Clone)]
pub struct Held {
    what: What,
    /// The setup before it.
    pub from: String,
}

#[derive(Clone)]
enum What {
    /// No operation cut it yet: the first block, in this setup's frame.
    Block(Aabb),
    Cut(Arc<Cut>),
}

/// A machined body, with the material of each column read once.
struct Cut {
    body: Arc<Body>,
    columns: Vec<Vec<(f64, f64)>>,
}

impl Cut {
    fn new(body: Arc<Body>) -> Self {
        let columns = (0..body.dex.nx.saturating_mul(body.dex.ny)).map(|k| material(&body, k)).collect();
        Self { body, columns }
    }

    fn at(&self, k: usize) -> &[(f64, f64)] {
        self.columns.get(k).map_or(&[], Vec::as_slice)
    }
}

/// The stock that `declared` takes over; `None` when it starts from a stock
/// of its own (the first setup always does).
///
/// # Errors
/// The stock cannot be carried into the setup, or an operation ahead has no
/// current toolpath: by name, with what to do.
pub fn held(world: &World, declared: Option<&str>) -> Result<Option<Held>, String> {
    let Some((name, from)) = taken(world, declared) else { return Ok(None) };
    let unknown = |why: String| {
        format!("'{name}' takes over the stock that '{from}' leaves, and that stock is not known: {why}")
    };
    let Some((origin, block, _)) = setup_stock::carried_origin_stock(world, Some(&name)) else {
        let why = setup_stock::carry_refusal(world, &name)
            .unwrap_or_else(|| "no setup before it has a stock - set the stock first (Stock page)".into());
        return Err(unknown(why));
    };
    let ops = ahead(world, &origin, &name);
    if let Some((op, _)) = ops.iter().find(|(_, e)| operation::status_of(world, e) != OpStatus::Ok) {
        return Err(unknown(format!("{op} has no current toolpath - generate it first")));
    }
    let read = || {
        let planned = stock_sim::plan_ops(world, &ops)?;
        if planned.is_empty() {
            return Ok(Held { what: What::Block(block), from: from.clone() });
        }
        stock_sim::refuse_unjudged(&planned)?;
        let w = stock_sim::carry::walk(world, &planned, Some(&name), false)?;
        let body = w.held.into_carried(world, w.origin.as_deref())?.into_body()?;
        Ok(Held::of_body(Arc::new(body), from.clone()))
    };
    memo::or_read(memo::key(world, &origin, &name, &ops), read).map(Some).map_err(unknown)
}

/// The box that a fit of `what` ("the vise to", "the shank holder under")
/// stands on in `declared`: the machined stock when the setup takes that
/// over, else the setup's own block. It runs the program simulation for a
/// machined stock, so a page asks it on an edit, never on a frame.
///
/// # Errors
/// There is no stock, or the machined one is not known: never the raw block
/// in its place.
pub fn box_to_hold(world: &World, declared: Option<&str>, what: &str) -> Result<Aabb, FitRefusal> {
    match held(world, declared).map_err(FitRefusal::Refused)? {
        Some(h) => h.whole().map_err(FitRefusal::Refused),
        None => crate::model::stock_world_aabb_for(world, declared)
            .ok_or_else(|| FitRefusal::NoStock(crate::vise_fit::no_stock_message(declared, what))),
    }
}

/// The box that a mod vise pair `tall` mm high closes on, on a plate whose
/// top stands at `top`.
///
/// # Errors
/// There is no stock, the machined one is not known, or the plate still
/// stands under the raw block.
pub fn box_on_plate(world: &World, declared: Option<&str>, top: f64, tall: f64) -> Result<Aabb, FitRefusal> {
    let Some(h) = held(world, declared).map_err(FitRefusal::Refused)? else {
        return box_to_hold(world, declared, "the mod vise to");
    };
    let all = h.whole().map_err(FitRefusal::Refused)?;
    let raw = setup_stock::carried_origin_stock(world, declared).map(|(_, b, _)| b.min.z);
    if all.min.z - top > TOL && raw.is_some_and(|z| (z - top).abs() <= TOL) {
        return Err(FitRefusal::Refused(format!(
            "the plate stands under the raw block, and what '{}' leaves starts {:.3} mm higher: seat the plate on the stock first",
            h.from,
            all.min.z - top
        )));
    }
    let nothing = || FitRefusal::Refused(format!("nothing of what '{}' leaves stands between the jaws", h.from));
    let (x, y) = h.section((top, top + tall), ALL, ALL).map_err(FitRefusal::Refused)?.ok_or_else(nothing)?;
    Ok(boxed(x, y, (all.min.z, all.max.z)))
}

/// The stock that an edit of placed steel is judged against: the machined
/// one where it is known, else the setup's own block (more material).
#[must_use]
pub fn box_or_block(world: &World, declared: Option<&str>) -> Option<Aabb> {
    let machined = held(world, declared).ok().flatten().and_then(|h| h.whole().ok());
    machined.or_else(|| crate::model::stock_world_aabb_for(world, declared))
}

/// The setup and the one before it, when it takes over that one's stock.
#[must_use]
pub fn taken(world: &World, declared: Option<&str>) -> Option<(String, String)> {
    let name = setup::effective(world, declared)?;
    (setup_stock::effective(world, &name) == Some(StockSource::FromPrevious)).then_some(())?;
    let from = setup_stock::previous(world, &name)?;
    Some((name, from))
}

/// The operations of the program from setup `origin` up to setup `name`.
fn ahead(world: &World, origin: &str, name: &str) -> crate::active_program::OpList {
    let order = setup::names(world);
    let (first, end) = (setup::rank(&order, Some(origin)), setup::rank(&order, Some(name)));
    let mut ops = crate::active_program::active(world);
    ops.retain(|(_, e)| {
        let at = setup::rank(&order, crate::program_entry::effective_setup(world, e).as_deref());
        (first..end).contains(&at)
    });
    ops
}

/// Is every operation that shapes the stock of `name` current?
#[must_use]
pub fn current(world: &World, name: &str) -> bool {
    setup_stock::carried_origin_stock(world, Some(name)).is_some_and(|(origin, _, _)| {
        ahead(world, &origin, name).iter().all(|(_, e)| operation::status_of(world, e) == OpStatus::Ok)
    })
}

impl Held {
    /// A body that is already read (the post gate's own), from setup `from`.
    #[must_use]
    pub fn of_body(body: Arc<Body>, from: String) -> Self {
        Self { what: What::Cut(Arc::new(Cut::new(body))), from }
    }

    /// The box of all its material.
    ///
    /// # Errors
    /// No material is left, or the exact stock cannot be read.
    pub fn whole(&self) -> Result<Aabb, String> {
        let gone = || format!("'{}' leaves no material", self.from);
        let z = self.heights(ALL, ALL).ok_or_else(gone)?;
        self.section(z, ALL, ALL)?.map(|(x, y)| boxed(x, y, z)).ok_or_else(gone)
    }

    /// The lowest and the highest Z of the material over `x` and `y`.
    #[must_use]
    pub fn heights(&self, x: Range, y: Range) -> Option<Range> {
        let mut out: Option<Range> = None;
        self.columns(x, y, |_, _, spans| {
            for &(lo, hi) in spans {
                let o = out.unwrap_or((lo, hi));
                out = Some((o.0.min(lo), o.1.max(hi)));
            }
        });
        out
    }

    /// The extents in X and in Y of the material at the heights `z`: the X
    /// extent within the range `y_in`, the Y extent within `x_in`. `None`
    /// when nothing stands there.
    ///
    /// # Errors
    /// The exact stock cannot be read.
    pub fn section(&self, z: Range, x_in: Range, y_in: Range) -> Result<Option<(Range, Range)>, String> {
        match &self.what {
            What::Block(b) => {
                let deep = b.max.z.min(z.1) - b.min.z.max(z.0) > TOL;
                Ok(deep.then_some(((b.min.x, b.max.x), (b.min.y, b.max.y))))
            }
            What::Cut(cut) => {
                let x = side_faces(cut, true, z, y_in)?;
                let y = side_faces(cut, false, z, x_in)?;
                Ok(x.zip(y))
            }
        }
    }

    /// Does the part lie flat at the height `seat` on the ranges `over` (X
    /// and Y): is its centre of mass over what touches there?
    #[must_use]
    pub fn steady(&self, seat: f64, over: &[(Range, Range)]) -> bool {
        let What::Cut(cut) = &self.what else { return true };
        let (mut mass, mut mx, mut my) = (0.0_f64, 0.0_f64, 0.0_f64);
        let mut feet: Vec<(f64, f64)> = Vec::new();
        let grow = cut.body.dex.cell;
        self.columns(ALL, ALL, |x, y, spans| {
            let m: f64 = spans.iter().map(|(lo, hi)| hi - lo).sum();
            mass += m;
            mx += m * x;
            my += m * y;
            let in_range = |r: Range, v: f64| (r.0 - grow..=r.1 + grow).contains(&v);
            if spans.iter().any(|s| (s.0 - seat).abs() <= TOL) && over.iter().any(|r| in_range(r.0, x) && in_range(r.1, y)) {
                feet.push((x, y));
            }
        });
        if mass <= 0.0 || feet.is_empty() {
            return false;
        }
        let (cx, cy) = (mx / mass, my / mass);
        // The centre is over the feet when no direction has all feet behind it.
        (0..32).all(|k| {
            let (s, c) = (f64::from(k) * std::f64::consts::PI / 16.0).sin_cos();
            feet.iter().map(|&(x, y)| (x - cx) * c + (y - cy) * s).fold(f64::NEG_INFINITY, f64::max) >= -grow
        })
    }

    /// Visit the material columns whose centre is over `x` and `y`. A range
    /// narrower than the grid reads the columns next to it.
    fn columns(&self, x: Range, y: Range, mut visit: impl FnMut(f64, f64, &[(f64, f64)])) {
        match &self.what {
            What::Block(b) => visit(0.5 * (b.min.x + b.max.x), 0.5 * (b.min.y + b.max.y), &[(b.min.z, b.max.z)]),
            What::Cut(cut) => {
                let d = &cut.body.dex;
                let wide = |r: Range| if r.1 - r.0 < 2.0 * d.cell { (r.0 - d.cell, r.1 + d.cell) } else { r };
                let (x, y) = (wide(x), wide(y));
                for k in 0..d.nx.saturating_mul(d.ny) {
                    let c = d.center(k % d.nx, k / d.nx);
                    if c.x < x.0 || c.x > x.1 || c.y < y.0 || c.y > y.1 {
                        continue;
                    }
                    let spans = cut.at(k);
                    if !spans.is_empty() {
                        visit(c.x, c.y, spans);
                    }
                }
            }
        }
    }
}

/// `x`, `y` and `z` as a box.
#[must_use]
pub fn boxed(x: Range, y: Range, z: Range) -> Aabb {
    Aabb { min: Point3::new(x.0, y.0, z.0), max: Point3::new(x.1, y.1, z.1) }
}

/// The material of column `k`, without films. A column whose exact read
/// fails keeps its whole height: more material, never less.
fn material(body: &Body, k: usize) -> Vec<(f64, f64)> {
    let c = body.dex.center(k % body.dex.nx, k / body.dex.nx);
    let read = if body.needs_continuous_column(k) { body.continuous_spans_at(c.x, c.y) } else { body.material_spans_at(k) };
    let mut spans = read.unwrap_or_else(|_| vec![(body.floor_at(k), body.dex.top_at(k))]);
    spans.retain(|(lo, hi)| lo.is_finite() && hi.is_finite() && hi - lo > TOL);
    spans
}

/// Does material stand at the heights `z`, deeper than a film?
fn stands(spans: &[(f64, f64)], z: Range) -> bool {
    spans.iter().any(|(lo, hi)| hi.min(z.1) - lo.max(z.0) > TOL)
}

/// The two outermost side faces along X (`along_x`) or Y of the material at
/// the heights `z`, on the grid lines within `within` of the other axis.
fn side_faces(cut: &Cut, along_x: bool, z: Range, within: Range) -> Result<Option<Range>, String> {
    let body = &*cut.body;
    let d = &body.dex;
    let (n, lines) = if along_x { (d.nx, d.ny) } else { (d.ny, d.nx) };
    let at = |i: usize, line: usize| if along_x { (i, line) } else { (line, i) };
    let centre = |i: usize, line: usize| {
        let (ix, iy) = at(i, line);
        let p = d.center(ix, iy);
        if along_x { (p.x, p.y) } else { (p.y, p.x) }
    };
    let mut out: Option<Range> = None;
    for line in 0..lines {
        let (_, other) = centre(0, line);
        if other < within.0 || other > within.1 {
            continue;
        }
        let solid = |i: usize| {
            let (ix, iy) = at(i, line);
            stands(cut.at(ix + iy * d.nx), z)
        };
        let Some(first) = (0..n).find(|&i| solid(i)) else { continue };
        let last = (first..n).rev().find(|&i| solid(i)).unwrap_or(first);
        let (lo0, hi0) = out.unwrap_or((f64::INFINITY, f64::NEG_INFINITY));
        let ray = Ray { body, along_x, other, z };
        out = Some((ray.face(centre(first, line).0, -1.0, lo0)?, ray.face(centre(last, line).0, 1.0, hi0)?));
    }
    Ok(out)
}

/// One grid line across the side faces.
struct Ray<'a> {
    body: &'a Body,
    along_x: bool,
    other: f64,
    z: Range,
}

impl Ray<'_> {
    fn solid(&self, a: f64) -> Result<bool, String> {
        let (x, y) = if self.along_x { (a, self.other) } else { (self.other, a) };
        self.body.continuous_spans_at(x, y).map(|s| stands(&s, self.z))
    }

    /// The further one of `best` and the face between a column centre with
    /// material (`inside`) and the next one `outward`, by bisection.
    fn face(&self, inside: f64, outward: f64, best: f64) -> Result<f64, String> {
        let cell = self.body.dex.cell;
        let further = |a: f64, b: f64| if (a - b) * outward > 0.0 { a } else { b };
        if !self.body.has_continuous_history() {
            return Ok(further(inside + outward * 0.5 * cell, best));
        }
        let (mut yes, mut no) = (inside, inside + outward * cell);
        if (no - best) * outward <= 0.0 {
            return Ok(best); // the face ends before `no`
        }
        if (best - yes) * outward > 0.0 {
            if !self.solid(best + outward * 1e-6)? {
                return Ok(best);
            }
            yes = best;
        }
        for _ in 0..40 {
            if (no - yes).abs() <= 1e-9 {
                break;
            }
            let mid = 0.5 * (yes + no);
            if self.solid(mid)? {
                yes = mid;
            } else {
                no = mid;
            }
        }
        Ok(further(yes, best))
    }
}
