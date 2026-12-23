//! What to do about a groove operation that leaves material: its check reads
//! the blade's own cuts against the part between Top and Bottom, so roughing
//! before it does not clear the finding; a window on the groove alone does.
//! Provenance: our own words for our own revolved-blade verdict.

use crate::cl::Toolpath;
use crate::verify::Warning;

use super::OpParams;

/// Put the way out first in the notes of a Groove Rough or Groove Finish that
/// is held for the material it leaves. Nothing for another kind or finding.
pub(super) fn note_rest(params: &OpParams, path: &mut Toolpath, warns: &[Warning]) {
    let (OpParams::GrooveRough { tolerance, .. } | OpParams::GrooveFinish { tolerance, .. }) = params else {
        return;
    };
    let left = warns.iter().filter_map(|w| if let Warning::Envelope { rest_mm, .. } = w { Some(*rest_mm) } else { None }).fold(0.0, f64::max);
    if left > *tolerance {
        path.notes.insert(
            0,
            format!(
                "the blade leaves {left:.3} mm of material between Top and Bottom, where the part is no groove - set Top and Bottom to the two \
                 walls of the groove, and cut the shoulders of the part with Profile Rough"
            ),
        );
    }
}
