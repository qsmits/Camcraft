//! The Wire Contour's verification inputs (#534, part of #290 D7): the
//! op's cached path, its condition's kerf offset, its stated side and
//! start hole, and the part's and stock's sections through the whole
//! height the vertical wire passes - handed to `verify::wire::judge`.
//! Provenance: our own glue over the sim crate's wire laws (whose
//! module head cites the public sources) and the slicer; read live at
//! the post, as the plasma clause reads its paths.

use flecs_ecs::prelude::*;

use crate::geometry::{slice, Triangle};
use crate::model;
use crate::verify::wire::{judge, CutSide, TabbedCut, WireFinding, WireJob, WireSection, WireVerdict};

use super::types::{OpParams, WireSide};
use super::SrcRef;

/// The most heights the wire laws slice: both ends and the planes
/// between them, about every 2 mm.
const MAX_PLANES: usize = 9;
const PLANE_STEP: f64 = 2.0;

fn z_span(f: &[Triangle]) -> Option<(f64, f64)> {
    f.iter().flat_map(|t| [t.a.z, t.b.z, t.c.z]).filter(|z| z.is_finite()).fold(None, |acc, z| match acc {
        None => Some((z, z)),
        Some((lo, hi)) => Some((lo.min(z), hi.max(z))),
    })
}

/// The heights to judge across `lo..hi`: just inside both ends (a
/// horizontal face is never sliced edge-on) and evenly between.
fn planes(lo: f64, hi: f64) -> Vec<f64> {
    let span = hi - lo;
    if !(span.is_finite() && span > 0.0) {
        return vec![lo];
    }
    let eps = (span * 0.01).min(1e-3);
    let n = ((span / PLANE_STEP).ceil() as usize + 1).clamp(2, MAX_PLANES);
    (0..n).map(|i| lo + eps + (span - 2.0 * eps) * i as f64 / (n - 1) as f64).collect()
}

/// Check the full height swept by the wire against each stated guide.
fn check_guide_span(world: &World, setup: Option<&str>, lo: f64, hi: f64) -> Result<(), String> {
    let (_, machine) = crate::machine::of_setup(world, setup);
    let Some(edm) = machine.as_ref().and_then(|m| m.edm.as_ref()) else { return Ok(()) };
    let (_, origin) = crate::posting::wcs_context(world, setup);
    // Place the guides in the same frame as the work, as guide_planes does for
    // the post. Subtracting a decimal origin from the work can round a fit away.
    let world_z = |guide_z: f64| {
        let z = guide_z + origin[2];
        z.is_finite().then_some(z).ok_or("the wire guide height in the work frame is not finite")
    };
    // #4039: work that meets a guide plane is in reach; only a gap past
    // the guide-reach tolerance refuses, and its heights never read "-0.000".
    use crate::machine::wire_edm::{above_guide, below_guide, guide_z, reach_z};
    if let Some(lower) = edm.lower_guide_z
        && below_guide(lo, world_z(lower)?)
    {
        let bottom = reach_z(lo - origin[2], lower);
        return Err(format!("work bottom Z{bottom} is below the lower guide Z{}, outside the guides' reach", guide_z(lower)));
    }
    if let Some(upper) = edm.upper_guide_z
        && above_guide(hi, world_z(upper)?)
    {
        let top = reach_z(hi - origin[2], upper);
        return Err(format!("work top Z{top} is above the upper guide Z{}, outside the guides' reach", guide_z(upper)));
    }
    Ok(())
}

