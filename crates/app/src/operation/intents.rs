//! What a typed speed or feed means, and the number that it gives on a tool, at a
//! speed and under the limits of now. The intent is stored exactly and is never a
//! result; the number of the operation is a result and never a base.
//!
//! - A feed means a feed per tooth: its feed per revolution and the teeth of its
//!   tool then. A speed means a surface speed: rpm x diameter.
//! - `top`: no change raises a typed number above the one that a landed change left.
//!   The page that tries tools does not move it ([`landed`]).
//!
//! Provenance: our own law; Vc = pi D n and F = fz z n of any machining handbook.

use super::OpParams;
use super::cut_feeds::feeds;
use super::numbers::{Cut, Limit, usable};
use super::origins::{Intent, Number, Origin, close};
use crate::commands::tool::clamp::whole_down;
use crate::posting;
use crate::schema::Operation;

/// The name of the typed speed in the project file.
pub(crate) const SPEED: &str = "spindle_rpm";

/// The name of a feed in the project file.
pub(crate) fn key(what: &str) -> String {
    what.replace(' ', "_")
}

/// Did nobody type the feed `what` of `op`?
pub(crate) fn is_given(op: &Operation, what: &str) -> bool {
    match what {
        "feed" => op.origins.of(Number::Feed) == Origin::Given,
        "plunge feed" => op.origins.of(Number::Plunge) == Origin::Given,
        _ => false,
    }
}

/// The feeds that somebody typed, where they go with a spindle speed.
pub(crate) fn typed_feeds(op: &Operation, cut: &Cut<'_>) -> Vec<(&'static str, f64)> {
    if !posting::spins_spindle(cut.tool.kind) || posting::feed_depends_on_spindle(&op.params, Some(cut.tool.kind)) {
        return Vec::new();
    }
    feeds(&op.params).into_iter().filter(|(what, v)| usable(*v).is_some() && !is_given(op, what)).collect()
}

/// `value`, typed as a feed at the speed `rpm` with the tool of `cut`.
fn feed_at(value: f64, rpm: f64, cut: &Cut<'_>) -> Intent {
    Intent { typed: value, per: value / rpm, teeth: cut.tool.flutes.unwrap_or(0), top: value, fell: None }
}

fn speed_on(rpm: f64, cut: &Cut<'_>) -> Option<Intent> {
    Some(Intent { typed: rpm, per: usable(rpm)? * usable(cut.tool.diameter)?, teeth: 0, top: rpm, fell: None })
}

/// The rpm that the intent `i` wants on the tool of `cut`, and the one that it gets.
/// A rounding never raises a speed, and the slowest speed of the machine raises none.
pub(super) fn speed_now(i: &Intent, cut: &Cut<'_>) -> Option<(f64, f64)> {
    let wanted = as_typed(i.per / usable(cut.tool.diameter)?, i.typed);
    Some((wanted, cut.hold.spindle.map_or(wanted, |top| wanted.min(top)).min(i.top)))
}

fn as_typed(exact: f64, typed: f64) -> f64 {
    if (exact - typed).abs() <= 1e-9 * typed.abs().max(1.0) { typed } else { whole_down(exact) }
}

/// A feed that the intent gives now.
pub(super) struct FeedNow {
    pub wanted: f64,
    pub now: f64,
    pub limit: Option<Limit>,
    /// The edges that share the feed now and when it was typed (1: per revolution).
    pub edges: (f64, f64),
}

/// The feed `what` of `p` from its intent at `rpm`.
pub(super) fn feed_now(i: &Intent, what: &str, p: &OpParams, rpm: f64, cut: &Cut<'_>) -> FeedNow {
    let edges = match cut.tool.flutes {
        Some(z) if z > 0 && i.teeth > 0 && !matches!(p, OpParams::Drill { .. }) => (f64::from(z), f64::from(i.teeth)),
        _ => (1.0, 1.0),
    };
    let wanted = as_typed(i.per * rpm * edges.0 / edges.1, i.typed);
    let (mut now, mut limit) = (wanted, None);
    for (why, top) in [(Limit::Typed, Some(i.top)), (Limit::Rating, cut.rating(p)), (Limit::Machine, cut.hold.top_of(p, what))] {
        if let Some(top) = top.filter(|t| now > *t) {
            (now, limit) = (top, Some(why));
        }
    }
    FeedNow { wanted, now, limit, edges }
}

/// An intent for each typed number that has none. Nobody knows the speed that it was
/// typed for (a project of before), so the highest possible one counts: that of the
/// tool, also above the machine.
pub(crate) fn fill(op: &mut Operation, cut: &Cut<'_>) {
    if op.origins.intent(SPEED).is_none()
        && let Some(i) = op.spindle_rpm.and_then(|rpm| speed_on(rpm, cut))
    {
        op.origins.intend(SPEED, i);
    }
    let Some(rpm) = op.spindle_rpm.and_then(usable).or_else(|| cut.tool_speed()) else { return };
    for (what, v) in typed_feeds(op, cut) {
        if op.origins.intent(&key(what)).is_none() {
            op.origins.intend(&key(what), feed_at(v, rpm, cut));
        }
    }
}

/// The user has made an edit: each typed number that its intent does not give is a new
/// one, typed for the speed that runs now.
pub(crate) fn settle(op: &mut Operation, cut: &Cut<'_>) {
    match op.spindle_rpm {
        None => op.origins.drop_intent(SPEED),
        Some(rpm) => {
            let stands = op.origins.intent(SPEED).is_some_and(|i| rpm <= i.top + 1e-6 && (close(rpm, i.typed) || speed_now(i, cut).is_some_and(|(_, now)| close(now, rpm))));
            if !stands && let Some(i) = speed_on(rpm, cut) {
                op.origins.intend(SPEED, i);
            }
        }
    }
    let Some(rpm) = cut.speed(op.spindle_rpm) else { return };
    let typed = typed_feeds(op, cut);
    for (what, v) in &typed {
        let stands = op.origins.intent(&key(what)).is_some_and(|i| *v <= i.top + 1e-6 && (i.fell.is_some() || close(*v, i.typed) || close(*v, feed_now(i, what, &op.params, rpm, cut).now)));
        if !stands {
            op.origins.intend(&key(what), feed_at(*v, rpm, cut));
        }
    }
    let stated = feeds(&op.params);
    let gone: Vec<&str> = FEEDS.into_iter().filter(|what| is_given(op, what) || !stated.iter().any(|(w, _)| w == what)).collect();
    for what in gone {
        op.origins.drop_intent(&key(what));
    }
}

const FEEDS: [&str; 6] = ["feed", "plunge feed", "finish feed", "boundary feed", "ramp entry feed", "entry plunge feed"];

/// The numbers of `op` have landed in the document: no later change raises them.
pub(crate) fn landed(op: &mut Operation) {
    let now = op.spindle_rpm.map(|v| (SPEED.to_owned(), v)).into_iter().chain(feeds(&op.params).into_iter().map(|(what, v)| (key(what), v))).collect::<Vec<_>>();
    for (what, v) in now {
        op.origins.land(&what, v);
    }
}
