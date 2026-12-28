//! The numbers of an operation after a change of what they are made for: another tool,
//! another material, another setup, an edit of the tool, another speed.
//!
//! - A typed speed keeps its surface speed and a typed feed its feed per tooth, never
//!   above the number that was typed. One that nobody typed is that of the tool
//!   ([`super::numbers::own`]), up and down: S and F of one source.
//! - [`follow`], outside of the open page, is that. The numbers that the change itself
//!   states stand as stated.
//! - What a typed number was typed for is kept beside it ([`origins::Chip`]): what runs is the
//!   lower one of the number that stands and of that chip at the teeth and the speed of now.
//! - Any doubt who gave a number counts as typed, so it never goes up: no mark, two marks,
//!   or a mark that the number does not bear out ([`proven`]).
//! - The open page (`tool_change::page`) asks [`at`] too: the user sees the result before he
//!   applies it.
//!
//! Each limit is a ceiling: the machine, the feed that the tool of a Drill or a Thread
//! states, and for a feed that was typed on another tool the chip table and the maximum
//! chip load.
//!
//! Provenance: our own law; Vc = pi D n and F = fz z n of any machining handbook.

use super::{OpParams, shipped_start};
use super::cut_feeds::{each_feed, feeds, hold_to_share, main_feed};
use super::numbers::{Cut, Inputs, SPEED, key, own, usable};
use super::origins::{self, Chip, Number, NumberOrigins, Origin};
use crate::commands::tool::clamp::whole_down;
use crate::schema::Operation;
use crate::tools::Tool;
use crate::{chip_pair, posting};

/// Why a typed feed is not the one of its feed per tooth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Limit {
    /// The number that was typed.
    Typed,
    /// What the tool of a Drill or a Thread states.
    Rating,
    Machine,
    /// The chip table or the maximum chip load of a tool that it was not typed on: the
    /// tool's own feed per tooth is taken.
    Chip,
}

/// What stood beside a typed number: the speed that ran, and the tool.
#[derive(Clone, Copy)]
pub(crate) struct Stood<'a> {
    pub rpm: Option<f64>,
    pub tool: &'a Tool,
    /// It is another tool than the one of now.
    pub away: bool,
}

/// One typed feed after a change.
#[derive(Clone, Debug)]
pub(crate) struct Moved {
    pub what: &'static str,
    pub typed: f64,
    /// The feed per revolution that was typed.
    pub per: f64,
    /// The feed that keeps the feed per tooth.
    pub wanted: f64,
    pub now: f64,
    pub limit: Option<Limit>,
    /// The edges that share the feed now and when it was typed (1: per revolution).
    pub edges: (f64, f64),
    teeth: Option<f64>,
    away: bool,
}

/// A typed speed on another diameter; `per`: rpm x diameter.
#[derive(Clone, Debug)]
pub(crate) struct MovedSpeed {
    pub per: f64,
    pub wanted: f64,
    pub now: f64,
}

/// An operation after a change of what its numbers are made for.
pub(crate) struct Changed {
    pub params: OpParams,
    pub spindle_rpm: Option<f64>,
    pub origins: NumberOrigins,
    pub speed: Option<MovedSpeed>,
    pub feeds: Vec<Moved>,
}

fn as_typed(exact: f64, typed: f64) -> f64 {
    if (exact - typed).abs() <= 1e-9 * typed.abs().max(1.0) { typed } else { whole_down(exact) }
}

/// The own speed `rpm` of an operation with the marks `marks`, on the tool of `to`; `d`: the
/// diameter that it runs on until now.
pub(crate) fn speed_on(rpm: f64, d: f64, to: &Cut<'_>, marks: &NumberOrigins) -> Option<MovedSpeed> {
    let per = marks.chip(SPEED, rpm).map_or(usable(rpm)? * usable(d)?, |c| c.per);
    let wanted = as_typed(per / usable(to.tool.diameter)?, rpm);
    Some(MovedSpeed { per, wanted, now: to.hold.spindle.map_or(wanted, |top| wanted.min(top)).min(rpm) })
}

impl MovedSpeed {
    /// The marks with what the speed was typed for; `d`: the diameter that it runs on now.
    pub(crate) fn keep(&self, marks: &mut NumberOrigins, d: f64) {
        let of = |per| Chip { stands: self.now, per, teeth: None };
        marks.keep(SPEED.to_owned(), of(self.per), Some(of(self.now * d)));
    }
}