/// Judge one Wire Contour against the world as it stands now: `None`
/// for any other kind; `Err` names why the laws cannot run (no path, no
/// condition, no part to judge against, a section that cannot be cut).
///
/// # Errors
/// Each refusal by name; the gate blocks the post on it.
pub fn wire_verdict(world: &World, e: &Entity) -> Option<Result<WireVerdict, String>> {
    let op = model::operation_of(world, e)?;
    let OpParams::WireContour(w) = &op.params else { return None };
    Some((|| {
        let setup = op.setup.as_deref();
        // A closed cut with no start hole never generates; said by the
        // law's own name, not as a missing path. An open run (#1109,
        // left / right) states none: it is threaded outside the stock.
        if w.picks.first(crate::path_picks::PickRole::Start).is_none() && !w.side.is_open_side() {
            return Ok(WireVerdict { findings: vec![WireFinding::NoStart], ..WireVerdict::default() });
        }
        let cache = model::toolpath_of(world, e).ok_or("the wire laws have no toolpath to judge - generate it first")?;
        let cond = super::wire_op::condition_of(world, setup, &op.tool, w)?;
        if matches!(op.src, SrcRef::Stock) {
            return Err("the wire laws judge the kerf against the part, and this cut is taken from the stock - cut it from the part model".into());
        }
        let hs = super::resolve_params(world, setup, Some(&op.src), &op.params)?;
        let selected = super::wire_sketch::selected(&op.src, &op.params);
        // #3215: a vertical cut of a model whose arcs were read back from
        // the facets is judged under the chord the fit was bounded by.
        let facet_arcs = !selected && w.four_axis.is_none() && w.taper_deg == 0.0 && cache.path.moves.iter().any(|m| m.arc.is_some());
        // #8347 A: the sections as drawn, when earlier cuts were taken out.
        let mut drawn: Option<Vec<WireSection>> = None;
        // #8347: the earlier cuts taken out, and their names, for the words.
        let mut earlier_cut: Option<(crate::geo2d::Region, String)> = None;
        let sections = if selected {
            let name = model::name_of(world, e).ok_or("the selected wire operation has no name")?;
            let sketch = super::wire_sketch::resolve(world, &op, &name, &hs)?;
            let part = crate::geo2d::Region::new(vec![sketch.verify_ring(w)?]).map_err(|e| e.to_string())?;
            let stock = sketch.stock_region()?;
            sketch.check_path(&cache.path, cond.wire_diameter * 0.5 + cond.gap)?;
            let (lo, hi) = (sketch.stock.min.z, sketch.stock.max.z);
            check_guide_span(world, setup, lo, hi)?;
            // Both sections are constant through the complete analytic prism.
            [lo, hi].into_iter().map(|z| WireSection { z, part: part.clone(), stock: Some(stock.clone()) }).collect()
        } else {
            // #8347: the earlier contours of this plate have taken their
            // cuts out of the stock before this one runs.
            let earlier = earlier_cuts(world, e)?;
            if earlier.taken.is_some() {
                drawn = Some(model_sections(world, &op, &hs, None)?);
            }
            let sections = model_sections(world, &op, &hs, earlier.taken.as_ref())?;
            earlier_cut = earlier.taken.map(|t| (t, earlier.read.join(", ")));
            sections
        };
        let side = match w.side {
            WireSide::Die => CutSide::Die,
            WireSide::Punch => CutSide::Punch,
            WireSide::Left | WireSide::Right => CutSide::Open,
            // #3216: the centre slit is judged as an open run whose
            // kerf burns both sides - the verify's centre reading.
            WireSide::Centre => CutSide::Centre,
        };
        let start = w.picks.first(crate::path_picks::PickRole::Start).map(|p| p.xy);
        // Flow slice 50: a start hole that is tied to a drilled hole is checked
        // against the hole that is really made. "Not posted" holds nothing:
        // the operation of the tie is read in this project.
        if let Some(why) = start.and_then(|p| crate::start_hole_tie::threading_problem(world, setup, [p.x, p.y], cond.wire_diameter)) {
            return Err(why);
        }
        let tabbed = cutoff_from(w, &cache.path)?.map(|s| TabbedCut { cutoff: s.cutoff, skims: s.skims });
        let job = WireJob {
            path: &cache.path,
            kerf_offset: cond.wire_diameter * 0.5 + cond.gap,
            // Each skim judged at its own condition's kerf (#538).
            skim_offsets: cond.skims.iter().map(|s| s.wire_diameter * 0.5 + s.gap).collect(),
            side,
            start,
            sections,
            tabbed,
            capture: w.capture,
            // #537: a 4-axis cut's poses are its rulings.
            taper: w.taper_deg != 0.0 || w.four_axis.is_some(),

            burnout: w.burnout.is_some(),
            // #1170: the 4-axis cut's stated verify tolerance; #3210: a
            // constant taper's is the model's chord tolerance.
            verify_tol: match &w.four_axis {
                Some(f) => f.verify_tolerance,
                None if facet_arcs => arc_chord(world, setup, &op.src)?,
                None => taper_chord(world, &op.src, w)?,
            },
            taper_chord: w.four_axis.is_none() && (w.taper_deg != 0.0 || facet_arcs),
            // #8347: the least steel that holds is the cutting wire's diameter.
            wire_diameter: Some(cond.wire_diameter),
            earlier: earlier_cut,
        };
        let mut v = judge(&job);
        // #8347 A: a cut that frees nothing only because an earlier cut
        // already took its piece out (a finish after the rough) is no
        // fault: the line says so (`posting_wire`). Freeing nothing for
        // any other reason stays refused.
        let nothing = |v: &WireVerdict| v.findings.iter().any(|f| matches!(f, WireFinding::NothingFreed { .. }));
        if let Some(drawn) = drawn.filter(|_| nothing(&v))
            && !nothing(&judge(&WireJob { sections: drawn, ..job.clone() }))
        {
            v.findings.retain(|f| !matches!(f, WireFinding::NothingFreed { .. }));
        }
        Ok(v)
    })())
}

