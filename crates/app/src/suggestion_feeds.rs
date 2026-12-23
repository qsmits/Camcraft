//! The feeds a cutting-data suggestion writes into an operation (#8143, the
//! read of #8151 v7, B1 and S4): every feed that the program posts, so our
//! own suggestion never trips our own chip check.
//!
//! - A Drill (with a drill or any other tool, a chamfer mill too) posts its
//!   plunge feed in each cycle: both its feeds take the suggested F.
//! - A milling kind's cutting feed takes F, raised for a thin chip under an
//!   adaptive load. A plunge, a ramp or helix and the cut out of it stand
//!   in material at the full width: they take at most the table's feed
//!   without that raise (`base`). Under a raise the Auto ramp feed (it
//!   would follow the raised F) is stated at `base` and the lead-in feed
//!   at the thinning factor's percent. A slower number stays: the
//!   suggestion never raises a feed the user typed lower.
//! - The 2D Contour's finish feed and the 3D Finish's boundary feed have no
//!   seed: unset, the pass runs at the cutting feed and so follows F. A
//!   stated one was typed by the user: it stays, and the chip check goes on
//!   judging it by its own row.
//!
//! Provenance: our own law over our own chip table (`cutting::suggest`).

use crate::cutting::{self, Suggestion};
use crate::operation::OpParams;

/// The table's feed without the raise for a thin chip: what a cut at the
/// full width may run. F itself where nothing was raised.
#[must_use]
pub fn base_feed(s: &Suggestion) -> f64 {
    s.thinning.map_or(s.feed, |f| (s.feed * f).floor().min(s.feed))
}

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
        OpParams::SlotUndercut(p) => Some(&mut p.plunge_feed),
        _ => None,
    }
}

/// `p` with the suggestion's feeds; `None` for a kind with no milling or
/// drill feed to suggest.
#[must_use]
pub fn with_suggestion(p: &OpParams, s: &Suggestion) -> Option<OpParams> {
    let mut p = p.clone();
    if let Some((feed, plunge)) = crate::cutting_hole::hole_feeds_mut(&mut p) {
        (*feed, *plunge) = (s.feed, s.feed);
        return Some(p);
    }
    *cutting::feed_mut(&mut p)? = s.feed;
    let base = base_feed(s);
    let cap = |v: &mut f64| {
        if v.is_finite() && *v > base {
            *v = base;
        }
    };
    if let Some(plunge) = plunge_mut(&mut p) {
        cap(plunge);
    }
    if let Some(links) = p.links_mut() {
        let a = &mut links.approach;
        let raised = base < s.feed;
        if raised && a.ramp_feed <= 0.0 {
            a.ramp_feed = base;
        }
        cap(&mut a.ramp_feed);
        if a.plunge_feed > 0.0 {
            cap(&mut a.plunge_feed);
        }
        if raised && let Some(f) = s.thinning {
            a.lead_feed_pct = a.lead_feed_pct.min((100.0 * f).floor());
        }
    }
    Some(p)
}