impl Stood<'_> {
    /// What the feed `typed` of `p` was typed for, where it stood beside this.
    fn chip(&self, p: &OpParams, typed: f64) -> Option<Chip> {
        let teeth = self.tool.flutes.filter(|z| *z > 0 && !matches!(p, OpParams::Drill { .. })).map(f64::from);
        Some(Chip { stands: typed, per: typed / self.rpm.and_then(usable)?, teeth })
    }
}

/// Do the feeds of `p` go with a spindle speed of the operation's own?
fn turns_freely(p: &OpParams, tool: &Tool) -> bool {
    posting::spins_spindle(tool.kind) && !posting::feed_depends_on_spindle(p, Some(tool.kind))
}

/// The numbers of `op` at its own speed `spindle` (`None`: that of the tool) on `to`.
/// `follow`: do the feeds that nobody typed, and do the steps, follow the tool? `stood`:
/// what stood beside each typed feed, by its row; one that has none stays as it is.
pub(crate) fn at<'a>(op: &Operation, spindle: Option<f64>, to: &Cut<'_>, follow: (bool, bool), stood: &dyn Fn(&str) -> Option<Stood<'a>>) -> Changed {
    let mut out = Changed { params: op.params.clone(), spindle_rpm: spindle, origins: op.origins.clone(), speed: None, feeds: Vec::new() };
    let its = own(&op.params, spindle, to);
    let follows = |n: &Number| op.origins.of(*n) == Origin::Given && if matches!(n, Number::Feed | Number::Plunge | Number::Return) { follow.0 } else { follow.1 };
    for n in origins::read(&op.params).numbers().filter(follows) {
        origins::put(&mut out.params, n, &its);
    }
    let Some(rpm) = spindle.or_else(|| to.tool_speed()).and_then(usable).filter(|_| turns_freely(&op.params, to.tool)) else { return out };
    for (what, typed) in feeds(&op.params) {
        if usable(typed).is_none() || super::numbers::is_given(op, what) {
            continue;
        }
        let Some(s) = stood(what) else { continue };
        let Some(Chip { per, teeth, .. }) = op.origins.chip(&key(what), typed).or_else(|| s.chip(&op.params, typed)) else { continue };
        let edges = to.tool.flutes.filter(|z| *z > 0).zip(teeth).map_or((1.0, 1.0), |(z, was)| (f64::from(z), was));
        let wanted = as_typed(per * rpm * edges.0 / edges.1, typed);
        let (mut now, mut limit) = (wanted, None);
        for (why, top) in [(Limit::Typed, Some(typed)), (Limit::Rating, to.rating(&op.params)), (Limit::Machine, to.hold.top_of(&op.params, what))] {
            if let Some(top) = top.filter(|t| now > *t) {
                (now, limit) = (top, Some(why));
            }
        }
        out.feeds.push(Moved { what, typed, per, wanted, now, limit, edges, teeth, away: s.away });
    }
    hold_to_the_tool(op, &out.params, &its, spindle, to, &mut out.feeds);
    each_feed(&mut out.params, |what, f| {
        if let Some(m) = out.feeds.iter().find(|m| m.what == what) {
            *f = m.now;
        }
    });
    for m in &out.feeds {
        let plain = Stood { rpm: Some(rpm), tool: to.tool, away: false }.chip(&op.params, m.now);
        out.origins.keep(key(m.what), Chip { stands: m.now, per: m.per, teeth: m.teeth }, plain);
    }
    out
}

