//! What a path of a pattern folder meets at each of its copies (#9212, #9281).
//!
//! The path is judged one time, at the first place, and the post writes it at each enabled copy. The other laws read the block of
//! the first place with the program ahead. Over that block or beside it a copy can meet stock that they do not have. That stock is
//! read here, for each copy by itself, less what the program cuts there before it and less the own cuts of the path.
//!
//! - Each rapid is read: a lateral one, and one straight down. A rapid straight up starts where the move before it ended.
//! - The whole tool is read: the cutter, the shank and the holder.
//! - The traverse from one copy to the next is at the clearance plane. The first-traverse law holds a plane under the stock top.
//! - A feed is not read (#3013).
//!
//! Provenance: our own reading of the shop rule "the whole tool must clear the work on a rapid", for the document model of #3012.

use std::collections::HashMap;

use crate::cl::Toolpath;
use crate::geometry::{Point3, Triangle};
use crate::stock_sim::{Columns, DeclaredGaps, Dexel};
use crate::verify::{self, Reads, StandingStock, VerifyContext, Warning};

use super::rapid_stack::{Carried, RawStock};

type V = [f64; 3];

/// Where the stock is, beside the box that the other laws read.
pub(super) struct TrueStock {
    /// The true shape of a carried stock, where it is proved.
    pub carried: Option<Carried>,
    /// Its stock is judged as the box round it.
    boxed: bool,
    /// How far a stock of this setup stands past its mesh; none where that is not known.
    own_error: Option<f64>,
    /// The copies of a path that a pattern folder posts at more than its own
    /// place (#9212): number and shift. Empty for a path that is read at the
    /// first place only.
    places: Vec<(u32, V)>,
    /// For each copy, does it stand on the part of the first place (#9319)? None where no earlier setup cut the stock: its uncut shape
    /// decides.
    one_part: Option<Vec<bool>>,
    /// What the operations ahead cut at each copy.
    cuts: Option<crate::rest::CutsThere>,
}

/// The most copies that are read one by one, and the most blocks near a path.
const MOST_COPIES: usize = 256;
const MOST_SOLIDS: usize = 1024;
/// Two shifts nearer than this (mm) are one.
const SAME: f64 = 1e-6;

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

impl TrueStock {
    /// For the operation; `boxed`: its stock is judged as the box round it.
    pub(super) fn of(world: &flecs_ecs::prelude::World, op_name: &str, setup: Option<&str>, boxed: bool) -> Self {
        let carried = boxed.then(|| Carried::of(world, op_name, setup)).flatten();
        let mut places = crate::rest::numbered_places(world, op_name);
        if places.iter().all(|(_, c)| *c == [0.0; 3]) {
            places.clear();
        }
        let cuts = if places.is_empty() { None } else { crate::rest::CutsThere::of(world, op_name, setup).ok() };
        let one_part = (boxed && !places.is_empty()).then(|| crate::rest::OnePart::of(world, op_name, setup)).filter(|p| matches!(p, crate::rest::OnePart::Cut(_)));
        let one_part = one_part.map(|part| places.iter().map(|(_, c)| part.holds(*c, || false)).collect());
        let own_error = super::contour_stock::allowance(world, setup);
        Self { carried, boxed, own_error, places, one_part, cuts }
    }

    /// The same in the frame of a 3+2 plane, without the cuts: they are upright.
    pub(super) fn in_plane(&self, frame: &crate::cl::TiltedFrame) -> Self {
        let zero = frame.to_local(Point3::new(0.0, 0.0, 0.0));
        let turned = |c: &V| {
            let p = frame.to_local(Point3::new(c[0], c[1], c[2]));
            [p.x - zero.x, p.y - zero.y, p.z - zero.z]
        };
        Self { carried: self.carried.as_ref().map(|c| c.in_plane(frame)), boxed: self.boxed, own_error: self.own_error, places: self.places.iter().map(|(n, c)| (*n, turned(c))).collect(), one_part: self.one_part.clone(), cuts: None }
    }

    pub(super) fn has_copies(&self) -> bool {
        !self.places.is_empty()
    }

