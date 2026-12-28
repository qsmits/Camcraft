//! #9556: a Plasma Profile refuses a DXF whose outline is broken, by its place.
//!
//! A whole profile or a picked layer is cut by its closed outlines. An outline
//! that is open would be cut on its line, half a kerf into the part, and an
//! outline that the chainer could not chain would be missing from the program.
//! Both are refused. A chain that is picked by itself is the user's statement
//! that it is an open run, so it is cut on its line - but not when it is open
//! only because import left out short pieces at its ends.
//!
//! Provenance: our own reading of our own sketch chains; no vendor material.

use std::hash::{DefaultHasher, Hasher};

use flecs_ecs::prelude::World;

use crate::geo2d::Point2;
use crate::geometry::sketch_chains::{outline_faults, ChainError, OutlineFault};
use crate::machining2d::GenError;
use crate::script::dxf::unit_word;

use super::{FeatureSel, OpParams, SrcRef};

/// Salt the stamp `h` of a Plasma Profile that is refused for a broken outline.
/// Its cache from before the refusal can hold the wrong program, so it reads
/// Stale; each other operation keeps its stamp.
pub(super) fn stamp_salt(world: &World, src: &SrcRef, params: &OpParams, h: &mut DefaultHasher) {
    if matches!(params, OpParams::PlasmaProfile(_)) && refuse_broken_outline(world, src).is_err() {
        h.write(b"plasma-broken-outline-9556");
    }
}

/// Refuse the first fault of the outlines that `src` takes.
pub(super) fn refuse_broken_outline(world: &World, src: &SrcRef) -> Result<(), GenError> {
    for name in crate::sketch_model::source_profiles(world, src) {
        let Some((_, sketch)) = crate::sketch::find(world, &name) else {
            continue;
        };
        let data = &sketch.data;
        let faults = outline_faults(data.primitives(), data.chains(), data.join_tolerance())
            .map_err(|e| GenError::Invalid(format!("DXF profile '{name}' cannot be checked for broken outlines: {e}")))?;
        let mut taken = faults.iter().filter_map(|f| Some((f, takes(src, &name, f)?)));
        let Some((fault, how)) = taken.next() else {
            continue;
        };
        let place = Place::of(data.units().applied, data.join_tolerance());
        let more = match taken.count() {
            0 => String::new(),
            1 => " One more place has a fault.".to_owned(),
            n => format!(" {n} more places have a fault."),
        };
        return Err(GenError::Invalid(format!("plasma profile: {}{more}", place.text(&name, fault, how))));
    }
    Ok(())
}

/// How the source takes a chain or a piece of the drawing.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    /// With the whole profile, or with its layer.
    Drawing,
    /// As a chain that is picked by itself.
    Picked,
}

/// How `src` takes the geometry of `fault`; `None` when it does not, or when
/// the fault is an open run that the user picked as one.
fn takes(src: &SrcRef, name: &str, fault: &OutlineFault) -> Option<How> {
    let (layer, chain) = match fault {
        OutlineFault::Lost { layer, .. } => (layer, None),
        OutlineFault::Open { layer, chain, .. } => (layer, Some(*chain)),
    };
    let SrcRef::Selection(items) = src else {
        return matches!(src, SrcRef::Entity(_)).then_some(How::Drawing);
    };
    let of_profile = || items.iter().filter(|g| g.entity == name).map(|g| &g.feature);
    if chain.is_some_and(|id| of_profile().any(|f| matches!(f, FeatureSel::SketchChain(c) if *c == id))) {
        return matches!(fault, OutlineFault::Open { dropped: 1.., .. }).then_some(How::Picked);
    }
    of_profile().any(|f| matches!(f, FeatureSel::SketchLayer(l) if l == layer)).then_some(How::Drawing)
}

/// Writes places and lengths in the unit of the drawing, so that the user finds
/// them in the program that made it.
struct Place {
    unit: String,
    mm: f64,
    decimals: usize,
    tolerance: f64,
}

impl Place {
    fn of(unit: crate::geometry::drawing::Unit, tolerance: f64) -> Self {
        let mm = unit.millimeters_per_unit();
        // About a micron in each unit: 3 decimals of a millimetre, 4 of an inch.
        let decimals = (mm.log10().round() + 3.0).clamp(0.0, 9.0) as usize;
        Self { unit: unit_word(unit), mm, decimals, tolerance }
    }

    fn number(&self, mm: f64) -> String {
        let text = format!("{:.*}", self.decimals, mm / self.mm);
        // A rounded -0 is 0.
        match text.strip_prefix('-') {
            Some(rest) if rest.chars().all(|c| matches!(c, '0' | '.')) => rest.to_owned(),
            _ => text,
        }
    }

    fn at(&self, p: Point2) -> String {
        format!("X{} Y{}", self.number(p.x), self.number(p.y))
    }

    fn text(&self, name: &str, fault: &OutlineFault, how: How) -> String {
        let unit = &self.unit;
        match fault {
            OutlineFault::Lost { layer, at, error } => format!(
                "DXF profile '{name}' has an outline on layer '{layer}' that cannot be cut, and the program would leave it out: \
                 at {} (drawing coordinates, {unit}) {}. Repair the drawing there.",
                self.at(*at),
                why(error)
            ),
            OutlineFault::Open { layer, start, end, dropped, .. } => {
                let gap = (start.x - end.x).hypot(start.y - end.y);
                let left_out = match dropped {
                    0 => String::new(),
                    1 => format!(" Import left out 1 piece there that is shorter than the join tolerance ({:.3} mm).", self.tolerance),
                    n => format!(" Import left out {n} pieces there that are shorter than the join tolerance ({:.3} mm).", self.tolerance),
                };
                let way_out = match how {
                    How::Drawing if *dropped == 0 => " Close the gap in the drawing. To cut this run on its line, pick it by itself.",
                    _ => " Close the gap in the drawing.",
                };
                format!(
                    "DXF profile '{name}' has an outline on layer '{layer}' that is not closed: its ends are at {} and {} \
                     (drawing coordinates, {unit}), a gap of {} {unit} ({gap:.3} mm). The cut would go along the line, into the part.{left_out}{way_out}",
                    self.at(*start),
                    self.at(*end),
                    self.number(gap),
                )
            }
        }
    }
}

/// What stands at the place of lost geometry.
fn why(error: &ChainError) -> String {
    match error {
        ChainError::Branch { degree, .. } => format!("{degree} curve ends meet, and an outline cannot branch"),
        ChainError::SelfCrossing { .. } => "the outline crosses or touches itself".to_owned(),
        ChainError::ZeroArea => "the outline encloses no area".to_owned(),
        ChainError::DegenerateSegment { .. } => "all the pieces are shorter than the join tolerance".to_owned(),
        other => other.to_string(),
    }
}