/// The verify tolerance of a constant-taper cut (#3210): the chord the
/// importer promises. The generator lays the wire from one height's
/// section, and the facets at the other heights stand off the true wall
/// by up to that chord. A reduced-fidelity source model never widens it
/// (#3281, the rule of #864: a coarse model makes a check stricter,
/// never looser), and a source model of unknown fidelity is refused by
/// the words of its note, never by its sentinel chord as a number. 0 for
/// a cut that states no taper.
fn taper_chord(world: &World, src: &SrcRef, w: &super::types::WireContourOp) -> Result<f64, String> {
    if w.taper_deg == 0.0 {
        return Ok(0.0);
    }
    let names: Vec<&str> = match src {
        SrcRef::Entity(name) => vec![name.as_str()],
        SrcRef::Selection(items) => items.iter().map(|g| g.entity.as_str()).collect(),
        SrcRef::Stock => Vec::new(),
    };
    for n in names {
        let unknown = model::find_by_name(world, n)
            .and_then(|e| crate::model_fidelity::chord_of(world, &e))
            .is_some_and(crate::model_fidelity::is_unknown);
        if unknown {
            return Err(format!("the wire laws cannot judge the taper against model '{n}': {}", crate::mesh_open::unknown_note(world, n)));
        }
    }
    Ok(crate::geometry::import::step::CHORD_CAP)
}

/// The tolerance a model's read-back arcs are judged under (#3215): the
/// chord the generator bounded each arc's sagitta by (the importer's
/// promise plus the model's excess, read as generation reads it,
/// `judged_material`) plus the fit's vertex tolerance.
fn arc_chord(world: &World, setup: Option<&str>, src: &SrcRef) -> Result<f64, String> {
    let m = super::material::judged_material(world, setup, src).map_err(|e| e.to_string())?;
    Ok(crate::geometry::import::step::CHORD_CAP + m.excess + crate::wire_edm::MODEL_ARC_FIT_TOL)
}