    /// The blocks that can stand: the one of the first place, and one for each copy that does not surely share it (`shared`: a point
    /// of the stock is in the two). That proof is not made between two other copies: where the block of the one is, is not known. So a
    /// copy more never takes a block away, and no width of the stock decides, so a wrong one can hide no block.
    fn blocks(&self, shared: impl Fn(V) -> bool) -> Vec<V> {
        let on_the_first = |i: usize, c: V| self.one_part.as_ref().map_or_else(|| shared(c), |known| known.get(i).copied().unwrap_or(false));
        std::iter::once([0.0; 3]).chain(self.places.iter().enumerate().map(|(i, (_, c))| (i, *c)).filter(|(i, c)| !on_the_first(*i, *c)).map(|(_, c)| c)).collect()
    }

    /// `solids` as the copies have them, in the frame of the path, where they come into `reach`: each place of a block one time, and
    /// for each copy the ones that it has. `None` when that is too much to read. `true_shape`: the solids are the stock and not a
    /// box round it.
    fn at_copies(&self, solids: &[&[Triangle]], true_shape: bool, reach: Span) -> Option<AtCopies> {
        if self.places.len() > MOST_COPIES {
            return None;
        }
        let blocks = self.blocks(|v| true_shape && solids.iter().any(|a| solids.iter().any(|b| share_a_point(a, b, v))));
        let spans: Vec<Span> = solids.iter().map(|f| Span::of(f.iter().flat_map(|t| [t.a, t.b, t.c]))).collect();
        let (mut out, mut known) = (AtCopies::default(), HashMap::new());
        for (_, c) in &self.places {
            let mut mine = Vec::new();
            for v in blocks.iter().map(|b| sub(*c, *b)) {
                for (k, (f, _)) in solids.iter().zip(&spans).enumerate().filter(|(_, (_, own))| own.moved([-v[0], -v[1]]).meets(reach)) {
                    let at = *known.entry((k, v.map(|x| (x / SAME).round() as i64))).or_insert_with(|| {
                        let to = |p: Point3| Point3::new(p.x - v[0], p.y - v[1], p.z - v[2]);
                        // One past the limit is made, and no more.
                        if out.solids.len() <= MOST_SOLIDS {
                            out.solids.push(f.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect());
                        }
                        out.solids.len() - 1
                    });
                    mine.push(at);
                }
            }
            if out.solids.len() > MOST_SOLIDS {
                return None;
            }
            out.of.push(mine);
        }
        Some(out)
    }
}

/// The blocks near a path, each one at a place where a copy has it, and for each copy the ones that it has.
#[derive(Default)]
struct AtCopies {
    solids: Vec<Vec<Triangle>>,
    of: Vec<Vec<usize>>,
}

/// Is a point found that is in the solid `a` and in `b` moved by `v`? `false`
/// is no proof that there is none.
fn share_a_point(a: &[Triangle], b: &[Triangle], v: [f64; 3]) -> bool {
    let ends = |f: &[Triangle]| crate::setup_align::bounds(f.iter().flat_map(|t| [t.a, t.b, t.c]));
    let (Some(p), Some(q)) = (ends(a), ends(b)) else { return false };
    let lo = [p.min.x.max(q.min.x + v[0]), p.min.y.max(q.min.y + v[1]), p.min.z.max(q.min.z + v[2])];
    let hi = [p.max.x.min(q.max.x + v[0]), p.max.y.min(q.max.y + v[1]), p.max.z.min(q.max.z + v[2])];
    if (0..3).any(|k| lo[k] + SAME >= hi[k]) {
        return false;
    }
    // The middle first; no point is on a plane of symmetry.
    const PARTS: [f64; 5] = [0.503, 0.307, 0.709, 0.103, 0.911];
    let at = |k: usize, f: f64| lo[k] + f * (hi[k] - lo[k]);
    PARTS.iter().any(|z| PARTS.iter().any(|y| PARTS.iter().any(|x| {
        let p = Point3::new(at(0, *x), at(1, *y), at(2, *z));
        inside(a, p) && inside(b, Point3::new(p.x - v[0], p.y - v[1], p.z - v[2]))
    })))
}

/// Is `p` in the closed shell `f`? The line along Z through it goes out through
/// an odd count of facets, up and down. A line through an edge proves nothing.
fn inside(f: &[Triangle], p: Point3) -> bool {
    let (mut up, mut down) = (0usize, 0usize);
    for t in f {
        let side = |a: Point3, b: Point3| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        let (u, v, w) = (side(t.b, t.c), side(t.c, t.a), side(t.a, t.b));
        if (u < 0.0 || v < 0.0 || w < 0.0) && (u > 0.0 || v > 0.0 || w > 0.0) {
            continue;
        }
        let all = u + v + w;
        if all == 0.0 {
            continue; // a facet along the line
        }
        if u == 0.0 || v == 0.0 || w == 0.0 {
            return false;
        }
        if (u * t.a.z + v * t.b.z + w * t.c.z) / all > p.z { up += 1 } else { down += 1 }
    }
    up % 2 == 1 && down % 2 == 1
}

