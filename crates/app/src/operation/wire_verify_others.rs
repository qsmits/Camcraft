//! The earlier contours of a wire cut's plate (#8347): what the earlier
//! Wire Contours of the same setup take out of the stock before this cut
//! runs, and the ones the laws cannot read, said on the verify line.
//! Provenance: our own glue over the sim crate's wire laws.

use flecs_ecs::prelude::*;

use crate::model;
use crate::verify::wire::{CutSide, TabbedCut};

use super::super::types::{OpParams, WireSide};
use super::cutoff_from;

/// The side the wire laws read for a stated side.
pub(super) fn cut_side(side: WireSide) -> CutSide {
    match side {
        WireSide::Die => CutSide::Die,
        WireSide::Punch => CutSide::Punch,
        WireSide::Left | WireSide::Right => CutSide::Open,
        // #3216: the centre slit is judged as an open run whose kerf burns
        // both sides - the verify's centre reading.
        WireSide::Centre => CutSide::Centre,
    }
}

/// How near (mm) another contour's wire path may come to this one before
/// a contour the laws could not take out of the plate is named as a
/// point to look at (#8347).
const NEAR: f64 = 1.0;

/// The earlier Wire Contours of the same setup (#8347), in program
/// order: what the ones that can be read take out of the plate before
/// this cut runs, their names, and the others - each with why it was
/// not read and, when its path comes within [`NEAR`] of this one, how
/// near.
#[derive(Default)]
pub(super) struct Earlier {
    pub(super) taken: Option<crate::geo2d::Region>,
    pub(super) read: Vec<String>,
    pub(super) unread: Vec<String>,
    /// B5: the drillings whose holes cannot be placed in this setup.
    pub(super) unplaced: Vec<String>,
    /// The earlier operations of other kinds (milling, boring, ...): what
    /// they take out of the plate is not judged (a named limit).
    pub(super) unjudged: Vec<String>,
}

pub(super) fn earlier_cuts(world: &World, e: &Entity) -> Result<Earlier, String> {
    let mut out = Earlier::default();
    // #8347 B: an operation made before its setup existed states none;
    // both are compared by the setup they machine in.
    let setup = crate::program_entry::effective_setup(world, e);
    let mine = model::toolpath_of(world, e);
    for (name, other) in crate::setup::operation_order(world) {
        if other == *e {
            break;
        }
        let Some(o) = model::operation_of(world, &other) else { continue };
        // B5: each drilling before this cut (this setup or an earlier one)
        // is out of the plate, at its real diameter, where it stands here.
        if matches!(o.params, OpParams::Drill { .. }) && !o.suppressed {
            holes(world, setup.as_deref(), &name, &other, &mut out)?;
            continue;
        }
        let OpParams::WireContour(w) = &o.params else {
            if !o.suppressed {
                out.unjudged.push(model::operation_label(world, &name, &other));
            }
            continue;
        };
        if o.suppressed || crate::program_entry::effective_setup(world, &other) != setup {
            continue;
        }
        let cache = model::toolpath_of(world, &other);
        let read = (|| -> Result<crate::geo2d::Region, String> {
            if w.taper_deg != 0.0 || w.four_axis.is_some() {
                return Err("a tapered cut".into());
            }
            let cache = cache.as_ref().ok_or("not generated")?;
            let cond = super::super::wire_op::condition_of(world, o.setup.as_deref(), &o.tool, w)?;
            // S3: each pass at its own offset, split at its travel moves.
            let skims: Vec<f64> = cond.skims.iter().map(|s| s.wire_diameter * 0.5 + s.gap).collect();
            let tabbed = cutoff_from(w, &cache.path)?.map(|s| TabbedCut { cutoff: s.cutoff, skims: s.skims });
            crate::verify::wire::taken(&cache.path, cond.wire_diameter * 0.5 + cond.gap, &skims, cut_side(w.side), tabbed.as_ref())
        })();
        match read {
            Ok(t) => {
                out.taken = Some(match out.taken.take() {
                    None => t,
                    Some(acc) => acc.union(&t).map_err(|e| format!("the cut of {name} cannot be joined to the earlier cuts: {e}"))?,
                });
                out.read.push(name);
            }
            Err(why) => {
                let near = cache.as_ref().zip(mine.as_ref()).map(|(a, b)| nearest(&a.path, &b.path)).filter(|d| *d < NEAR);
                out.unread.push(match near {
                    Some(d) => format!("{name} ({why}) - look at it: its wire path comes within {d:.3} mm of this one"),
                    None => format!("{name} ({why})"),
                });
            }
        }
    }
    Ok(out)
}