/// The chip table and the maximum chip load of a tool, for the feeds that were typed on
/// another one. Each is judged by itself (the others at a crawl): one that is over gives
/// way to the own feed of the tool, never to a higher one. With the main feed the others
/// that belong to it give way too.
fn hold_to_the_tool(op: &Operation, params: &OpParams, its: &OpParams, spindle: Option<f64>, to: &Cut<'_>, moved: &mut [Moved]) {
    let Some(rpm) = to.speed(spindle).filter(|_| moved.iter().any(|m| m.away)) else { return };
    let main = main_feed(&op.params);
    let own_feeds = feeds(its);
    let over = |m: &Moved| {
        let mut params = params.clone();
        each_feed(&mut params, |what, f| *f = if what == m.what { m.now } else { f.min(1.0) });
        let trial = Operation { tool: to.name.to_owned(), params, spindle_rpm: spindle, ..op.clone() };
        chip_pair::phrase_in(to.material, &trial, to.tool, rpm).is_some()
    };
    let main_over = moved.iter().any(|m| m.away && m.what == main && over(m));
    let its = |what: &str| own_feeds.iter().find(|(w, _)| *w == what);
    for m in moved.iter_mut().filter(|m| m.away) {
        if !(main_over || over(m)) {
            continue;
        }
        // A feed that no tool states takes that of the main feed.
        let stated = if matches!(m.what, "feed" | "plunge feed") { its(m.what) } else { its(main) };
        if let Some((_, top)) = stated.filter(|(_, top)| m.now > *top) {
            (m.now, m.limit) = (*top, Some(Limit::Chip));
        }
    }
}

/// The marks of `op`, which stands on `at`, without the ones that its numbers do not bear out:
/// a feed or a speed that the file says is the tool's, and that is not what its source gives
/// there. Somebody changed it by hand, or another build wrote it. It counts as typed, so
/// nothing raises it.
#[must_use]
pub(crate) fn proven(op: &Operation, at: &Cut<'_>) -> NumberOrigins {
    let mut marks = op.origins.clone();
    if !posting::spins_spindle(at.tool.kind) || crate::cutting_turn::css_op(&op.params) {
        return marks;
    }
    if marks.held_speed && !op.spindle_rpm.zip(shipped_start::speed(&op.params, at)).is_some_and(|(now, its)| origins::close(now, its)) {
        marks.held_speed = false;
    }
    let mut its = own(&op.params, op.spindle_rpm, at);
    if marks.of(Number::Feed) != Origin::Given {
        origins::put(&mut its, Number::Feed, &op.params);
    }
    let main = if matches!(op.params, OpParams::Drill { .. }) { Number::Plunge } else { Number::Feed };
    let is = |its: &OpParams, n| origins::number(&op.params, n).zip(origins::number(its, n)).is_some_and(|(now, its)| origins::close(now, its));
    if marks.of(main) == Origin::Given && !is(&its, main) {
        marks.set(main, Origin::Unknown);
        // A Drill has one feed, in two numbers.
        if main == Number::Plunge {
            marks.set(Number::Feed, Origin::Unknown);
        }
        origins::put(&mut its, main, &op.params);
    }
    hold_to_share(&mut its, |_| true);
    for n in [Number::Feed, Number::Plunge, Number::Return] {
        if n != main && marks.of(n) == Origin::Given && origins::number(&op.params, n).is_some() && !is(&its, n) {
            marks.set(n, Origin::Unknown);
        }
    }
    for n in [Number::Stepover, Number::Stepdown, Number::Helix, Number::Lead, Number::Peck] {
        if marks.of(n) == Origin::Given && !origins::same(origins::read(&op.params).of(n), origins::read(&its).of(n)) {
            marks.set(n, Origin::Unknown);
        }
    }
    marks
}

/// `op` for a copy that can land on another tool, material or setup: the marks that `at`
/// bears out, and what each typed number is typed for there.
#[must_use]
pub(crate) fn remembered(op: &Operation, at: &Cut<'_>) -> NumberOrigins {
    let marked = Operation { origins: proven(op, at), ..op.clone() };
    let mut marks = marked.origins.clone();
    let here = Stood { rpm: op.spindle_rpm.or_else(|| at.tool_speed()), tool: at.tool, away: false };
    for (what, typed) in feeds(&op.params).into_iter().filter(|(what, _)| !super::numbers::is_given(&marked, what)) {
        if let Some(chip) = marks.chip(&key(what), typed).or_else(|| here.chip(&op.params, typed)) {
            marks.chips.insert(key(what), chip);
        }
    }
    if let Some((rpm, m)) = op.spindle_rpm.filter(|_| !marks.held_speed).and_then(|rpm| Some((rpm, speed_on(rpm, at.tool.diameter, at, &marks)?))) {
        marks.chips.insert(SPEED.to_owned(), Chip { stands: rpm, per: m.per, teeth: None });
    }
    marks
}

/// `op`, a copy whose marks were [`remembered`] where it was copied, on `to`.
#[must_use]
pub(crate) fn land_copy(op: &Operation, to: &Cut<'_>) -> Changed {
    moved(op, op, &op.origins, (to, to, false), true, &[])
}

