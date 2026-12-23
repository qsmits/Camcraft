//! #3525: a milling operation whose tool body above the flutes meets
//! material is named by that cause, FIRST, with the flute length that
//! clears it. The depth law is `camcraft_sim::verify::flute_reach`; this
//! file picks the operations and places the finding. Provenance: the shop
//! rule that the depth of cut stays within the flute length (machine-tool
//! handbooks); our own reading.
//!
//! - A note, first in the notes, with the tool's name. The 2D level kinds
//!   ([`Advice::Always`]) get it for each cut deeper than the flutes. The
//!   other kinds get it only when the body was convicted.
//! - A warning, first in the warnings, only when the shank and holder laws
//!   convicted the body on this path: then it explains the findings after
//!   it. Without them, the body passed beside every wall, and the note is
//!   the whole word (#3525 decision: the collision laws decide the post).
//! - Never a reason the post is held.
//!
//! The length: flutes that reach from the lowest tip to the top of the
//! stock (or of the part, where it stands higher) put the whole body over
//! all material, so they clear it wherever the path goes.
//!
//! A rapid that meets the part with the body ALONE (a lift beside a wall)
//! is told as the shank finding it is, not as a rapid through the part. It
//! holds the post as before; a rapid whose cutting edge meets the part, or
//! that cannot be read, stays `RapidInPart`.

use crate::cl::{Toolpath, normalize_axis};
use crate::geometry::Triangle;
use crate::operation::OpParams;
use crate::tools::ToolGeom;
use crate::verify::{self, Cutter, ThreadBore, Warning};

use super::generate::{DepthLaw, contain_into};

/// What a kind is told about the flutes of its tool.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Advice {
    /// Each cut deeper than the flutes: a stack of levels down from the stock.
    Always,
    /// Only where the shank and holder laws convicted the body.
    Convicted,
    /// Never, for this reason.
    No(&'static str),
}

/// The advice of each kind. Exhaustive on purpose: a new kind does not
/// compile until it says what it is told, or why it is told nothing.
fn advice(params: &OpParams) -> Advice {
    match params {
        OpParams::Pocket { .. } | OpParams::Adaptive2D { .. } | OpParams::Offset2D { .. } | OpParams::Contour { .. } => Advice::Always,
        OpParams::Face { .. }
        | OpParams::Slot { .. }
        | OpParams::TrochoidalSlot { .. }
        | OpParams::Circular { .. }
        | OpParams::Trace { .. }
        | OpParams::Drill { .. }
        | OpParams::Bore { .. }
        | OpParams::Pocket3D { .. }
        | OpParams::Finish3D { .. } => Advice::Convicted,
        OpParams::Engrave { .. }
        | OpParams::VCarve { .. }
        | OpParams::Chamfer2D { .. }
        | OpParams::Deburr { .. }
        | OpParams::MultiAxisDeburr { .. } => Advice::No("a pointed cutter's flute is its cone: a longer one is another cutter"),
        OpParams::Thread { .. } => Advice::No("a thread mill's cutting length is its thread form, and its neck is the reach"),
        OpParams::SlotUndercut(_) => Advice::No("the neck stands under a roof: a taller head does not clear it"),
        OpParams::Contour5D { .. }
        | OpParams::Parallel5D { .. }
        | OpParams::Swarf { .. }
        | OpParams::AdvancedSwarf { .. }
        | OpParams::MultiAxisRough { .. }
        | OpParams::Flow5D { .. }
        | OpParams::MultiAxisContour { .. }
        | OpParams::RotaryContour { .. }
        | OpParams::RotaryParallel { .. }
        | OpParams::RotaryOffset { .. }
        | OpParams::RotaryFlow { .. }
        | OpParams::RotaryGuided { .. } => Advice::No("the tool leans or the part turns: a depth along Z is not the reach"),
        OpParams::Facing { .. }
        | OpParams::ProfileRough { .. }
        | OpParams::ProfileFinish { .. }
        | OpParams::GrooveRough { .. }
        | OpParams::GrooveFinish { .. }
        | OpParams::Part { .. }
        | OpParams::Threading { .. }
        | OpParams::Chamfering { .. }
        | OpParams::TaperTurning { .. }
        | OpParams::MultiPassTurning { .. }
        | OpParams::FormTurning { .. }
        | OpParams::BoringTurning { .. } => Advice::No("a turning insert has no flutes: its holder law names the holder"),
        OpParams::Probe { .. } => Advice::No("a probe cuts nothing: its stylus law names the stem"),
        OpParams::PlasmaProfile(_)
        | OpParams::WaterjetProfile(_)
        | OpParams::LaserProfile(_)
        | OpParams::CenterPunch(_)
        | OpParams::WireContour(_)
        | OpParams::SinkerBurn(_)
        | OpParams::SinkerSideBurn(_) => Advice::No("no rotating cutter"),
    }
}

/// The findings of the body above the flutes: the shank and holder laws.
fn body_hit(w: &Warning) -> bool {
    matches!(
        w,
        Warning::ShankHit { .. }
            | Warning::HolderHit { .. }
            | Warning::SweepHit { .. }
            | Warning::ShankEnclosure { .. }
    )
}

/// The tool as this law reads it.
pub(super) struct Mounted<'a> {
    pub geom: &'a ToolGeom,
    pub cutter: &'a Cutter,
    pub name: &'a str,
}