/// The least distance (mm, XY) between the moves of two paths, read at
/// their stated points (an arc by its chord): a hint, not a law.
fn nearest(a: &crate::cl::Toolpath, b: &crate::cl::Toolpath) -> f64 {
    let seg = |m: &crate::cl::Move| ([m.from.x, m.from.y], [m.to.x, m.to.y]);
    let to_seg = |p: [f64; 2], (s, t): ([f64; 2], [f64; 2])| {
        let (dx, dy) = (t[0] - s[0], t[1] - s[1]);
        let len = dx * dx + dy * dy;
        let u = if len > 0.0 { (((p[0] - s[0]) * dx + (p[1] - s[1]) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
        ((p[0] - s[0] - u * dx).powi(2) + (p[1] - s[1] - u * dy).powi(2)).sqrt()
    };
    let mut best = f64::INFINITY;
    for ma in &a.moves {
        let sa = seg(ma);
        for mb in &b.moves {
            let sb = seg(mb);
            for d in [to_seg(sa.0, sb), to_seg(sa.1, sb), to_seg(sb.0, sa), to_seg(sb.1, sa)] {
                if d.is_finite() {
                    best = best.min(d);
                }
            }
        }
    }
    best
}

/// The earlier contours of this plate on the verify line (#8347): the
/// ones taken out of the plate, and the ones not judged - a note, never
/// a refusal. `None` when no earlier contour shares the setup.
#[must_use]
pub fn others_said(world: &World, e: &Entity) -> Option<String> {
    let earlier = match earlier_cuts(world, e) {
        Ok(x) => x,
        Err(why) => return Some(format!("not judged against the other contours in this plate: {why}")),
    };
    let mut said = Vec::new();
    if !earlier.read.is_empty() {
        // #8347 D: taken out of the stock; a part model is judged as drawn.
        said.push(format!("judged with the earlier cuts of {} taken out of the stock (the part model as drawn)", earlier.read.join(", ")));
    }
    if !earlier.unread.is_empty() {
        said.push(format!("not judged against the other contours in this plate: {}", earlier.unread.join("; ")));
    }
    if !earlier.unjudged.is_empty() {
        said.push(format!("the steel that {} took out before is not judged - only drilled holes and earlier wire cuts are taken out of the plate", earlier.unjudged.join(", ")));
    }
    (!said.is_empty()).then(|| said.join("; "))
}

/// How near (mm) a start stands on a start hole: the tie's own tolerance.
fn near(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) <= crate::start_hole_tie::SAME_HOLE
}

/// Why the start of `w` cannot be threaded where it stands (final review
/// B4), by name: in a setup that turns or flips the part, a start on the
/// part-frame numbers of a start hole and not where that hole stands
/// here - a start taken before the part was turned. A drilled hole says
/// the Start row's words. A start typed at the hole's place here passes.
pub(super) fn start_problem(world: &World, setup: Option<&str>, w: &crate::operation::WireContourOp) -> Option<String> {
    use crate::start_hole_tie::{hole_words, placed, turns};
    if w.side.is_open_side() || !turns(world, setup) {
        return None;
    }
    let pick = w.picks.start.first().map(|s| [s.xy.x, s.xy.y])?;
    let wire = crate::setup::effective(world, setup)?;
    let h = placed(world, setup).into_iter().find(|h| near(h.hole.at, pick) && h.xy.is_none_or(|xy| !near(xy, pick)))?;
    Some(if h.hole.made_by.is_some() {
        format!("this start stands where the part has its hole, not where the hole stands in this turned setup - {}", super::super::wire_defaults::turned_words(world, &wire, &h))
    } else {
        let here = h.xy.map_or_else(|| "it stands on its side here".to_owned(), |xy| format!("it stands at X{:.3} Y{:.3} here", xy[0], xy[1]));
        format!("this start stands where the part has {}, not where it stands in this turned setup ({here}) - type the start there", hole_words(world, &wire, &h))
    })
}

/// The Review rows of the wire cuts (after the final review): a start that
/// lies inside the stock and on no known hole - a wire cannot be threaded
/// in a solid plate. Known: a start hole of the setup (tied or set by
/// hand), an earlier drilled hole at least as wide as the wire, or a hole
/// of the part model. Not for a start outside the stock or on its edge,
/// nor an open run (it runs in from outside); without a stated stock,
/// nothing is said. A row, never a refusal: the post still writes.
#[must_use]
pub fn start_warnings(world: &World) -> Vec<crate::posting::GateWarning> {
    let mut out = Vec::new();
    for (name, e) in crate::setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else { continue };
        let OpParams::WireContour(w) = &op.params else { continue };
        if op.suppressed || w.side.is_open_side() {
            continue;
        }
        let Some(pick) = w.picks.start.first().map(|s| [s.xy.x, s.xy.y]) else { continue };
        if known_start(world, &e, &op, w, pick).is_some_and(|known| !known) {
            let message = format!("{}: no start hole is known at X{:.3} Y{:.3}: make sure that it is drilled", model::operation_label(world, &name, &e), pick[0], pick[1]);
            out.push(crate::posting::GateWarning { op: name, kind: "wire_start_unknown", message });
        }
    }
    out
}

/// Whether a known hole stands under the start `pick` of `w` (the op
/// `e`); `None` when nothing is to be said (no stock stated, the start
/// outside the stock or on its edge).
fn known_start(world: &World, e: &Entity, op: &crate::schema::Operation, w: &crate::operation::WireContourOp, pick: [f64; 2]) -> Option<bool> {
    let setup = op.setup.as_deref();
    let s = crate::setup_stock::effective_stock_aabb(world, setup)?;
    let inside = pick[0] > s.min.x + EDGE && pick[0] < s.max.x - EDGE && pick[1] > s.min.y + EDGE && pick[1] < s.max.y - EDGE;
    if !inside {
        return None;
    }
    // A start hole of the setup, where it stands there.
    if crate::start_hole_tie::placed(world, setup).iter().any(|h| h.xy.is_some_and(|xy| near(xy, pick))) {
        return Some(true);
    }
    // An earlier drilled hole wider than the wire, around the start.
    let wire = super::super::wire_op::condition_of(world, setup, &op.tool, w).map(|c| c.wire_diameter).unwrap_or(0.0);
    let mine = crate::program_entry::effective_setup(world, e);
    for (key, other) in crate::setup::operation_order(world) {
        if other == *e {
            break;
        }
        let drills = model::operation_of(world, &other).is_some_and(|o| matches!(o.params, OpParams::Drill { .. }) && !o.suppressed);
        if !drills {
            continue;
        }
        for h in crate::start_hole_tie::drilled_by(world, &key, &other) {
            let at = crate::start_hole_tie::in_setup(world, mine.as_deref(), h.at);
            if h.diameter > wire && at.is_some_and(|a| (a[0] - pick[0]).hypot(a[1] - pick[1]) <= h.diameter * 0.5) {
                return Some(true);
            }
        }
    }
    // A hole of the part model: inside one of its outlines, in no steel of it.
    let Ok(hs) = super::super::resolve_params(world, setup, Some(&op.src), &op.params) else { return Some(false) };
    let Ok(sections) = super::model_sections(world, op, &hs, None) else { return Some(false) };
    let at = crate::geo2d::Point2::new(pick[0], pick[1]);
    let modeled = sections.iter().any(|s| {
        !s.part.contains(at) && s.part.loops().iter().filter(|l| l.area() > 0.0).any(|l| crate::geo2d::Region::new(vec![l.clone()]).is_ok_and(|r| r.contains(at)))
    });
    Some(modeled)
}

/// How far inside the stock's edge (mm) a start must stand to be in it.
const EDGE: f64 = 1e-6;

/// B5: the holes that the drilling `name` makes, out of the plate of the
/// wire setup `setup`. A drilling whose holes cannot be placed here (no
/// path, a tilted cut, the part on its side in either setup) is named in
/// `unplaced`. A blind hole is taken out at every height, on the safe side.
fn holes(world: &World, setup: Option<&str>, name: &str, e: &Entity, out: &mut Earlier) -> Result<(), String> {
    let made = crate::start_hole_tie::drilled_by(world, name, e);
    let stated = matches!(model::operation_of(world, e).map(|o| o.params), Some(OpParams::Drill { ref holes, .. }) if !holes.is_empty());
    if made.is_empty() {
        if stated {
            out.unplaced.push(model::operation_label(world, name, e));
        }
        return Ok(());
    }
    let mut discs = Vec::with_capacity(made.len());
    for h in &made {
        let Some(at) = crate::start_hole_tie::in_setup(world, setup, h.at) else {
            out.unplaced.push(h.label.clone());
            return Ok(());
        };
        discs.push(disc(at, h.diameter * 0.5)?);
    }
    let region = crate::geo2d::Region::union_all(discs).map_err(|e| format!("the holes of {name} cannot be read: {e}"))?;
    out.taken = Some(match out.taken.take() {
        None => region,
        Some(acc) => acc.union(&region).map_err(|e| format!("the holes of {name} cannot be joined to the earlier cuts: {e}"))?,
    });
    out.read.push(model::operation_label(world, name, e));
    Ok(())
}

/// A hole's footprint: a polygon round the circle (never inside it), so
/// no steel the drill took is read as there.
fn disc(at: [f64; 2], r: f64) -> Result<crate::geo2d::Loop, String> {
    const N: usize = 72;
    let out = r / (std::f64::consts::PI / N as f64).cos();
    let pts = (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / N as f64;
            crate::geo2d::Point2::new(at[0] + out * a.cos(), at[1] + out * a.sin())
        })
        .collect();
    crate::geo2d::Loop::new(pts).map_err(|e| format!("a hole at X{:.3} Y{:.3} cannot be read: {e}", at[0], at[1]))
}
