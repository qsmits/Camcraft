//! What a typed speed or feed was typed for: made at a change, and kept beside
//! the number that the change left (`origins::Stated`).
//! Provenance: our own memory of our own numbers.

use super::OpParams;
use super::cut_feeds::{each_feed, feeds, main_feed};
use super::numbers::{Cut, usable};
use super::origins::{self, Number, NumberOrigins, Origin, Stated};
use crate::commands::tool::clamp::whole_down;
use crate::posting;
use crate::schema::Operation;
use crate::tools::ToolKind;

/// Keep what was typed beside the number `now`. The number that was typed, on
/// the tool and at the speed that it was typed for, needs no record.
pub(super) fn record(origins: &mut NumberOrigins, what: &str, typed: &Stated, now: f64, to: &Cut<'_>, speed: Option<f64>) {
    let same_tool = typed.tool == to.name && origins::close(typed.diameter, to.tool.diameter) && typed.flutes == to.tool.flutes.unwrap_or(0);
    if same_tool && origins::close(typed.value, now) && speed.is_some_and(|s| origins::close(typed.rpm, s)) {
        origins.drop_record(what);
    } else {
        origins.remember(what, Stated { stands: now, at: speed.unwrap_or(typed.at), ..typed.clone() });
    }
}

/// `value` of `op` as typed for `cut`.
pub(super) fn typed_for(op: &Operation, cut: &Cut<'_>, value: f64) -> Option<Stated> {
    let rpm = cut.speed(op.spindle_rpm).filter(|_| posting::spins_spindle(cut.tool.kind))?;
    Some(Stated { value: usable(value)?, rpm, tool: cut.name.to_owned(), diameter: usable(cut.tool.diameter)?, flutes: cut.tool.flutes.unwrap_or(0), stands: value, at: rpm })
}

/// The origins of `op` with a record of what each typed number is made for.
pub(crate) fn remembered(op: &Operation, cut: &Cut<'_>) -> NumberOrigins {
    let mut out = op.origins.clone();
    if feeds(&op.params).is_empty() {
        return out;
    }
    let speed = op.spindle_rpm.map(|s| (SPEED.to_owned(), s));
    for (what, value) in speed.into_iter().chain(feeds(&op.params).into_iter().map(|(what, v)| (key(what), v))) {
        if op.origins.stated(&what, value).is_none()
            && let Some(typed) = typed_for(op, cut, value)
        {
            out.remember(&what, typed);
        }
    }
    out
}

/// The feeds of `op` that somebody typed go with the speed of its tool from
/// `from` to `to`, where the program moved that speed. Down: the feed per tooth of
/// before. Up again: the one that was typed, at most the typed number. `op` has the
/// records of what its feeds were typed for ([`remembered`]).
pub(crate) fn at_speed(op: &mut Operation, from: &Cut<'_>, to: &Cut<'_>) {
    at_speeds(op, (from.speed(op.spindle_rpm), to.speed(op.spindle_rpm)), over(op, from), to, None);
}

/// Did the tool of `op` run faster than the spindle, by its own speed? Then a feed
/// that was left on a faster machine still stands for the speed of that one.
fn over(op: &Operation, cut: &Cut<'_>) -> bool {
    op.spindle_rpm.is_none() && cut.tool_speed().zip(cut.hold.spindle).is_some_and(|(s, top)| s > top)
}

/// [`at_speed`] from one speed to another; the feed `stays` is stated for the new
/// one.
fn at_speeds(op: &mut Operation, speeds: (Option<f64>, Option<f64>), over: bool, to: &Cut<'_>, stays: Option<&str>) {
    let (Some(ran), Some(now)) = speeds else { return };
    let kind = to.tool.kind;
    if !posting::spins_spindle(kind) || to.tool.turning.is_some() || posting::feed_depends_on_spindle(&op.params, Some(kind)) {
        return;
    }
    let mut params = op.params.clone();
    each_feed(&mut params, |what, f| {
        if stays == Some(what) || is_given(op, what) {
            return;
        }
        let Some(typed) = op.origins.stated(&key(what), *f).cloned() else { return };
        let was = if over { typed.at.max(ran) } else { ran };
        if origins::close(was, now) {
            return;
        }
        let next = if now < was {
            whole_down(*f * now / was)
        } else {
            let edges = match (typed.flutes, to.tool.flutes) {
                (a, Some(b)) if a > 0 && b > 0 && !matches!(to.tool.kind, ToolKind::Drill) => f64::from(b) / f64::from(a),
                _ => 1.0,
            };
            let kept = whole_down(typed.value * edges * now / typed.rpm).min(typed.value);
            to.hold.top_of(&op.params, what).map_or(kept, |top| kept.min(top)).max(*f)
        };
        *f = next;
        record(&mut op.origins, &key(what), &typed, next, to, Some(now));
    });
    op.params = params;
}

/// `next` after a suggestion that moved the speed of `was` to `rpm` and stated the
/// main feed: each other typed feed goes with the speed, and keeps what it was
/// typed for (`cut`: what `was` was made for).
pub(crate) fn recall(next: &mut Operation, was: &Operation, cut: &Cut<'_>, rpm: f64) {
    let main = main_feed(&next.params);
    let mut others = Operation { origins: remembered(was, cut), ..was.clone() };
    at_speeds(&mut others, (cut.speed(was.spindle_rpm), Some(rpm)), over(was, cut), cut, Some(main));
    // A feed that the suggestion states is one for the new speed; for a turning
    // operation and a drill it states both.
    next.origins.drop_record(&key(main));
    if cut.tool.turning.is_some() || matches!(was.params, OpParams::Drill { .. }) {
        next.origins.drop_record(&key("feed"));
        return;
    }
    let moved = feeds(&others.params);
    each_feed(&mut next.params, |what, f| {
        let Some((_, v)) = moved.iter().find(|(w, _)| *w == what).filter(|_| what != main && !is_given(was, what)) else { return };
        *f = *v;
        if what == "plunge feed" {
            next.origins.set(Number::Plunge, was.origins.of(Number::Plunge));
        }
        match others.origins.stated(&key(what), *v) {
            Some(typed) => next.origins.remember(&key(what), typed.clone()),
            None => next.origins.drop_record(&key(what)),
        }
    });
}

/// Did nobody type the feed `what` of `op`?
pub(crate) fn is_given(op: &Operation, what: &str) -> bool {
    match what {
        "feed" => op.origins.of(Number::Feed) == Origin::Given,
        "plunge feed" => op.origins.of(Number::Plunge) == Origin::Given,
        _ => false,
    }
}

/// A record speaks for the number that a change left. The user typed another one:
/// it says nothing any more, also when he types the number of the record later.
pub(super) fn end_records(op: &mut Operation) {
    let now = feeds(&op.params);
    for what in ["feed", "plunge feed", "finish feed", "boundary feed", "ramp entry feed", "entry plunge feed"] {
        let speaks = now.iter().any(|(w, v)| *w == what && op.origins.stated(&key(what), *v).is_some());
        if !speaks {
            op.origins.drop_record(&key(what));
        }
    }
}

/// The name of the typed speed, and of a typed feed, in the project file.
pub(super) const SPEED: &str = "spindle_rpm";

pub(crate) fn key(what: &str) -> String {
    what.replace(' ', "_")
}
