//! The cutting feeds that an operation states, by the names of its page.
//! Provenance: our own operation parameters.

use super::OpParams;

/// The cutting feeds that `p` states, mm/min, each by its row's name. A 0
/// ("Auto") and an unset feed state nothing.
pub(crate) fn each_feed(p: &mut OpParams, mut f: impl FnMut(&'static str, &mut f64)) {
    match p {
        OpParams::Drill { feed, plunge_feed, .. } | OpParams::Thread { feed, plunge_feed, .. } => {
            f("feed", feed);
            f("plunge feed", plunge_feed);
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
