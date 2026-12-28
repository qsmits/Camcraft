//! Another tool on an operation (the owner's decision of 23 Dec): the
//! surface speed and the feed per tooth that the operation states stay; the
//! spindle speed and the feeds are calculated for the new diameter and
//! number of flutes. One function for the operation page and the command.
//!
//! - The speed and the feeds come from `operation::landing`, which every
//!   other change asks too. Here are the steps, and the words on what stayed.
//! - The command raises no number of the operation; on the page a number that
//!   nobody typed follows the tool (`page`).
//! - A typed depth per pass stays; one deeper than the new
//!   tool's cutting length gives way to the tool's own, and so does a stepover
//!   wider than the tool, with a line. A Face's typed stepover keeps its share
//!   of the diameter.
//! - A number that nobody typed is the new tool's (`operation::origins`).
//!
//! Provenance: our own law; Vc = pi D n of any machining handbook.

use std::f64::consts::PI;

use flecs_ecs::prelude::World;

use crate::operation::OpParams;
use crate::operation::cut_feeds::{feeds, main_feed};
use crate::operation::numbers::{self, Cut, Limit, Moved, usable};
use crate::operation::origins::{self, Number, NumberOrigins, Origin};
use crate::schema::Operation;
use crate::tools::Tool;
use crate::units::{self, Unit};

#[path = "tool_change/page.rs"]
mod page;
pub use page::{Numbers, Typed, on_page, stored_marks};

/// The numbers of the operation with its new tool.
#[derive(Clone, Debug, PartialEq)]
pub struct Changed {
    pub params: OpParams,
    pub spindle_rpm: Option<f64>,
    pub origins: NumberOrigins,
    /// What stayed, and what could not: "Vc 120 kept: 6366 rpm". `None` when
    /// the operation stated no speed and no feed, or nothing had to move.
    pub kept: Option<String>,
}

/// The typed steps that the tool of `to` cannot take, or that go with its size. `from`: the
/// tool that a step was typed on, where it is another one. `own`: the numbers that the tool
/// gives. The words of what gave way.
fn fit_steps<'a>(op: &mut Operation, from: &dyn Fn(Number) -> Option<&'a Tool>, to: &Cut<'_>, own: &OpParams, u: Unit) -> Vec<String> {
    let mut said = Vec::new();
    let sizes = from(Number::Stepover).and_then(|t| usable(t.diameter)).zip(usable(to.tool.diameter));
    if op.origins.of(Number::Stepover) != Origin::Given
        && let (OpParams::Face { stepover, .. }, Some((was, now))) = (&mut op.params, sizes)
        && was != now
        && stepover.is_finite()
    {
        *stepover = ((*stepover * now / was * 1000.0).round() / 1000.0).max(0.001);
    }
    let mm = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    for (n, what, limit) in [
        (Number::Stepdown, "stepdown", usable(to.tool.flute_len)),
        (Number::Stepover, "stepover", usable(to.tool.diameter)),
    ] {
        if op.origins.of(n) != Origin::Given
            && from(n).is_some()
            && let (Some(v), Some(limit), Some(its)) = (origins::number(&op.params, n), limit, origins::number(own, n))
            && v > limit + 1e-6
            && its < v
        {
            origins::put(&mut op.params, n, own);
            op.origins.set(n, Origin::Given);
            said.push(format!("{what} {} is too much for {}: {} taken", mm(v), to.name, mm(its)));
        }
    }
    said
}

fn vc_words(per: f64, u: Unit) -> String {
    let vc = PI * per / 1000.0;
    match u {
        Unit::Inches => format!("{:.0} SFM", vc / 0.3048),
        Unit::Millimeters => format!("Vc {vc:.0}"),
    }
}

/// "0.050 mm/tooth" of a feed at a speed.
fn per_edge(per: f64, edges: f64, u: Unit) -> String {
    format!("{} {}/{}", units::len(per / edges, u, 3), u.suffix(), if edges > 1.0 { "tooth" } else { "rev" })
}

/// The words on a typed speed: "Vc 120 kept: 2387 rpm".
fn speed_words(m: &numbers::MovedSpeed, before: Option<f64>, u: Unit) -> Option<String> {
    let vc = vc_words(m.per, u);
    if m.now < m.wanted {
        Some(if before == Some(m.now) { format!("S{:.0} kept, not raised to {:.0} ({vc})", m.now, m.wanted) } else { format!("{vc} needs {:.0} rpm: held to {:.0}", m.wanted, m.now) })
    } else {
        (before != Some(m.now)).then(|| format!("{vc} kept: {:.0} rpm", m.now))
    }
}

