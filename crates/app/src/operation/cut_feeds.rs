//! The cutting feeds that an operation states, by the names of its page.
//! Provenance: our own operation parameters.

use super::OpParams;
use super::origins::{self, Number};
use super::tool_seed::{PLUNGE_SHARE, RETURN_SHARE};

/// The numbers that are made from the cutting feed, each with its share of it. The other
/// feeds that nobody typed need no line here, because no number of them is stored: a ramp
/// and a finish or a boundary pass run at the cutting feed, an entry plunge at the plunge
/// feed, and a lead-in at a percentage of the cutting feed.
const SHARES: [(Number, f64); 2] = [(Number::Plunge, PLUNGE_SHARE), (Number::Return, RETURN_SHARE)];

/// No number of `p` that is `made` from the cutting feed is over its share of the cutting
/// feed that `p` runs, rounded down. It only goes down. A Drill runs one feed, and a
/// Thread the one that its tool states.
pub(crate) fn hold_to_share(p: &mut OpParams, made: impl Fn(Number) -> bool) {
    if matches!(p, OpParams::Drill { .. } | OpParams::Thread { .. }) {
        return;
    }
    let Some(feed) = origins::number(p, Number::Feed).filter(|f| f.is_finite() && *f > 0.0) else { return };
    for (n, share) in SHARES {
        let top = crate::commands::tool::clamp::whole_down(feed * share);
        if made(n) && origins::number(p, n).is_some_and(|v| v > top) {
            origins::set(p, n, top);
        }
    }
}

/// The cutting feeds that `p` states, mm/min, each by its row's name. A 0
/// ("Auto") and an unset feed state nothing.
pub(crate) fn each_feed(p: &mut OpParams, mut f: impl FnMut(&'static str, &mut f64)) {
    match p {
        OpParams::Drill { feed, plunge_feed, deep_peck, .. } => {
            f("feed", feed);
            f("plunge feed", plunge_feed);
            if let Some(v) = deep_peck.as_mut().and_then(|deep| deep.preposition_feed.as_mut()) {
                f("pre-position feed", v);
            }
            return;
        }
        OpParams::Thread { feed, plunge_feed, .. } => {
            f("feed", feed);
            f("plunge feed", plunge_feed);
            return;
        }
        OpParams::SlotUndercut(op) => {
            f("feed", &mut op.feed);
            f("plunge feed", &mut op.plunge_feed);
            return;
        }
        OpParams::Contour { finish_feed: Some(v), .. } => f("finish feed", v),
        OpParams::Finish3D { boundary_feed: Some(v), .. } => f("boundary feed", v),
        _ => {}
    }
    let Some(feed) = crate::cutting::feed_mut(p) else { return };
    f("feed", feed);
    if let Some(v) = crate::plunge_feed::plunge_mut(p) {
        f("plunge feed", v);
    }
    if let Some(links) = p.links_mut() {
        let a = &mut links.approach;
        for (what, v) in [("ramp entry feed", &mut a.ramp_feed), ("entry plunge feed", &mut a.plunge_feed)] {
            if *v > 0.0 {
                f(what, v);
            }
        }
    }
}

pub(crate) fn feeds(p: &OpParams) -> Vec<(&'static str, f64)> {
    let mut out = Vec::new();
    each_feed(&mut p.clone(), |what, v| out.push((what, *v)));
    out
}

/// The feed that the program of `p` runs, by its row's name.
pub(crate) fn main_feed(p: &OpParams) -> &'static str {
    if matches!(p, OpParams::Drill { .. }) { "plunge feed" } else { "feed" }
}

#[cfg(test)]
#[path = "cut_feeds_tests.rs"]
mod tests;
