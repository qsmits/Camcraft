//! The one plunge feed that an operation states.
//! Provenance: our own operation parameters; no vendor material.

use crate::operation::OpParams;

/// The plunge feed of `p`, for the kinds that state one.
pub(crate) fn plunge_mut(p: &mut OpParams) -> Option<&mut f64> {
    match p {
        OpParams::Contour { plunge_feed, .. }
        | OpParams::Pocket { plunge_feed, .. }
        | OpParams::Adaptive2D { plunge_feed, .. }
        | OpParams::Offset2D { plunge_feed, .. }
        | OpParams::Circular { plunge_feed, .. }
        | OpParams::Slot { plunge_feed, .. }
        | OpParams::Bore { plunge_feed, .. }
        | OpParams::Pocket3D { plunge_feed, .. }
        | OpParams::RotaryOffset { plunge_feed, .. }
        | OpParams::MultiAxisRough { plunge_feed, .. }
        | OpParams::Finish3D { plunge_feed, .. }
        | OpParams::Face { plunge_feed, .. }
        | OpParams::Engrave { plunge_feed, .. }
        | OpParams::VCarve { plunge_feed, .. }
        | OpParams::Chamfer2D { plunge_feed, .. }
        | OpParams::Trace { plunge_feed, .. }
        | OpParams::TrochoidalSlot { plunge_feed, .. }
        | OpParams::Deburr { plunge_feed, .. }
        | OpParams::MultiAxisDeburr { plunge_feed, .. }
        | OpParams::Contour5D { plunge_feed, .. }
        | OpParams::Parallel5D { plunge_feed, .. }
        | OpParams::Swarf { plunge_feed, .. }
        | OpParams::AdvancedSwarf { plunge_feed, .. }
        | OpParams::RotaryContour { plunge_feed, .. }
        | OpParams::RotaryParallel { plunge_feed, .. }
        | OpParams::RotaryFlow { plunge_feed, .. }
        | OpParams::RotaryGuided { plunge_feed, .. }
        | OpParams::Flow5D { plunge_feed, .. }
        | OpParams::MultiAxisContour { plunge_feed, .. } => Some(plunge_feed),
        _ => None,
    }
}
