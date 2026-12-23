//! Another tool on an operation (the owner's decision of 23 Dec): the
//! surface speed and the feed per tooth that the operation states stay; the
//! spindle speed and the feeds are calculated for the new diameter and
//! number of flutes. One function for the operation page and the command.
//!
//! - A typed spindle speed is a typed Vc: the new speed is held to the
//!   machine's range. A speed the operation does not state is the new tool's.
//! - A typed feed keeps the feed per tooth it had (a Drill, and a tool with
//!   no stated flutes: the feed per revolution), at the speed that posts. So
//!   does every other cutting feed the operation states (plunge, ramp, finish,
//!   boundary). A feed that nobody typed is the new tool's, per tooth at the
//!   speed that holds (`cutting_law`).
//! - A feed per tooth over the chip table of the new tool (`chip_pair`) is
//!   not taken: the new tool's own is, never a higher one, and a line says so.
//! - A typed depth per pass stays (last review, B8); one deeper than the new
//!   tool's cutting length gives way to the tool's own, and so does a stepover
//!   wider than the tool, with a line. A Face's typed stepover keeps its share
//!   of the diameter.
//! - A number that nobody typed is the new tool's (`operation::origins`).
//! - Not for a tapping cycle (its feed is pitch x speed), turning or a tool
//!   without a spindle.
//!
//! Provenance: our own law; Vc = pi D n and F = fz z n of any machining
//! handbook.

use std::f64::consts::PI;

use flecs_ecs::prelude::World;

use crate::cutting_limits::{Limits, judged_machine};
use crate::operation::{Family, OpParams};
use crate::operation::origins::{self, Number, NumberOrigins, Origin};
use crate::schema::Operation;
use crate::tools::Tool;
use crate::units::{self, Unit};
use crate::cutting_law::{self, At};
use crate::{chip_pair, cutting, cutting_rows};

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

fn usable(v: f64) -> Option<f64> {
    (v.is_finite() && v > 0.0).then_some(v)
}

