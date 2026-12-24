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
use crate::verify::wire::{cut_stock, judge, CutSide, TabbedCut, WireFinding, WireJob, WireSection, WireVerdict};

use super::types::OpParams;
use super::SrcRef;

#[path = "wire_verify_others.rs"]
mod others;
use others::{cut_side, earlier_cuts};
#[path = "wire_verify_passage.rs"]
mod passage;
pub use others::others_said;
#[path = "wire_verify_prior.rs"]
mod prior;
use prior::prior_cuts;
pub(super) use prior::standing_setups;
pub use passage::{start_warnings, threads_outside};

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
        let side = cut_side(w.side);
        // #8347 A: the sections as drawn, when earlier cuts were taken out.
        let mut drawn: Option<Vec<WireSection>> = None;
        // #8347: the earlier cuts taken out, and their names, for the words.
        let mut earlier_cut: Option<(crate::geo2d::Region, String)> = None;
        let mut unplaced: Vec<String> = Vec::new();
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
            let closed = !matches!(side, CutSide::Open | CutSide::Centre);
            let (whole, sections) = model_sections(world, e, &op, &hs, earlier.taken.as_ref(), closed)?;
            if earlier.taken.is_some() {
                drawn = Some(whole);
            }
            earlier_cut = earlier.taken.map(|t| (t, earlier.read.join(", ")));
            unplaced = earlier.unplaced;
            sections
        };
        let start = w.picks.first(crate::path_picks::PickRole::Start).map(|p| p.xy);
        // Flow slice 50: a start hole that is tied to a drilled hole is checked
        // against the hole that is really made. "Not posted" holds nothing:
        // the operation of the tie is read in this project.
        if let Some(why) = start.and_then(|p| crate::start_hole_tie::threading_problem(world, setup, [p.x, p.y], cond.wire_diameter)) {
            return Err(why);
        }
        // B4: a start taken before the part was turned, by name.
        if let Some(why) = others::start_problem(world, e, &op, w) {
            return Err(why);
        }
        let tabbed = cutoff_from(w, &cache.path)?.map(|s| TabbedCut { cutoff: s.cutoff, skims: s.skims });
        // B5: a hole that cannot be placed leaves the tabs' steel unknown.
        if tabbed.is_some() && !unplaced.is_empty() {
            return Err(format!("the tabs are not judged: the holes of {} cannot be placed in this setup (no toolpath, a tilted cut, or the part on its side) - generate it, or judge the tabs without it", unplaced.join(", ")));
        }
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
        // #8347: subtracting earlier cuts must never clear a refusal on
        // the plate as drawn. A second die pass is a note only when the
        // drawn plate passes every check and the slug is already gone.
        if let Some(sections) = drawn {
            let original = judge(&WireJob { sections, earlier: None, ..job });
            if original.findings.is_empty() && side == CutSide::Die {
                v.findings.retain(|f| !matches!(f, WireFinding::NothingFreed { .. }));
            } else if v.findings.is_empty() && !original.findings.is_empty() {
                return Ok(original);
            }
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

fn op_z_span(
    hs: &super::ResolvedHeights,
    part: &[Triangle],
    stock: Option<&[Triangle]>,
    prior_name: Option<&str>,
) -> Result<(f64, f64), String> {
    let mut lo = hs.bottom.unwrap_or(f64::INFINITY);
    let mut hi = hs.top.unwrap_or(f64::NEG_INFINITY);
    for (a, b) in [z_span(part), stock.and_then(z_span)].into_iter().flatten() {
        lo = lo.min(a);
        hi = hi.max(b);
    }
    if !(lo.is_finite() && hi.is_finite()) {
        return Err(match prior_name {
            Some(name) => format!("earlier wire cut '{name}' has no resolved height to judge against the stock"),
            None => "the wire laws find no height to judge - neither the planes nor the part resolve".into(),
        });
    }
    Ok((lo, hi))
}

fn slice_at(f: &[Triangle], z: f64, what: &str) -> Result<crate::geo2d::Region, String> {
    slice::slice(f, z).map_err(|e| format!("the {what}'s section at Z{z:.3} cannot be cut: {e}"))
}

/// The part and the stock at each judged height, the stock as the setup holds it.
fn drawn_sections(
    world: &World,
    op: &crate::schema::Operation,
    hs: &super::ResolvedHeights,
    stock: Option<&[Triangle]>,
) -> Result<Vec<WireSection>, String> {
    let setup = op.setup.as_deref();
    let material = super::material::material_of(world, setup, &op.src).map_err(|e| e.to_string())?;
    // The vertical wire cuts everything between its guides: the op's
    // planes, the part and the stock, whichever reaches farther.
    let (lo, hi) = op_z_span(hs, &material.facets, stock, None)?;
    check_guide_span(world, setup, lo, hi)?;
    let at = |z: f64| {
        let part = slice_at(&material.facets, z, "part")?;
        let stock = stock.map(|f| slice_at(f, z, "stock")).transpose()?;
        Ok(WireSection { z, part, stock })
    };
    planes(lo, hi).into_iter().map(at).collect()
}

/// The sections as the setup holds them, and with the earlier cuts taken out of
/// the stock: each earlier wire cut at its own heights (#8360), and `taken`, what
/// the drilled holes and the cuts of this plate take out (#8347).
fn model_sections(
    world: &World,
    e: &Entity,
    op: &crate::schema::Operation,
    hs: &super::ResolvedHeights,
    taken: Option<&crate::geo2d::Region>,
    closed_follower: bool,
) -> Result<(Vec<WireSection>, Vec<WireSection>), String> {
    let setup = op.setup.as_deref();
    if crate::setup_stock::uses_carried_stock(world, setup)
        && let Some(why) = crate::setup_stock::carry_refusal_for(world, setup)
    {
        return Err(why);
    }
    let stock = crate::setup_stock::effective_stock_facets(world, setup).filter(|f| !f.is_empty());
    let priors = prior_cuts(world, e, setup, stock.as_deref())?;
    let drawn = drawn_sections(world, op, hs, stock.as_deref())?;
    let mut cut = drawn.clone();
    for s in &mut cut {
        let Some(st) = s.stock.as_mut() else { continue };
        for prior in &priors {
            *st = cut_stock(st, s.z, &prior.as_ref(), closed_follower)?;
        }
        if let Some(t) = taken {
            *st = st.difference(t).map_err(|e| format!("the earlier cuts cannot be taken out of the stock at Z{:.3}: {e}", s.z))?;
        }
    }
    Ok((drawn, cut))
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