/// The words on the typed feed that the program runs; `before`: the number that
/// stood there, `rpm`: the speed that runs now.
fn feed_words(m: &Moved, before: Option<f64>, rpm: f64, (name, same): (&str, bool), u: Unit) -> Option<String> {
    let f = |v: f64| format!("F{}", units::feed(v, u));
    let kept = per_edge(m.per, m.edges.1, u);
    match m.limit {
        Some(Limit::Chip) => Some(format!("{kept} is too much for {name}: {} taken, {}", per_edge(m.now / rpm, m.edges.0, u), f(m.now))),
        // On its own tool a feed that stands as it was typed needs no word.
        Some(Limit::Typed) if same && origins::close(m.now, m.typed) => None,
        Some(Limit::Typed) => Some(format!("{} kept, not raised to {} ({kept})", f(m.now), f(m.wanted))),
        Some(Limit::Rating) => Some(format!("{kept} needs {}: held to the {} that {name} states", f(m.wanted), units::feed(m.now, u))),
        Some(Limit::Machine) => Some(format!("{kept} needs {}: held to the machine's {}", f(m.wanted), units::feed(m.now, u))),
        None => before.is_some_and(|b| (b - m.now).abs() > 1e-6).then(|| format!("{kept} kept: {}", f(m.now))),
    }
}

