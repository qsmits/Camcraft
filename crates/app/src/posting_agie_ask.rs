//! What a page asks before an Agie Wire EDM job (flow slice 52f): the four
//! work qualities that the native post knows, the condition row that asks
//! the control for one, and the one wire that those qualities are measured
//! for. The job check (`operation::agie_profile`) reads the same rules, so a
//! page and a refusal cannot disagree.
//!
//! Provenance: our own offline Agie control checks (#2954, #2966, #2986), as
//! the post's quality table states them; no vendor text.

use crate::machine::{Condition, Machine};

use super::{PREVIEW_GAP, Quality, condition_name, quality_of};

/// The one wire diameter, mm, that the native qualities are measured for.
pub const WIRE_MM: f64 = 0.25;

/// Whether a wire of diameter `d` mm is the wire of the native qualities.
#[must_use]
pub fn wire_fits(d: f64) -> bool {
    (d - WIRE_MM).abs() <= 1e-9
}

/// The words of the job check's refusal of a work zero that is not on the
/// stock top: a page that shows the refusal offers to set the work zero.
pub const ZERO_AT_TOP: &str = "the setup Z origin at stock top";

/// The qualities in the order a page lists them.
pub const QUALITIES: [Quality; 4] = [Quality::Ccb030, Quality::Ccb035, Quality::Ccd030, Quality::Ccd070];

/// The words of one quality in a list: its name on the control, the finish
/// it requests and its wire, and the one job a measured row holds for.
#[must_use]
pub fn quality_words(q: Quality) -> String {
    let only = match q {
        Quality::Ccb030 => "",
        Quality::Ccb035 => " \u{b7} one 20 mm punch",
        Quality::Ccd030 | Quality::Ccd070 => " \u{b7} one 40 mm punch",
    };
    format!("{} - Ra {} \u{b5}m, {}{only}", q.name(), q.ra(), q.wire())
}

/// The condition row that requests `q`: its id, role rough, the 0.25 mm wire
/// and the preview gap. The control sets the real offset; the gap only draws
/// the path.
#[must_use]
pub fn condition_for(q: Quality) -> Condition {
    Condition {
        id: condition_name(q).to_owned(),
        role: "rough".to_owned(),
        wire_diameter: Some(WIRE_MM),
        gap: Some(PREVIEW_GAP),
        ..Condition::default()
    }
}

/// Whether `machine` states a condition that requests a native quality.
#[must_use]
pub fn states_a_quality(machine: &Machine) -> bool {
    machine.edm.as_ref().is_some_and(|e| e.conditions.iter().any(|c| quality_of(&c.id).is_some()))
}

/// `machine` with the row of `q` added, or put in the place of a row with
/// the same id. `None` for a machine without a wire EDM section.
#[must_use]
pub fn with_quality(machine: &Machine, q: Quality) -> Option<Machine> {
    let mut m = machine.clone();
    let edm = m.edm.as_mut()?;
    let row = condition_for(q);
    match edm.conditions.iter_mut().find(|c| c.id == row.id) {
        Some(c) => *c = row,
        None => edm.conditions.push(row),
    }
    Some(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_quality_row_reads_back_as_its_quality() {
        for q in QUALITIES {
            let c = condition_for(q);
            assert_eq!(quality_of(&c.id), Some(q));
            assert_eq!((c.role.as_str(), c.wire_diameter, c.gap), ("rough", Some(0.25), Some(PREVIEW_GAP)));
        }
        assert_eq!(quality_words(Quality::Ccb030), "CCB030 - Ra 0.30 \u{b5}m, Berco Cut 0.25");
        assert!(wire_fits(0.25) && !wire_fits(0.30));
    }
}