/// The cutting feeds that `p` states, mm/min, each by its row's name. A 0
/// ("Auto") and an unset feed state nothing.
fn each_feed(p: &mut OpParams, mut f: impl FnMut(&'static str, &mut f64)) {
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
    let Some(feed) = cutting::feed_mut(p) else { return };
    f("feed", feed);
    if let Some(v) = crate::suggestion_feeds::plunge_mut(p) {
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

fn feeds(p: &OpParams) -> Vec<(&'static str, f64)> {
    let mut out = Vec::new();
    each_feed(&mut p.clone(), |what, v| out.push((what, *v)));
    out
}

fn of(list: &[(&'static str, f64)], what: &str) -> Option<f64> {
    list.iter().find(|(w, _)| *w == what).map(|(_, v)| *v)
}

/// The typed steps that the new tool cannot take, or that go with its size.
/// `own`: the numbers that the tool gives. The words of what gave way.
fn fit_steps(out: &mut Changed, old: Option<&Tool>, name: &str, new: &Tool, own: &OpParams, u: Unit) -> Vec<String> {
    let mut said = Vec::new();
    let sizes = old.and_then(|t| usable(t.diameter)).zip(usable(new.diameter));
    if out.origins.of(Number::Stepover) != Origin::Given
        && let (OpParams::Face { stepover, .. }, Some((was, now))) = (&mut out.params, sizes)
        && was != now
        && stepover.is_finite()
    {
        *stepover = ((*stepover * now / was * 1000.0).round() / 1000.0).max(0.001);
    }
    let mm = |v: f64| format!("{} {}", units::len(v, u, 3), u.suffix());
    for (n, what, limit) in [
        (Number::Stepdown, "stepdown", usable(new.flute_len)),
        (Number::Stepover, "stepover", usable(new.diameter)),
    ] {
        if out.origins.of(n) != Origin::Given
            && let (Some(v), Some(limit), Some(its)) = (origins::number(&out.params, n), limit, origins::number(own, n))
            && v > limit + 1e-6
            && its < v
        {
            origins::put(&mut out.params, n, own);
            out.origins.set(n, Origin::Given);
            said.push(format!("{what} {} is too much for {name}: {} taken", mm(v), mm(its)));
        }
    }
    said
}

/// The edges that share the feed of both tools: one for a Drill, and where a
/// tool does not state its flutes (then the feed per revolution stays).
fn edges(p: &OpParams, old: &Tool, new: &Tool) -> (f64, f64, &'static str) {
    match (old.flutes, new.flutes) {
        (Some(a), Some(b)) if a > 0 && b > 0 && !matches!(p, OpParams::Drill { .. }) => (f64::from(a), f64::from(b), "tooth"),
        _ => (1.0, 1.0, "rev"),
    }
}

fn vc_words(rpm: f64, d: f64, u: Unit) -> String {
    let vc = PI * d * rpm / 1000.0;
    match u {
        Unit::Inches => format!("{:.0} SFM", vc / 0.3048),
        Unit::Millimeters => format!("Vc {vc:.0}"),
    }
}

/// `op` (as it stands with the tool `old`) with `new` in its place, the tool
/// named `name`.
#[must_use]
pub fn on_tool_change(world: &World, op: &Operation, old: Option<&Tool>, name: &str, new: &Tool) -> Changed {
    let setup = op.setup.as_deref();
    let u = units::of(world);
    let machine = judged_machine(world, setup).0;
    let limits = Limits::of(machine.as_ref());
    let spins = |t: &Tool| crate::posting::spins_spindle(t.kind);
    let synced = old.into_iter().chain([new]).any(|t| crate::posting::feed_depends_on_spindle(&op.params, Some(t.kind)));
    // A turning tool's surface speed belongs to the work, not to the tool.
    let pair = old.filter(|t| spins(t) && spins(new) && !synced && op.params.kind().info().family() != Family::Turn);
    let sizes = pair.and_then(|t| usable(t.diameter).zip(usable(new.diameter)));
    let mut said = Vec::new();

    // The speed: a typed one is a typed Vc, for every kind of operation.
    let mut spindle_rpm = cutting_law::typed_rpm(op).filter(|_| spins(new));
    if let Some((typed, (d_old, d_new))) = spindle_rpm.and_then(usable).zip(sizes)
        && d_old != d_new
    {
        let want = (typed * d_old / d_new).round().max(1.0);
        let mut rpm = want;
        let vc = vc_words(typed, d_old, u);
        if let Some(hi) = limits.max_rpm.and_then(usable)
            && rpm > hi
        {
            rpm = hi.floor();
            said.push(format!("{vc} needs {want:.0} rpm: held to the machine's {rpm:.0}"));
        } else if let Some(lo) = machine.as_ref().and_then(|m| m.spindle_min).and_then(usable)
            && rpm < lo
        {
            rpm = lo.ceil();
            said.push(format!("{vc} needs {want:.0} rpm: raised to the machine's {rpm:.0}"));
        } else {
            said.push(format!("{vc} kept: {rpm:.0} rpm"));
        }
        spindle_rpm = Some(rpm);
    }

    // The numbers that nobody typed: the new tool's, at that speed.
    let was_at = old.map(|t| At::with(world, op, t.clone()));
    let at = At { typed_rpm: spindle_rpm, ..At::with(world, op, new.clone()) };
    let own = cutting_law::automatic(&op.params, &at);
    let settled = cutting_law::settle(&op.params, op.origins, was_at.as_ref(), &at);
    let spindle_rpm = settled.spindle_rpm.filter(|_| spins(new));
    if op.spindle_rpm != spindle_rpm
        && let Some((words, s)) = at.suggestion_words().zip(spindle_rpm.filter(|_| settled.origins.speed_given()))
    {
        said.push(format!("S{s:.0} {words}"));
    }
    let mut out = Changed { params: settled.params, origins: settled.origins, spindle_rpm, kept: None };
    let steps = fit_steps(&mut out, old, name, new, &own, u);
    let done = |out: Changed, mut said: Vec<String>| {
        said.extend(steps.iter().cloned());
        Changed { kept: (!said.is_empty()).then(|| said.join(" \u{b7} ")), ..out }
    };
    let was = feeds(&op.params);
    let Some(old) = pair.filter(|_| !was.is_empty()) else { return done(out, said) };
    let s_old = crate::posting::posted_rpm_in(world, op, old);
    let s_new = spindle_rpm.unwrap_or_else(|| cutting_rows::rpm_in(world, setup, new));
    let (Some(s_old), Some(s_new)) = (usable(s_old), usable(s_new)) else {
        return done(out, said);
    };

    // The feeds that the operation states keep their feed per tooth.
    let default = feeds(&crate::operation::seed_params(op.params.kind().ordinal()));
    let origins = out.origins;
    let states = |what: &str, v: f64| {
        let typed = match what {
            "feed" => origins.of(Number::Feed) != Origin::Given,
            "plunge feed" => origins.of(Number::Plunge) != Origin::Given,
            "ramp entry feed" if origins.of(Number::Ramp) == Origin::Given => false,
            _ => !of(&default, what).is_some_and(|w| (w - v).abs() < 1e-6),
        };
        usable(v).is_some() && typed
    };
    let (z_old, z_new, per) = edges(&op.params, old, new);
    let scale = (z_new * s_new) / (z_old * s_old);
    let ceiling = limits.max_feed.and_then(usable);
    let hold = |f: f64| ceiling.map_or(f, |hi| f.min(hi.floor()));
    each_feed(&mut out.params, |what, f| {
        if let Some(v) = of(&was, what).filter(|v| states(what, *v)) {
            *f = hold((v * scale).round().max(1.0));
        }
    });
    // The feed that the words speak of: the one the program runs.
    let main = if matches!(op.params, OpParams::Drill { .. }) { "plunge feed" } else { "feed" };
    let stated: Vec<(&'static str, f64)> = was.iter().copied().filter(|(what, v)| states(what, *v)).collect();
    let fz = |per_edge: f64| format!("{} {}/{per}", units::len(per_edge, u, 3), u.suffix());

    // The chip law of the new tool, each stated feed by itself (the others at
    // a crawl): where one is over, the tool's own feed per tooth. With the
    // main feed, the others that belong to it give way too.
    let own = feeds(&own);
    let own_of = |what: &str| of(&own, what).or_else(|| of(&own, main)).and_then(usable);
    let asked = out.params.clone();
    let over = |what: &str| {
        let mut params = asked.clone();
        each_feed(&mut params, |w, f| {
            if w != what {
                *f = f.min(1.0);
            }
        });
        let trial = Operation { tool: name.to_owned(), params, spindle_rpm, ..op.clone() };
        chip_pair::problem(world, name, &trial, new, s_new).is_some()
    };
    let main_over = of(&stated, main).is_some() && over(main);
    let mut gave_way = Vec::new();
    for (what, _) in &stated {
        let Some(limit) = own_of(what).filter(|_| main_over || over(what)) else { continue };
        each_feed(&mut out.params, |w, f| {
            if w == *what && *f > limit {
                *f = limit;
                gave_way.push(*what);
            }
        });
    }

    let after = feeds(&out.params);
    if let Some((was, now)) = of(&stated, main).zip(of(&after, main)) {
        let (kept, wanted) = (fz(was / (s_old * z_old)), (was * scale).round().max(1.0));
        if gave_way.contains(&main) {
            said.push(format!("{kept} is too much for {name}: {} taken, F{}", fz(now / (s_new * z_new)), units::feed(now, u)));
        } else if now + 0.5 < wanted {
            said.push(format!("{kept} needs F{}: held to the machine's {}", units::feed(wanted, u), units::feed(now, u)));
        } else if (now - was).abs() > 1e-6 {
            said.push(format!("{kept} kept: F{}", units::feed(now, u)));
        }
    }
    // Without the main feed, another feed that stays is named by itself.
    if of(&stated, main).is_none() {
        for (what, was) in stated.iter().filter(|(what, _)| !gave_way.contains(what)) {
            if let Some(now) = of(&after, what).filter(|now| (now - was).abs() > 1e-6) {
                said.push(format!("{what} {} kept: F{}", fz(was / (s_old * z_old)), units::feed(now, u)));
            }
        }
    }
    // Another feed that gave way alone is named by itself.
    for what in gave_way.iter().filter(|_| !gave_way.contains(&main)) {
        if let Some(now) = of(&after, what) {
            said.push(format!("{what} too much for {name}: F{} taken", units::feed(now, u)));
        }
    }
    done(out, said)
}