fn of(list: &[(&'static str, f64)], what: &str) -> Option<f64> {
    list.iter().find(|(w, _)| *w == what).map(|(_, v)| *v)
}

/// The words on the feeds after a change; `own` names what gave the feed that
/// nobody typed.
fn words_on_feeds(op: &Operation, changed: &numbers::Changed, to: &Cut<'_>, u: Unit, own: impl Fn(&str, f64) -> String) -> Vec<String> {
    let (was, now) = (feeds(&op.params), feeds(&changed.params));
    let main = main_feed(&op.params);
    let Some(rpm) = to.speed(changed.spindle_rpm) else { return Vec::new() };
    let mut said = Vec::new();
    if let Some(m) = changed.feeds.iter().find(|m| m.what == main) {
        said.extend(feed_words(m, of(&was, main), rpm, (to.name, op.tool == to.name), u));
    } else if let (Some(_), Some(before), Some(now)) = (changed.speed.as_ref(), of(&was, main), of(&now, main))
        && (now - before).abs() > 1e-6
    {
        // It is not the feed that the page of the tool shows, so the line says
        // which feed per tooth it is.
        let edges = to.tool.flutes.filter(|z| *z > 0 && main == "feed").map_or(1.0, f64::from);
        said.push(own(&per_edge(now / rpm, edges, u), now));
    }
    // Another feed that gave way alone is named by itself.
    let gave_way = |m: &&Moved| m.limit == Some(Limit::Chip);
    if !changed.feeds.iter().filter(gave_way).any(|m| m.what == main) {
        said.extend(changed.feeds.iter().filter(gave_way).map(|m| format!("{} too much for {}: F{} taken", m.what, to.name, units::feed(m.now, u))));
    }
    said
}

/// What another material did under a typed speed or with a typed feed: "S1500
/// kept: 0.050 mm/tooth of Aluminium 6061, F300", and a chip load over the table.
pub(crate) fn material_words(op: &Operation, changed: &numbers::Changed, to: &Cut<'_>, u: Unit) -> Vec<String> {
    let table = to.material.map_or("general", crate::tools::WorkMaterial::label);
    let rpm = to.speed(changed.spindle_rpm).unwrap_or_default();
    let mut said = words_on_feeds(op, changed, to, u, |per, f| format!("S{rpm:.0} kept: {per} of {table}, F{}", units::feed(f, u)));
    let typed = changed.speed.is_some() || changed.feeds.iter().any(|m| matches!(m.what, "feed" | "plunge feed"));
    let after = Operation { params: changed.params.clone(), spindle_rpm: changed.spindle_rpm, ..op.clone() };
    if let Some(over) = crate::chip_pair::phrase_in(to.material, &after, to.tool, rpm).filter(|_| typed) {
        match said.first_mut() {
            Some(first) => *first = format!("{first}, {over}"),
            None => said.extend(of(&feeds(&changed.params), main_feed(&op.params)).map(|f| format!("F{} kept at S{rpm:.0}: {over}", units::feed(f, u)))),
        }
    }
    said
}

/// The numbers that the file has no mark for and for which the tool gives less: they stay,
/// and the line has both. "stepdown 5.000 mm kept, the file does not say if it was typed
/// (the tool: 1.000 mm)".
pub(crate) fn unmarked_words(op: &Operation, changed: &numbers::Changed, to: &Cut<'_>, u: Unit) -> Option<String> {
    let its = numbers::own(&op.params, changed.spindle_rpm, to);
    let mm = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    let word = |n: Number, v: f64| match n {
        Number::Feed => format!("F{}", units::feed(v, u)),
        Number::Plunge => format!("plunge F{}", units::feed(v, u)),
        Number::Return => format!("return F{}", units::feed(v, u)),
        _ => format!("{} {}", n.name().replace('_', " "), mm(v)),
    };
    let kept: Vec<(String, String)> = origins::read(&op.params)
        .numbers()
        .filter(|n| op.origins.of(*n) == Origin::Unknown)
        .filter_map(|n| {
            let (was, now, its) = (origins::number(&op.params, n)?, origins::number(&changed.params, n)?, origins::number(&its, n)?);
            (origins::close(was, now) && its < now - 1e-6).then(|| (word(n, now), word(n, its)))
        })
        .collect();
    let list = |pick: fn(&(String, String)) -> &String| kept.iter().map(|k| pick(k).as_str()).collect::<Vec<_>>().join(", ");
    (!kept.is_empty()).then(|| format!("{} kept, the file does not say if it was typed (the tool: {})", list(|k| &k.0), list(|k| &k.1)))
}

/// `op` (as it stands with the tool `old`) with `new` in its place, the tool named `name`:
/// the command, outside of the open page. No typed number goes up.
#[must_use]
pub fn on_tool_change(world: &World, op: &Operation, old: Option<&Tool>, name: &str, new: &Tool) -> Changed {
    let to = Cut::of_op(world, op, name, new);
    let from = Cut::of_op(world, op, &op.tool, old.unwrap_or(new));
    // The steps first: how wide the tool cuts says how much feed per tooth it can take.
    let mut fitted = op.clone();
    let steps = fit_steps(&mut fitted, &|_| Some(old.unwrap_or(new)), &to, &numbers::own(&op.params, None, &to), units::of(world));
    let changed = numbers::follow(&fitted, &fitted, &from, &to, true, &[]);
    let mut words = said(world, op, &changed, &to, steps);
    let now = Operation { params: changed.params.clone(), spindle_rpm: changed.spindle_rpm, ..op.clone() };
    words.extend(crate::operation::feed_hold::gives_more(world, &now, &to, units::of(world)));
    Changed { params: changed.params, spindle_rpm: changed.spindle_rpm, origins: changed.origins, kept: line(&words) }
}

/// The words on another tool: what `op` kept, and what gave way.
fn said(world: &World, op: &Operation, changed: &numbers::Changed, to: &Cut<'_>, steps: Vec<String>) -> Vec<String> {
    let u = units::of(world);
    let mut said: Vec<String> = changed.speed.as_ref().and_then(|m| speed_words(m, op.spindle_rpm, u)).into_iter().collect();
    said.extend(words_on_feeds(op, changed, to, u, |per, f| format!("{per} of {}: F{}", to.name, units::feed(f, u))));
    said.extend(steps);
    said
}

/// The words as one line; `None`: nothing to say.
fn line(words: &[String]) -> Option<String> {
    (!words.is_empty()).then(|| words.join(" \u{b7} "))
}

/// The line `words` without what the tool gives more, for a page that says that beside the
/// cutting data.
#[must_use]
pub fn without_more(words: &str) -> Option<String> {
    let kept: Vec<String> = words.split(" \u{b7} ").filter(|w| !w.starts_with(crate::operation::feed_hold::MORE)).map(str::to_owned).collect();
    line(&kept)
}

pub(crate) fn tool_named(world: &World, name: &str) -> Option<Tool> {
    crate::model::find_by_name(world, name).and_then(|e| crate::model::tool_of(world, &e))
}
