//! Unit pins of the flute law: which findings are the body's, and which
//! kinds are told. Provenance: our own rules; no vendor material.

use super::{Advice, advice, body_hit};
use crate::operation::{KindInfo, seed_params};
use crate::verify::Warning;

/// #5645: a leaning shank whose cylinder could not be read is still a
/// finding of the shank law, so the flute-reach warning explains it.
#[test]
fn a_shank_enclosure_is_a_body_finding() {
    assert!(body_hit(&Warning::ShankEnclosure {
        at: 0,
        part: true,
        over_mm: 1.5,
    }));
}

/// Each registered kind is told, or has a reason. The kinds that are told
/// are named here, so that a change of the list is a change of this test.
#[test]
fn each_kind_is_told_or_says_why_not() {
    let mut told = Vec::new();
    for (i, k) in KindInfo::ALL.iter().enumerate() {
        match advice(&seed_params(i)) {
            Advice::Always | Advice::Convicted => told.push(format!("{:?}", seed_params(i).kind())),
            Advice::No(why) => assert!(!why.is_empty(), "{}", k.label),
        }
    }
    told.sort();
    assert_eq!(
        told,
        ["Adaptive2D", "Bore", "Circular", "Contour", "Drill", "Face", "Finish3D", "Offset2D", "Pocket", "Pocket3D", "Slot", "Trace", "TrochoidalSlot"]
    );
}