/// A box in XY: x0, y0, x1, y1.
#[derive(Clone, Copy)]
struct Span([f64; 4]);

impl Span {
    fn of(points: impl Iterator<Item = Point3>) -> Self {
        let none = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
        Self(points.fold(none, |s, p| [s[0].min(p.x), s[1].min(p.y), s[2].max(p.x), s[3].max(p.y)]))
    }

    fn moved(self, v: [f64; 2]) -> Self {
        let s = self.0;
        Self([s[0] + v[0], s[1] + v[1], s[2] + v[0], s[3] + v[1]])
    }

    fn grown(self, r: f64) -> Self {
        let s = self.0;
        Self([s[0] - r, s[1] - r, s[2] + r, s[3] + r])
    }

    fn meet(self, o: Self) -> Self {
        let (s, o) = (self.0, o.0);
        Self([s[0].max(o[0]), s[1].max(o[1]), s[2].min(o[2]), s[3].min(o[3])])
    }

    /// A box that is not known meets each other one.
    fn meets(self, o: Self) -> bool {
        let m = self.meet(o).0;
        !(m[0] > m[2] || m[1] > m[3])
    }
}

/// The block of the first place, when it is a box: all of an area over it is then in it.
fn covers(first: &[Triangle], area: Span) -> Option<(f64, f64)> {
    let b = crate::setup_align::bounds(first.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    let corner = |p: Point3| {
        let at = |v: f64, lo: f64, hi: f64| (v - lo).abs() < SAME || (v - hi).abs() < SAME;
        at(p.x, b.min.x, b.max.x) && at(p.y, b.min.y, b.max.y) && at(p.z, b.min.z, b.max.z)
    };
    // Six times the volume of a closed shell with its corners there: a box, or less than one.
    let six: f64 = first.iter().map(|t| t.a.x * (t.b.y * t.c.z - t.b.z * t.c.y) - t.a.y * (t.b.x * t.c.z - t.b.z * t.c.x) + t.a.z * (t.b.x * t.c.y - t.b.y * t.c.x)).sum();
    let full = 6.0 * (b.max.x - b.min.x) * (b.max.y - b.min.y) * (b.max.z - b.min.z);
    let boxed = first.iter().all(|t| corner(t.a) && corner(t.b) && corner(t.c)) && (six.abs() - full).abs() <= 1e-9 * full;
    let [x0, y0, x1, y1] = area.0;
    (boxed && x0 >= b.min.x && y0 >= b.min.y && x1 <= b.max.x && y1 <= b.max.y).then_some((b.min.z, b.max.z))
}

/// The area that the tool sweeps on the rapids `at` of `path`.
fn swept(path: &Toolpath, cx: &VerifyContext, at: &[usize]) -> Span {
    Span::of(at.iter().filter_map(|i| path.moves.get(*i)).flat_map(|m| [m.from, m.to])).grown(widest(cx) + 1.0)
}

/// The columns of `solids` that stand over the first block or beside it, near
/// the rapids `at` of `path`, less what `cut` takes: the grid of the program
/// ahead does not have them. `None` when there is no such one. The mesh error
/// `cx.model_excess` grows the raw stock here and not the tool: what a cut took is
/// known, so the cutter goes back into its own slot in a stock of a coarse mesh.
///
/// # Errors
/// A solid or a lattice that cannot be read.
fn past_the_first(path: &Toolpath, cx: &VerifyContext, at: &[usize], (solids, first): (&[&[Triangle]], &[Triangle]), cut: impl FnOnce(Dexel) -> Dexel) -> Result<Option<Dexel>, String> {
    let stock = Span::of(solids.iter().copied().flatten().flat_map(|t| [t.a, t.b, t.c]));
    let area = swept(path, cx, at).meet(stock);
    let [x0, y0, x1, y1] = area.0;
    if x1 <= x0 || y1 <= y0 {
        return Ok(None);
    }
    if let Some((bottom, top)) = covers(first, area)
        && solids.iter().copied().flatten().flat_map(|t| [t.a.z, t.b.z, t.c.z]).all(|z| z >= bottom - SAME && z <= top + SAME)
    {
        return Ok(None);
    }
    // The side that the holder law has where no grid is ahead.
    let cell = (cx.tool.radius / 8.0).clamp(0.05, 1.0).max((x1 - x0).max(y1 - y0) / 1000.0);
    let lattice = Dexel::block(x0, y0, x1, y1, cx.stock_top_z, cell).map_err(|e| e.to_string())?;
    let mut all: Option<DeclaredGaps> = None;
    for solid in solids {
        camcraft_motion::cancel::check_inner().map_err(|e| e.to_string())?;
        all = match (all, DeclaredGaps::of(&lattice, solid, first)?) {
            (Some(all), Some(here)) => Some(all.and(&here)?),
            (all, here) => all.or(here),
        };
    }
    let air = lattice.with_tops(&vec![f64::NEG_INFINITY; lattice.nx * lattice.ny]);
    let Some(gaps) = all else { return Ok(None) };
    Ok(Some(cut(grown(&gaps.fill(&air, Ok)?, cx.model_excess)?)))
}

/// `dex` with each column as high as the highest one within `by` of it, plus `by`.
fn grown(dex: &Dexel, by: f64) -> Result<Dexel, String> {
    if by <= 0.0 {
        return Ok(dex.clone());
    }
    let cells = (by / dex.cell).ceil();
    if !cells.is_finite() || cells > 64.0 {
        return Err("the mesh error of the stock is too large".into());
    }
    let (n, nx, ny) = (cells as usize, dex.nx, dex.ny);
    let high = |of: &dyn Fn(usize) -> f64, at: usize, len: usize| (at.saturating_sub(n)..(at + n + 1).min(len)).map(of).fold(f64::NEG_INFINITY, f64::max);
    let along: Vec<f64> = (0..nx * ny).map(|k| high(&|i| dex.top_at(i + k / nx * nx), k % nx, nx)).collect();
    let tops: Vec<f64> = (0..nx * ny).map(|k| high(&|j| along[k % nx + j * nx], k / nx, ny) + by).collect();
    Ok(dex.with_tops(&tops))
}

/// The box round `facets`; `None` for no facet, and for a point that is no number.
fn box_round(facets: &[Triangle]) -> Option<Vec<Triangle>> {
    if facets.iter().any(|t| ![t.a, t.b, t.c].iter().all(|p| p.is_finite())) {
        return None;
    }
    let b = crate::setup_align::bounds(facets.iter().flat_map(|t| [t.a, t.b, t.c]))?;
    Some(crate::geometry::cube(b.min, b.max).facets.to_vec())
}

/// The largest radius of the cutter, the shank and the holder.
fn widest(cx: &VerifyContext) -> f64 {
    verify::wide_bands(cx.tool, cx.cutter, cx.model_excess).iter().map(|(_, r)| *r).fold(cx.tool.radius + cx.model_excess.max(0.0), f64::max)
}

/// Name each rapid of `path` that meets stock at a copy which the laws of the
/// first place do not have, and take from `suspects` each rapid that clears the
/// true stock at each copy. The note names the first copy with a finding.
///
/// `first` is the solid that those laws read (`stock_top_law::kerf_stock`).
pub(super) fn judge(
    path: &Toolpath,
    cx: &VerifyContext,
    bodies: &[std::ops::Range<usize>],
    (raw, first): (&RawStock<'_>, &[Triangle]),
    suspects: &mut Vec<usize>,
    warns: &mut Vec<Warning>,
) -> Option<String> {
    let stock = raw.carried;
    let (solids, error) = stock.carried.as_ref().map_or_else(|| (vec![first], 0.0), |c| (c.solids.iter().map(Vec::as_slice).collect(), c.error));
    // The true side of a round bar stands past the flats of its mesh.
    let own = stock.own_error.filter(|_| !stock.boxed).unwrap_or(0.0);
    let cx = &VerifyContext { model_excess: (cx.model_excess.max(0.0) + error).max(own), ..cx.clone() };
    // A mesh of unknown fidelity, or one that is no closed shell, bounds nothing: the box round it does.
    let known = (raw.known || stock.carried.is_some()) && verify::closed_solids(&solids);
    let round: Option<Vec<Vec<Triangle>>> = if known { Some(Vec::new()) } else { solids.iter().map(|s| box_round(s)).collect() };
    let bounded = round.is_some();
    let round = round.unwrap_or_default();
    let solids = if known { solids } else { round.iter().map(Vec::as_slice).collect() };
    let true_shape = known && (stock.carried.is_some() || !stock.boxed);
    let reach = Span::of(path.moves.iter().flat_map(|m| [m.from, m.to])).grown(widest(cx) + 1.0);
    let copies = stock.at_copies(&solids, true_shape, reach);
    // Along a tilted tool a copy can stand lower than the first place.
    let tops = copies.iter().flat_map(|c| &c.solids).flatten().flat_map(|t| [t.a.z, t.b.z, t.c.z]);
    let cx = &VerifyContext { stock_top_z: tops.fold(cx.stock_top_z, f64::max), ..cx.clone() };
    let low = verify::rapid_stack_suspects(path, cx, None, Reads::Whole);
    if low.is_empty() {
        return None;
    }
    let copies = copies.filter(|_| bounded && error.is_finite());
    let Some(copies) = copies else {
        // Each copy has the box of the first place under it, where no turn moves it in Z: nothing stands past that box.
        let all_in_it = !stock.boxed && stock.places.iter().all(|(_, c)| c[2] == 0.0) && covers(first, swept(path, cx, &low)).is_some();
        return if all_in_it { None } else { unread(path, cx, &low, warns) };
    };
    let unproved = |s: &[Vec<Triangle>], of: &[usize], reads: Reads| if s.is_empty() { Vec::new() } else { verify::rapid_stack_unproved(path, cx, s, 0.0, of, reads) };
    let hit: Vec<Vec<usize>> = copies.solids.iter().map(|s| unproved(std::slice::from_ref(s), &low, Reads::Whole)).collect();
    let mut said = None;
    for ((n, at), mine) in stock.places.iter().zip(&copies.of) {
        let near = || mine.iter().filter(|k| !hit[**k].is_empty());
        let mut struck: Vec<usize> = near().flat_map(|k| hit[*k].iter().copied()).collect();
        struck.sort_unstable();
        struck.dedup();
        if struck.is_empty() {
            continue;
        }
        let solids: Vec<&[Triangle]> = near().map(|k| copies.solids[*k].as_slice()).collect();
        let before = warns.len();
        match past_the_first(path, cx, &struck, (&solids, first), |dex| match &stock.cuts {
            Some(cuts) => cuts.cut(*at, dex),
            None => dex,
        }) {
            Ok(None) => {}
            Ok(Some(grid)) => {
                let standing = StandingStock { solid: None, outline: None, prior: Some(&Columns::of_grid(&grid)) };
                let exact = VerifyContext { model_excess: 0.0, stock_top_z: cx.stock_top_z + cx.model_excess, ..cx.clone() };
                verify::rapid_stack_hits(path, &exact, bodies, (&struck, Reads::Whole), &standing, warns);
            }
            Err(_) => return unread(path, cx, &low, warns),
        }
        if warns.len() > before && said.is_none() {
            said = Some(format!(
                "copy {n} of the pattern folder: a rapid goes into stock that stands there, up to Z{:.3} at most, and not at the first place - raise the R plane or the Retract over it, or cut that stock ahead at each copy",
                cx.stock_top_z
            ));
        }
    }
    // A mesh of unknown fidelity clears nothing.
    if known {
        // The first block at the first place too, also when copy 1 is off: a copy can only add a refusal.
        let each: Vec<Vec<Triangle>> = copies.solids.into_iter().chain(solids.iter().map(|s| s.to_vec())).collect();
        *suspects = unproved(&each, suspects, Reads::Stack);
    }
    said
}

/// The stock at the copies cannot be read, so no low rapid is clear.
fn unread(path: &Toolpath, cx: &VerifyContext, low: &[usize], warns: &mut Vec<Warning>) -> Option<String> {
    let stack = verify::rapid_stack_suspects(path, cx, None, Reads::Stack);
    let named = |at: usize| warns.iter().any(|w| matches!(*w, Warning::ShankHit { at: i, .. } | Warning::RapidInStock { at: i } if i == at));
    let new: Vec<usize> = low.iter().copied().filter(|at| !named(*at)).collect();
    warns.extend(new.iter().map(|&at| if stack.contains(&at) { Warning::ShankHit { at, part: false, point: None, short_mm: 0.0 } } else { Warning::RapidInStock { at } }));
    (!new.is_empty()).then(|| "the stock at the copies of the pattern folder cannot be read, so each rapid under the stock top is held - put the R plane and the Retract over the stock".to_owned())
}
