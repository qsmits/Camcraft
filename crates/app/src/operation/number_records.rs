//! What a typed speed or feed was typed for: made at a change, and kept beside
//! the number that the change left (`origins::Stated`).
//! Provenance: our own memory of our own numbers.

use super::cut_feeds::feeds;
use super::numbers::{Cut, usable};
use super::origins::{self, Number, NumberOrigins, Origin, Stated};
use crate::posting;
use crate::schema::Operation;

/// Keep what was typed beside the number `now`. The number that was typed, on
/// the tool and at the speed that it was typed for, needs no record.
pub(super) fn record(origins: &mut NumberOrigins, what: &str, typed: &Stated, now: f64, to: &Cut<'_>, speed: Option<f64>) {
    let same_tool = typed.tool == to.name && origins::close(typed.diameter, to.tool.diameter) && typed.flutes == to.tool.flutes.unwrap_or(0);
    if same_tool && origins::close(typed.value, now) && speed.is_some_and(|s| origins::close(typed.rpm, s)) {
        origins.drop_record(what);
    } else {
        origins.remember(what, Stated { stands: now, ..typed.clone() });
    }
}

/// `value` of `op` as typed for `cut`.
pub(super) fn typed_for(op: &Operation, cut: &Cut<'_>, value: f64) -> Option<Stated> {
    let rpm = cut.speed(op.spindle_rpm).filter(|_| posting::spins_spindle(cut.tool.kind))?;
    Some(Stated { value: usable(value)?, rpm, tool: cut.name.to_owned(), diameter: usable(cut.tool.diameter)?, flutes: cut.tool.flutes.unwrap_or(0), stands: value })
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

/// `next` after a command that moved its speed or a feed without a word of the
/// user on the others: each typed feed that still is the one of `was` keeps what
/// it was typed for (`cut`: what `was` was made for).
pub(crate) fn recall(next: &mut Operation, was: &Operation, cut: &Cut<'_>) {
    let (before, stood) = (remembered(was, cut), feeds(&was.params));
    for (what, value) in feeds(&next.params) {
        let given = matches!((what, next.origins.of(Number::Feed), next.origins.of(Number::Plunge)), ("feed", Origin::Given, _) | ("plunge feed", _, Origin::Given));
        let same = stood.iter().any(|(w, v)| *w == what && origins::close(*v, value));
        if !given
            && same
            && let Some(typed) = before.stated(&key(what), value)
        {
            next.origins.remember(&key(what), typed.clone());
        }
    }
}

/// The name of the typed speed, and of a typed feed, in the project file.
pub(super) const SPEED: &str = "spindle_rpm";

pub(super) fn key(what: &str) -> String {
    what.replace(' ', "_")
}