/// The solids the path was judged against, and the allowances of the
/// containment law that judged them.
pub(super) struct Solids<'a> {
    pub stock_top_z: f64,
    /// The source's facets. `of_stock`: they are the raw stock, which the
    /// tool may cut; the parts in it are `kept`.
    pub source: &'a [Triangle],
    pub of_stock: bool,
    pub kept: &'a [Triangle],
    pub neighbours: &'a [Triangle],
    pub law: DepthLaw,
    pub stl: f64,
    pub excess: f64,
    pub file_tolerance: bool,
    pub bores: &'a [ThreadBore],
}

impl Solids<'_> {
    /// The parts that no move may enter.
    fn parts(&self) -> impl Iterator<Item = &[Triangle]> {
        let own = (!self.of_stock || self.kept.is_empty()).then_some(self.source);
        own.into_iter().chain([self.kept, self.neighbours]).filter(|f| !f.is_empty())
    }

    /// The highest point that the body can meet.
    fn top(&self) -> f64 {
        self.parts().flatten().flat_map(|t| [t.a.z, t.b.z, t.c.z]).fold(self.stock_top_z, f64::max)
    }
}

/// Tell each rapid that meets the part with the body alone as the shank
/// finding it is. The cutting edge is read again, without the body, against
/// every part under the law and the allowances of the first reading.
fn name_lifts(params: &OpParams, path: &Toolpath, warns: &mut Vec<Warning>, cutter: &Cutter, solids: &Solids) {
    let at: Vec<usize> = warns.iter().filter_map(|w| if let Warning::RapidInPart { at } = w { Some(*at) } else { None }).collect();
    let moves: Vec<_> = at.iter().filter_map(|&i| path.moves.get(i).cloned()).collect();
    if at.is_empty() || moves.len() != at.len() {
        return;
    }
    let edge = Cutter { shank_radius: 0.0, holder_radius: 0.0, neck: None, body: None, ..*cutter };
    let rapids = Toolpath { moves, ..Toolpath::default() };
    let mut met = Vec::new();
    for part in solids.parts() {
        contain_into(&mut met, &rapids, part, &edge, solids.law, solids.stl, solids.excess, solids.file_tolerance, params, solids.bores);
    }
    // Any finding of the edge, of any kind, keeps the rapid as it was told.
    let clear = |k: usize| met.iter().all(|w| verify::moves_named(w)[0].is_some_and(|m| m != k));
    let lifts: Vec<usize> = at.iter().enumerate().filter(|(k, _)| clear(*k)).map(|(_, &i)| i).collect();
    for w in warns.iter_mut() {
        if let Warning::RapidInPart { at } = *w
            && lifts.contains(&at)
        {
            *w = Warning::ShankHit { at, part: true, point: None, short_mm: 0.0 };
        }
    }
}

/// A convicted move with the tool upright: the length is measured along Z.
fn upright(path: &Toolpath, w: &Warning) -> bool {
    verify::moves_named(w)[0].and_then(|i| path.moves.get(i)).is_some_and(|m| match m.axis {
        None => true,
        Some(a) => normalize_axis(a).is_some_and(|a| a[2] >= 1.0 - 1e-9),
    })
}

/// The note of a convicted body: the tool's own numbers and the ways out
/// that clear it.
fn convicted_note(tool: &Mounted, w: &Warning, part_only: bool) -> Option<String> {
    let Warning::FluteShort { flute_mm, depth_mm, .. } = *w else {
        return None;
    };
    let (shank, cutter) = (2.0 * tool.geom.shank_radius, 2.0 * tool.geom.radius);
    if shank <= cutter + 1e-6 {
        return verify::flute_note(tool.name, w);
    }
    // A thinner shank helps beside the finished part, while the holder
    // stays over the cut.
    let holder_clear = flute_mm + tool.geom.shank_len >= depth_mm;
    let thin = if part_only && holder_clear { ", or a shank not thicker than the cutter" } else { ", or cut less deep" };
    Some(format!(
        "{}: the shank \u{d8}{shank:.3} mm is thicker than the cutter \u{d8}{cutter:.3} mm and meets material above the {flute_mm:.3} mm \
         flutes; this operation cuts {depth_mm:.3} mm deep - use a tool with at least {depth_mm:.3} mm of flutes{thin}",
        tool.name
    ))
}

/// Tell the lifts of the body, then put the flute-reach note first in the
/// path's notes and, when the body was convicted, its warning first in
/// `warns`. Nothing for a kind without the advice, or when the cut stays
/// within the flute length.
pub(super) fn name_first(params: &OpParams, path: &mut Toolpath, warns: &mut Vec<Warning>, tool: &Mounted, solids: &Solids) {
    let advice = advice(params);
    if matches!(advice, Advice::No(_)) {
        return;
    }
    name_lifts(params, path, warns, tool.cutter, solids);
    let hits: Vec<&Warning> = warns.iter().filter(|w| body_hit(w)).collect();
    let convicted = !hits.is_empty() && hits.iter().all(|w| upright(path, w));
    if !convicted && advice != Advice::Always {
        return;
    }
    let top = if convicted { solids.top() } else { solids.stock_top_z };
    let Some(w) = verify::flute_reach(path, tool.geom, top) else {
        return;
    };
    let part_only = hits.iter().all(|w| matches!(w, Warning::ShankHit { part: true, .. } | Warning::SweepHit { part: true, .. }));
    let note = if convicted { convicted_note(tool, &w, part_only) } else { verify::flute_note(tool.name, &w) };
    let any_hit = !hits.is_empty();
    if let Some(note) = note {
        path.notes.insert(0, note);
    }
    if any_hit {
        warns.insert(0, w);
    }
}

#[cfg(test)]
#[path = "flute_law_tests.rs"]
mod tests;