fn model_sections(
    world: &World,
    op: &crate::schema::Operation,
    hs: &super::ResolvedHeights,
    taken: Option<&crate::geo2d::Region>,
) -> Result<Vec<WireSection>, String> {
    let setup = op.setup.as_deref();
    let material = super::material::material_of(world, setup, &op.src).map_err(|e| e.to_string())?;
    let stock = model::find_by_name(world, &crate::setup::stock_entity_name(world, setup))
        .and_then(|s| model::world_facets(world, &s))
        .filter(|f| !f.is_empty());
    // The vertical wire cuts everything between its guides: the op's
    // planes, the part and the stock, whichever reaches farther.
    let mut lo = hs.bottom.unwrap_or(f64::INFINITY);
    let mut hi = hs.top.unwrap_or(f64::NEG_INFINITY);
    for (a, b) in [z_span(&material.facets), stock.as_deref().and_then(z_span)].into_iter().flatten() {
        lo = lo.min(a);
        hi = hi.max(b);
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return Err("the wire laws find no height to judge - neither the planes nor the part resolve".into());
    }
    check_guide_span(world, setup, lo, hi)?;
    let cut = |f: &[Triangle], z: f64, what: &str| {
        slice::slice(f, z).map_err(|e| format!("the {what}'s section at Z{z:.3} cannot be cut: {e}"))
    };
    let mut sections = Vec::new();
    for z in planes(lo, hi) {
        let part = cut(&material.facets, z, "part")?;
        let mut stock = stock.as_deref().map(|f| cut(f, z, "stock")).transpose()?;
        if let (Some(st), Some(t)) = (stock.as_mut(), taken) {
            *st = st.difference(t).map_err(|e| format!("the earlier cuts cannot be taken out of the stock at Z{z:.3}: {e}"))?;
        }
        sections.push(WireSection { z, part, stock });
    }
    Ok(sections)
}

/// Where a tabbed cut's passes lie in its path (#539, #538 flow 53b):
/// the tab cut-off and, on a die, each skim after it. `None` for an
/// untabbed cut.
///
/// # Errors
/// A tabbed op whose path does not hold the passes its tabs and skims
/// state (generated before the tabs or a skim were set or removed, or
/// not a tabbed path) - regenerate, never a guess.
pub fn cutoff_from(w: &super::types::WireContourOp, path: &crate::cl::Toolpath) -> Result<Option<crate::wire_edm::PlanSplit>, String> {
    let Some(t) = &w.tabs else { return Ok(None) };
    let (Some(n), Some(pick)) = (t.count, w.picks.first(crate::path_picks::PickRole::Start)) else {
        return Err("the tabs are not fully stated - the tab count and the start hole place the cut-off".into());
    };
    let (n, skims) = (n as usize, w.skims.len());
    crate::wire_edm::plan_split(path, pick.xy, n, skims, w.side).map(Some).ok_or_else(|| match skims {
        0 => format!("the path does not hold the tab cut-off its {n} tab(s) state - regenerate it"),
        s => format!("the path does not hold the tab cut-off and the {s} skim pass(es) its {n} tab(s) and skims state - regenerate it"),
    })
}

/// The leftover a stated sharp inside corner keeps (#3207), as the
/// generator said it on the op's cached path: a note on the verify
/// line, never a refusal. `None` when the op states no sharp corners
/// or its path keeps no rest.
#[must_use]
pub fn sharp_corner_said(world: &World, e: &Entity) -> Option<String> {
    let op = model::operation_of(world, e)?;
    let OpParams::WireContour(w) = &op.params else { return None };
    if !w.sharp_corners {
        return None;
    }
    let cache = model::toolpath_of(world, e)?;
    let note = cache.path.notes.iter().find(|n| n.starts_with(crate::wire_edm::SHARP_NOTE))?;
    Some(note.trim_start_matches("wire EDM: ").to_owned())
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
struct Earlier {
    taken: Option<crate::geo2d::Region>,
    read: Vec<String>,
    unread: Vec<String>,
}

fn earlier_cuts(world: &World, e: &Entity) -> Result<Earlier, String> {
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
        let OpParams::WireContour(w) = &o.params else { continue };
        if o.suppressed || crate::program_entry::effective_setup(world, &other) != setup {
            continue;
        }
        let cache = model::toolpath_of(world, &other);
        let read = (|| -> Result<crate::geo2d::Region, String> {
            if w.taper_deg != 0.0 || w.four_axis.is_some() {
                return Err("a tapered cut".into());
            }
            let cache = cache.as_ref().ok_or("not generated")?;
            let cond = super::wire_op::condition_of(world, o.setup.as_deref(), &o.tool, w)?;
            let k = cond.skims.iter().map(|s| s.wire_diameter * 0.5 + s.gap).fold(cond.wire_diameter * 0.5 + cond.gap, f64::max);
            crate::verify::wire::taken(&cache.path, k)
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
    (!said.is_empty()).then(|| said.join("; "))
}