/// The operation `now` after a change that made `to` of `from`, where `was` stood; outside
/// of the open page. What differs between `was` and `now` and what `stated` names (names in
/// the file) was given by the change itself. `steps`: the tool or the material is another one.
#[must_use]
pub(crate) fn follow(was: &Operation, now: &Operation, from: &Cut<'_>, to: &Cut<'_>, steps: bool, stated: &[String]) -> Changed {
    // Another machine alone leaves what the user typed: the post names what is over (#1241).
    let same = Inputs::of(from).but_the_machine() == Inputs::of(to).but_the_machine();
    moved(was, now, &proven(was, from), (from, to, same), steps, stated)
}

/// [`follow`], with the marks `sure` that `was` really has. `same`: the tool and
/// the material did not change, so a typed number stands at the speed that it had, also over
/// a limit.
fn moved(was: &Operation, now: &Operation, sure: &NumberOrigins, (from, to, same): (&Cut<'_>, &Cut<'_>, bool), steps: bool, stated: &[String]) -> Changed {
    let same_kind = was.params.kind() == now.params.kind();
    let mut given: Vec<String> = stated.to_vec();
    if same_kind {
        given.extend(origins::differing(&was.params, &now.params));
    }
    let mut op = now.clone();
    for (n, _) in origins::NUMBERS {
        if sure.of(n) != was.origins.of(n) && now.origins.of(n) == Origin::Given {
            op.origins.set(n, Origin::Unknown);
        }
    }
    // A suggestion that the user took is made again for his tool in the same material; with
    // another one, or other values for it in the tool, the operation takes what its tool gives.
    let values = |cut: &Cut<'_>| crate::cutting_rows::row_in(cut.tool, cut.material).filter(|r| r.material.is_some());
    let stays = from.name == to.name && from.material == to.material && values(from) == values(to);
    let to = &Cut { suggests: from.suggests && sure.held_speed && stays, ..*to };
    let ran = was.spindle_rpm.or_else(|| from.tool_speed());
    let speed_given = was.spindle_rpm != now.spindle_rpm || given.iter().any(|w| w == SPEED);
    let free = turns_freely(&op.params, to.tool) && !crate::cutting_turn::css_op(&op.params);
    let mut speed = None;
    let mut spindle = now.spindle_rpm.filter(|_| posting::spins_spindle(to.tool.kind));
    let nobodys = spindle.is_none() || (!speed_given && now.origins.held_speed && sure.held_speed);
    if free && nobodys {
        spindle = super::numbers::suggested_speed(&op, to, was.origins.held_speed);
    } else if let Some(rpm) = spindle.filter(|_| free && !same && !speed_given && !feeds(&op.params).is_empty()) {
        speed = speed_on(rpm, from.tool.diameter, to, &op.origins);
        spindle = speed.as_ref().map_or(Some(rpm), |m| Some(m.now));
    }
    let still = same && same_kind && spindle == was.spindle_rpm;
    let stood = |_: &str| (!still).then_some(Stood { rpm: ran, tool: from.tool, away: from.name != to.name });
    let mut out = at(&op, spindle, to, (true, steps || !same_kind), &stood);
    out.speed = speed;
    out.origins.held_speed = free && nobodys && spindle.is_some();
    if let Some(m) = &out.speed {
        m.keep(&mut out.origins, to.tool.diameter);
    }
    // The feeds of a turning kind have no marks. In another material they keep their feed per turn
    // at most, as each typed one.
    if from.name == to.name && from.material != to.material {
        crate::turn_feed::hold_per_turn(&mut out.params, ran, spindle.or_else(|| to.tool_speed()));
    }
    // #9631: the start value of a turning feed goes down to that of another insert or material.
    let turned = crate::turn_feed::on_change(&out.params, spindle, (from.tool, from.material), (to.tool, to.material));
    if let Some(params) = turned.filter(|_| from.name != to.name || from.material != to.material) {
        out.params = params;
    }
    origins::copy(&mut out.params, &now.params, Some(&given));
    given.iter().for_each(|what| { out.origins.chips.remove(what); });
    // What is made from the cutting feed goes with the one that the change states.
    hold_to_share(&mut out.params, |n| op.origins.of(n) == Origin::Given);
    out
}
